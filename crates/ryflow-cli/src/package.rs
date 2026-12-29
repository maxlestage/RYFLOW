//! `ryflow package` : tout ce qui se livre, vérifié avant de sortir.

use crate::native::{DELIVERY, Platform};
use crate::{native, server, web};
use ryflow_core::{Error, FACILE, Profile, Project, RYTHME, Result, VERSION};
use ryflow_package::{Key, PublicKey, Tool};
use std::fs;
use std::path::Path;

/// Où est la clé qui signe : dans l'environnement, jamais dans le projet.
pub const KEY: &str = "RYFLOW_SIGNING_KEY";

/// Vérifie, construit et range chaque cible du projet, avec sa nomenclature et ses empreintes.
pub fn package(project: &Project) -> Result<()> {
    let app = &project.manifest.app;
    let key = std::env::var_os(KEY).map(|p| Key::read(Path::new(&p))).transpose()?;
    prove(project)?;
    let chosen = project.manifest.build.profile;
    let profile = if chosen.is_release() { chosen } else { Profile::Release };
    let out = project.root().join(DELIVERY);
    if out.exists() {
        fs::remove_dir_all(&out).map_err(|e| Error::io(&out, e))?;
    }
    fs::create_dir_all(&out).map_err(|e| Error::io(&out, e))?;
    let name = |end: &str| out.join(format!("{}-{}{end}", app.id.as_str().rsplit('.').next().unwrap_or("application"), app.version));
    if project.manifest.targets.web {
        web::build(project, profile, web::Purpose::Publish)?;
        ship(project, web::FOLDER, &name("-web.zip"))?;
        if server::exists(project) {
            server::build(project, web::Purpose::Publish)?;
            if !server::test(project)? {
                return Err(Error::Program("des tests du serveur échouent : rien n'est livré".to_string()));
            }
            ship(project, server::FOLDER, &name("-serveur.zip"))?;
        }
    }
    for (wanted, platform) in [(project.manifest.targets.android, Platform::Android), (project.manifest.targets.ios, Platform::Ios)] {
        if wanted {
            native::build(project, platform, profile)?;
        }
    }
    let version = |text: String| text.split_whitespace().nth(1).unwrap_or_default().to_string();
    let tools: Vec<Tool> =
        vec![("ryflow", VERSION.to_string()), ("rythme", version(RYTHME.version()?)), ("facile", version(FACILE.version()?))];
    for (path, value) in [
        (name("-nomenclature.cdx.json"), ryflow_package::bill(project, &tools)),
        (name("-provenance.json"), ryflow_package::provenance(project, &tools)?),
    ] {
        let text = serde_json::to_string_pretty(&value).map_err(|e| Error::Invalid(e.to_string()))?;
        fs::write(&path, text + "\n").map_err(|e| Error::io(&path, e))?;
        println!("✓ {}", path.display());
    }
    let files = ryflow_package::seal(&out, key.as_ref())?;
    match key {
        Some(key) => println!("✓ {} fichier(s), signés ; clé publique : {}", files.len(), key.public()),
        None => {
            println!("✓ {} fichier(s), avec leurs empreintes ; pour les signer : `ryflow key FICHIER`, puis {KEY}=FICHIER", files.len())
        }
    }
    Ok(())
}

/// Rien ne part vers les gens sans avoir été vérifié.
pub fn prove(project: &Project) -> Result<()> {
    let document = ryflow_rythme::interface(project)?;
    ryflow_rythme::tour(project, &document)?;
    let tests = ryflow_rythme::test(project)?;
    if project.root().join("tests").is_dir() && !tests.ok {
        return Err(Error::Program(format!("{}{}\ndes tests échouent : rien n'est livré", tests.stdout, tests.stderr).trim().to_string()));
    }
    Ok(())
}

/// Relit un dossier, puis le met dans une archive.
fn ship(project: &Project, folder: &str, to: &Path) -> Result<()> {
    let from = project.root().join(folder);
    safe(project, &from)?;
    ryflow_package::archive(&from, to)?;
    println!("✓ {}", to.display());
    Ok(())
}

/// Refuse un dossier à publier où se trouve un secret.
pub fn safe(project: &Project, folder: &Path) -> Result<()> {
    let leaks = ryflow_package::leaks(folder, project.root())?;
    if leaks.is_empty() { Ok(()) } else { Err(Error::Program(format!("un secret allait être publié :\n{}", leaks.join("\n")))) }
}

/// Vérifie un dossier de livrables.
pub fn verify(folder: &Path, key: Option<&str>) -> Result<()> {
    let key = key.map(PublicKey::parse).transpose()?;
    let count = ryflow_package::verify(folder, key.as_ref())?;
    println!("✓ {count} fichier(s) intacts{}", if key.is_some() { ", et signés par cette clé" } else { "" });
    Ok(())
}

/// Crée une clé de signature.
pub fn key(path: &Path) -> Result<()> {
    if path.parent().is_some_and(|p| Project::open(if p.as_os_str().is_empty() { Path::new(".") } else { p }).is_ok()) {
        return Err(Error::Invalid("gardez cette clé hors du projet : elle partirait avec lui".to_string()));
    }
    let key = Key::create(path)?;
    println!(
        "✓ {} : la clé privée, à garder pour vous\nclé publique, à montrer : {}\nclé des mises à jour, pour [updates] : {}",
        path.display(),
        key.public(),
        key.updates()?.public()?
    );
    Ok(())
}
