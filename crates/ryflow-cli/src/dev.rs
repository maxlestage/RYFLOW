use crate::{live, web};
use ryflow_core::{Error, FACILE, MANIFEST_FILE, Project, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime};

/// L'application FACILE qui sert la version Web pendant le développement.
const SERVER: &str = "# Écrit par RYFLOW : sert build/web pendant le développement.
fn _page(req) = unwrap(read_file(\"../web/index.html\")) |> with_header(\"content-type\" \"text/html; charset=utf-8\") |> with_header(\"cache-control\" \"no-store\")

app(\"RYFLOW\") |> on_get(\"/\" _page) |> assets(\"/assets\" \"../web/assets\") |> assets(\"/_ryflow\" \"../web/_ryflow\")
";

/// Sert l'application par FACILE, et la refait à chaque changement.
pub fn serve(project: &Project, port: u16) -> Result<()> {
    crate::needs(FACILE)?;
    web::build(project)?;
    for folder in ["assets", live::FOLDER] {
        let folder = project.root().join(web::FOLDER).join(folder);
        fs::create_dir_all(&folder).map_err(|e| Error::io(&folder, e))?;
    }
    project.write("build/dev/app.ry", SERVER)?;
    // Ctrl-C, ou la fin demandée par le système, arrête aussi FACILE.
    let stop = Arc::new(AtomicBool::new(false));
    let asked = Arc::clone(&stop);
    ctrlc::set_handler(move || asked.store(true, Ordering::SeqCst)).map_err(|e| Error::Invalid(e.to_string()))?;
    let mut command = FACILE.command();
    command.args(["serve", "build/dev"]).current_dir(project.root()).env("PORT", port.to_string());
    let mut server = FACILE.spawn(&mut command)?;
    println!("{} : http://localhost:{port}   (Ctrl-C pour arrêter)", project.manifest.app.name);
    let mut before = snapshot(project.root());
    while !stop.load(Ordering::SeqCst) {
        if let Ok(Some(status)) = server.try_wait() {
            return Err(Error::tool(FACILE.name, format!("le serveur s'est arrêté ({status})")));
        }
        thread::sleep(Duration::from_millis(250));
        let now = snapshot(project.root());
        if now != before {
            before = now;
            // Relu en entier : project.ryflow a pu changer lui aussi.
            match Project::open(project.root()).and_then(|p| web::build(&p)) {
                Ok(_) => println!("✓ refait : rechargez la page"),
                Err(e) => eprintln!("erreur : {e}\n(la dernière version valide reste en ligne)"),
            }
        }
    }
    let _ = server.kill();
    let _ = server.wait();
    Ok(())
}

/// Les fichiers du projet et leur date.
fn snapshot(root: &Path) -> BTreeMap<PathBuf, SystemTime> {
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
    for part in ["src", "assets", MANIFEST_FILE] {
        walk(&root.join(part), &mut seen);
    }
    seen
}
