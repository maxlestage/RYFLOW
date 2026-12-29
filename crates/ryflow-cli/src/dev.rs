use crate::live::Server;
use crate::{server, web};
use ryflow_core::{Dependency, Error, FACILE, MANIFEST_FILE, Profile, Project, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime};

/// Sert l'application par FACILE, et la refait à chaque changement.
pub fn serve(project: &Project, port: u16) -> Result<()> {
    crate::needs(FACILE)?;
    // Ctrl-C, ou la fin demandée par le système, arrête aussi FACILE.
    let stop = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&stop);
    ctrlc::set_handler(move || asked.store(true, Ordering::SeqCst)).map_err(|e| Error::Invalid(e.to_string()))?;
    // Après : arrêté pendant qu'il fait l'application, RYFLOW ne laisse rien derrière lui.
    make(project)?;
    let mut child = start(project, port)?;
    println!("{} : http://localhost:{port}   (Ctrl-C pour arrêter)", project.manifest.app.name);
    let mut before = snapshot(project);
    while !stop.load(Ordering::SeqCst) {
        if let Ok(Some(status)) = child.0.try_wait() {
            return Err(Error::tool(FACILE.name, format!("le serveur s'est arrêté ({status})")));
        }
        thread::sleep(Duration::from_millis(50));
        let now = snapshot(project);
        if now != before {
            // L'écran et les ressources sont relus à chaque visite ; le reste l'est au départ du serveur.
            let restart = server_part(project, &now) != server_part(project, &before);
            before = now;
            // Relu en entier : project.ryflow a pu changer lui aussi.
            let made = Project::open(project.root()).and_then(|p| {
                make(&p)?;
                if restart {
                    child.stop();
                    child = start(&p, port)?;
                }
                Ok(())
            });
            match made {
                Ok(()) => println!("✓ refait"),
                Err(e) => eprintln!("erreur : {e}\n(corrigez, et la page se rechargera)"),
            }
        }
    }
    Ok(())
}

fn make(project: &Project) -> Result<()> {
    ryflow_rythme::sync(project)?;
    web::build(project, Profile::Development, web::Purpose::Develop)?;
    server::build(project, true)
}

fn start(project: &Project, port: u16) -> Result<Server> {
    let mut command = FACILE.command();
    command.args(["serve", server::FOLDER]).current_dir(project.root()).env("PORT", port.to_string());
    // Ailleurs, FACILE lit les fichiers une seule fois : la page reprendrait l'ancien programme.
    command.env("FACILE_ENV", "development");
    Ok(Server(FACILE.spawn(&mut command)?))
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
            walk(&project.root().join(path).join("src"), &mut seen);
        }
    }
    seen
}
