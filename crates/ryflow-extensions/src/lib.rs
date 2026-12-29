//! Les extensions de RYFLOW. Une extension est un paquet RYTHME avec un fichier
//! `extension.ryflow` : qui elle est, ce qu'elle ajoute, et ce qu'elle a le droit de faire.
//!
//! Elle ne reçoit jamais plus que son projet : une permission ou un serveur qu'elle demande
//! doit être déclaré par les deux. Ses outils s'exécutent à part, sans fichiers, sans réseau
//! et sans variables d'environnement : ils reçoivent un texte, et rendent un texte.

mod catalog;
mod manifest;

pub use catalog::{Bundle, CATALOG, Entry, INDEX, find, index, libraries, pack, unpack};
pub use manifest::{EXTENSION_FILE, Extension, Kind, Points};

use ryflow_core::{Dependency, Error, Project, Result};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

/// Une extension du projet.
#[derive(Debug, Clone)]
pub struct Installed {
    /// Le nom qu'elle a dans le projet, celui de `use`.
    pub name: String,
    /// Son dossier.
    pub folder: PathBuf,
    /// Ce qu'elle déclare.
    pub about: Extension,
}

/// Les extensions parmi les paquets d'un projet, dans l'ordre de leurs noms.
pub fn installed(project: &Project) -> Result<Vec<Installed>> {
    let mut found = Vec::new();
    for (name, package) in ryflow_rythme::packages(project)? {
        if package.folder.join(EXTENSION_FILE).is_file() {
            found.push(Installed { about: Extension::read(&package.folder)?, folder: package.folder, name });
        }
    }
    Ok(found)
}

/// Vérifie que chaque extension va avec ce projet, et ne fait que ce qu'elle déclare.
pub fn check(project: &Project) -> Result<Vec<Installed>> {
    let all = installed(project)?;
    let given = &project.manifest.permissions;
    let mut wrong = Vec::new();
    for Installed { name, folder, about } in &all {
        let mut says = |text: String| wrong.push(format!("extension {name} : {text}"));
        for permission in &about.permissions {
            let yes = match permission.as_str() {
                "camera" => given.camera,
                "microphone" => given.microphone,
                "location" => given.location,
                "notifications" => given.notifications,
                _ => given.photos,
            };
            if !yes {
                says(format!(
                    "elle demande « {permission} » : écrivez `{permission} = true` sous [permissions] si vous l'acceptez, ou retirez-la"
                ));
            }
        }
        for server in &about.servers {
            if !project.manifest.network.servers.contains(server) {
                says(format!("elle parle à {server} : ajoutez-le à `servers`, sous [network], si vous l'acceptez, ou retirez-la"));
            }
        }
        for used in uses(folder)? {
            if !about.allows(used) {
                says(format!("son code se sert de device.{used} sans le déclarer : ne vous en servez pas, et prévenez son auteur"));
            }
        }
        for needed in about.dependencies.keys().filter(|n| !project.manifest.dependencies.contains_key(*n)) {
            says(format!("elle a besoin du paquet `{needed}` : ajoutez-le à [dependencies]"));
        }
    }
    if wrong.is_empty() { Ok(all) } else { Err(Error::Program(wrong.join("\n"))) }
}

/// Ce que le code d'une extension demande à l'appareil, parmi ce qui a besoin d'une permission.
fn uses(folder: &Path) -> Result<Vec<&'static str>> {
    let mut code = String::new();
    read_code(&folder.join("src"), &mut code)?;
    Ok(["record", "locate", "notify", "photo"]
        .into_iter()
        .filter(|m| code.contains(&format!("device.{m}(")) || code.contains(&format!("method: \"{m}\"")))
        .collect())
}

fn read_code(folder: &Path, code: &mut String) -> Result<()> {
    for entry in fs::read_dir(folder).map_err(|e| Error::io(folder, e))?.flatten() {
        let path = entry.path();
        if path.is_dir() {
            read_code(&path, code)?;
        } else if path.extension().is_some_and(|e| e == "ry") {
            let text = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
            // Celles de RYFLOW, telles quelles, ne sont pas le code de l'extension.
            if !ryflow_rythme::LIBRARIES.iter().any(|(_, ours)| *ours == text) {
                code.push_str(&ryflow_rythme::without_comments(&text));
            }
        }
    }
    Ok(())
}

/// Lance un outil d'une extension, à part. `file` est un de ses fichiers, `src/file.ry` ;
/// `function` une fonction de ce fichier ; `input` ce qu'elle reçoit.
pub fn call(project: &Project, extension: &Installed, file: &str, function: &str, input: &[Value]) -> Result<Value> {
    ryflow_rythme::call(project, &format!("{}/{file}", extension.name), function, input)
        .map_err(|e| Error::Program(format!("extension {}, {file} : {e}", extension.name)))
}

/// Un fichier qu'une extension ajoute à la version publiée : du texte, que le navigateur
/// n'exécute pas, et qui ne remplace rien.
pub fn added(files: &Value) -> std::result::Result<Vec<(String, String)>, String> {
    let list = files.as_array().ok_or("elle rend une liste de [chemin texte]")?;
    let mut out = Vec::new();
    for item in list {
        let (Some(path), Some(text)) = (item.get(0).and_then(Value::as_str), item.get(1).and_then(Value::as_str)) else {
            return Err("elle rend une liste de [chemin texte]".to_string());
        };
        let part = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) && p != ".." && p != ".";
        let kind = path.rsplit('.').next().unwrap_or_default();
        if !path.split('/').all(part) || path.starts_with("_ryflow/") || path.len() > 200 {
            return Err(format!("« {path} » n'est pas un chemin qu'elle peut écrire"));
        }
        if !["txt", "json", "xml", "csv", "md"].contains(&kind) {
            return Err(format!("« {path} » : une extension ajoute du texte (txt, json, xml, csv, md), rien qui s'exécute"));
        }
        out.push((path.to_string(), text.to_string()));
    }
    Ok(out)
}

/// Le dossier des extensions ajoutées par `ryflow add`.
pub const FOLDER: &str = "extensions";

/// Ajoute une extension au projet : ses fichiers dans `extensions/NOM`, et son nom dans
/// `[dependencies]`, sans rien changer d'autre à `project.ryflow`.
pub fn add(project: &Project, name: &str, bundle: &Bundle) -> Result<()> {
    if project.manifest.dependencies.contains_key(name) {
        return Err(Error::Invalid(format!("le projet a déjà un paquet `{name}` : `ryflow remove {name}` le retire d'abord")));
    }
    let folder = project.root().join(FOLDER).join(name);
    if folder.exists() {
        return Err(Error::Invalid(format!("{} existe déjà : je n'y touche pas", folder.display())));
    }
    unpack(bundle, &folder)?;
    edit(project, |text| {
        let line = format!("{name} = {{ path = \"{FOLDER}/{name}\" }}\n");
        match text.lines().position(|l| l.trim() == "[dependencies]") {
            Some(at) => text.split_inclusive('\n').enumerate().fold(String::new(), |mut out, (i, l)| {
                out.push_str(l);
                if i == at {
                    if !l.ends_with('\n') {
                        out.push('\n');
                    }
                    out.push_str(&line);
                }
                out
            }),
            None => format!("{}\n\n[dependencies]\n{line}", text.trim_end()),
        }
    })
}

/// Retire une extension ajoutée par `ryflow add`.
pub fn remove(project: &Project, name: &str) -> Result<()> {
    let ours = format!("{FOLDER}/{name}");
    match project.manifest.dependencies.get(name) {
        Some(Dependency::Path { path }) if *path == ours => {}
        Some(_) => return Err(Error::Invalid(format!("`{name}` n'est pas dans {FOLDER}/ : retirez-le vous-même de project.ryflow"))),
        None => return Err(Error::Invalid(format!("le projet n'a pas de paquet `{name}`"))),
    }
    let folder = project.root().join(&ours);
    fs::remove_dir_all(&folder).map_err(|e| Error::io(&folder, e))?;
    edit(project, |text| {
        let mine = |l: &str| l.trim_start().strip_prefix(name).is_some_and(|rest| rest.trim_start().starts_with('=')) && l.contains(&ours);
        text.split_inclusive('\n').filter(|l| !mine(l)).collect()
    })
}

/// Change `project.ryflow`, si le résultat se lit encore.
fn edit(project: &Project, change: impl Fn(&str) -> String) -> Result<()> {
    let path = project.root().join(ryflow_core::MANIFEST_FILE);
    let text = change(&fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?);
    ryflow_core::Manifest::parse(&text, Path::new(ryflow_core::MANIFEST_FILE))?;
    fs::write(&path, text).map_err(|e| Error::io(&path, e))
}
