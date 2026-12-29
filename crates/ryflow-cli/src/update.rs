//! `ryflow update` : une interface plus récente pour les applications déjà installées, sans
//! repasser par un magasin. Elle est signée ; le téléphone vérifie la signature et chaque fichier.

use crate::package::{KEY, prove, safe};
use crate::web;
use ryflow_core::{Error, Profile, Project, Result};
use ryflow_package::Key;
use serde_json::json;
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

/// Ce qui se met à l'adresse de `[updates]`.
const FOLDER: &str = "build/miseajour";

/// Construit l'interface et la signe.
pub fn update(project: &Project) -> Result<()> {
    let manifest = &project.manifest;
    let path = std::env::var_os(KEY)
        .ok_or_else(|| Error::Invalid(format!("une mise à jour se signe : `ryflow key FICHIER`, hors du projet, puis {KEY}=FICHIER")))?;
    let key = Key::read(Path::new(&path))?.updates()?;
    let public = key.public()?;
    if manifest.updates.is_off() || manifest.updates.key != public {
        return Err(Error::Invalid(format!(
            "les applications installées ne connaîtraient pas cette clé. Écrivez dans project.ryflow, puis publiez l'application une fois :\n\n[updates]\naddress = \"{}\"\nkey = \"{public}\"",
            if manifest.updates.is_off() { "https://exemple.fr/maj/" } else { &manifest.updates.address }
        )));
    }
    prove(project)?;
    let page = web::build(project, Profile::Release, web::Purpose::Native)?;
    let web = page.parent().unwrap_or(project.root());
    safe(project, web)?;
    let out = project.root().join(FOLDER);
    if out.exists() {
        fs::remove_dir_all(&out).map_err(|e| Error::io(&out, e))?;
    }
    fs::create_dir_all(out.join("f")).map_err(|e| Error::io(&out, e))?;
    let mut paths = Vec::new();
    walk(web, &mut paths)?;
    paths.sort();
    let mut files = Vec::new();
    for path in &paths {
        let bytes = fs::read(path).map_err(|e| Error::io(path, e))?;
        let print: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
        let name: Vec<_> = path.strip_prefix(web).unwrap_or(path).components().map(|c| c.as_os_str().to_string_lossy()).collect();
        let to = out.join("f").join(&print);
        fs::write(&to, &bytes).map_err(|e| Error::io(&to, e))?;
        files.push(json!({"path": name.join("/"), "size": bytes.len(), "sha256": print}));
    }
    let content = json!({
        "id": manifest.app.id.as_str(),
        "version": manifest.app.version.to_string(),
        "number": ryflow_mobile::number(manifest.app.version)?,
        "host": ryflow_mobile::host(project),
        "files": files,
    })
    .to_string();
    let list = out.join("miseajour.txt");
    fs::write(&list, format!("{}\n{content}", key.sign(content.as_bytes()))).map_err(|e| Error::io(&list, e))?;
    println!(
        "✓ {FOLDER}/ : {} {}, {} fichier(s), signés\n\nMettez ce dossier à {}\nLes applications plus anciennes la prendront à leur ouverture, et la montreront à la suivante.",
        manifest.app.name,
        manifest.app.version,
        files.len(),
        manifest.updates.address
    );
    Ok(())
}

fn walk(folder: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(folder).map_err(|e| Error::io(folder, e))? {
        let path = entry.map_err(|e| Error::io(folder, e))?.path();
        if path.is_dir() {
            walk(&path, out)?;
        } else {
            out.push(path);
        }
    }
    Ok(())
}
