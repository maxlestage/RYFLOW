use crate::live::Server;
use crate::{server, web};
use ryflow_core::{Dependency, Error, FACILE, MANIFEST_FILE, Profile, Project, Result};
use std::collections::BTreeMap;
use std::fs;
use std::net::{SocketAddr, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant, SystemTime};

/// Où en est l'application que l'on change.
#[derive(Debug, Clone, Default)]
pub struct Status {
    /// Grandit à chaque fois qu'elle est refaite.
    pub version: u64,
    /// Pourquoi elle n'a pas pu l'être ; vide si tout va bien.
    pub error: String,
}

/// `ryflow dev` : sert l'application par FACILE, et la refait à chaque changement.
pub fn serve(project: &Project, port: u16) -> Result<()> {
    crate::needs(FACILE)?;
    let stop = until_asked()?;
    println!("{} : http://localhost:{port}   (Ctrl-C pour arrêter)", project.manifest.app.name);
    run(project, port, web::Purpose::Develop, &stop, |status| {
        if !status.error.is_empty() {
            eprintln!("erreur : {}\n(corrigez, et la page se rechargera)", status.error);
        } else if status.version > 1 {
            println!("✓ refait");
        }
    })
}

/// Vrai une fois que l'on demande la fin : Ctrl-C, ou le système.
pub fn until_asked() -> Result<Arc<AtomicBool>> {
    let stop = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&stop);
    ctrlc::set_handler(move || asked.store(true, Ordering::SeqCst)).map_err(|e| Error::Invalid(e.to_string()))?;
    Ok(stop)
}

/// Sert l'application jusqu'à `stop`, et dit où elle en est à chaque changement.
pub fn run(project: &Project, port: u16, purpose: web::Purpose, stop: &AtomicBool, tell: impl Fn(&Status)) -> Result<()> {
    let mut status = Status::default();
    // Vu avant de construire : ce qui change pendant le démarrage se refait, au lieu de se perdre.
    let mut before = snapshot(project);
    // Une erreur dès le départ n'arrête que `ryflow dev` : le Studio est là pour la corriger.
    let mut child = match make(project, purpose) {
        Ok(()) => {
            status.version = 1;
            Some(start(project, port)?)
        }
        Err(e) if purpose == web::Purpose::Develop => return Err(e),
        Err(e) => {
            status.error = e.to_string();
            None
        }
    };
    tell(&status);
    while !stop.load(Ordering::SeqCst) {
        if let Some(Ok(Some(ended))) = child.as_mut().map(|c| c.0.try_wait()) {
            return Err(Error::tool(FACILE.name, format!("le serveur s'est arrêté ({ended})")));
        }
        thread::sleep(Duration::from_millis(50));
        let now = snapshot(project);
        if now != before {
            // L'écran et les ressources sont relus à chaque visite ; le reste l'est au départ du serveur.
            let restart = child.is_none() || server_part(project, &now) != server_part(project, &before);
            before = now;
            // Relu en entier : project.ryflow a pu changer lui aussi.
            let made = Project::open(project.root()).and_then(|p| {
                make(&p, purpose)?;
                if restart {
                    drop(child.take());
                    child = Some(start(&p, port)?);
                }
                Ok(())
            });
            status.error = made.err().map(|e| e.to_string()).unwrap_or_default();
            status.version += u64::from(status.error.is_empty());
            tell(&status);
        }
    }
    Ok(())
}

fn make(project: &Project, purpose: web::Purpose) -> Result<()> {
    ryflow_rythme::sync(project)?;
    ryflow_extensions::check(project)?;
    web::build(project, Profile::Development, purpose)?;
    server::build(project, purpose)
}

fn start(project: &Project, port: u16) -> Result<Server> {
    let mut command = FACILE.command();
    command.args(["serve", server::FOLDER]).current_dir(project.root()).env("PORT", port.to_string());
    // Ailleurs, FACILE lit les fichiers une seule fois : la page reprendrait l'ancien programme.
    command.env("FACILE_ENV", "development");
    let mut server = Server(FACILE.spawn(&mut command)?);
    // Dit prêt trop tôt, le Studio ouvrirait une page que rien ne sert encore, et qui resterait vide.
    let place = SocketAddr::from(([127, 0, 0, 1], port));
    let patience = Instant::now() + Duration::from_secs(10);
    while Instant::now() < patience && matches!(server.0.try_wait(), Ok(None)) {
        if TcpStream::connect_timeout(&place, Duration::from_millis(100)).is_ok() {
            break;
        }
        thread::sleep(Duration::from_millis(20));
    }
    Ok(server)
}

/// Ce dont dépend le serveur : ni `src` ni `assets`.
fn server_part<'a>(project: &Project, files: &'a BTreeMap<PathBuf, SystemTime>) -> BTreeMap<&'a PathBuf, &'a SystemTime> {
    let page = ["src", "assets"].map(|part| project.root().join(part));
    files.iter().filter(|(path, _)| !page.iter().any(|p| path.starts_with(p))).collect()
}

/// Les fichiers du projet et leur date.
fn snapshot(project: &Project) -> BTreeMap<PathBuf, SystemTime> {
    fn walk(path: &Path, seen: &mut BTreeMap<PathBuf, SystemTime>) {
        let Ok(about) = fs::symlink_metadata(path) else { return };
        if about.is_dir() {
            for entry in fs::read_dir(path).into_iter().flatten().flatten() {
                walk(&entry.path(), seen);
            }
        } else if let Ok(time) = about.modified() {
            seen.insert(path.to_path_buf(), time);
        }
    }
    let mut seen = BTreeMap::new();
    for part in ["src", "assets", server::SOURCE, MANIFEST_FILE] {
        walk(&project.root().join(part), &mut seen);
    }
    // Les paquets d'un dossier voisin se modifient en même temps que l'application.
    for from in project.manifest.dependencies.values() {
        if let Dependency::Path { path } = from {
            walk(&project.root().join(path), &mut seen);
        }
    }
    seen
}
