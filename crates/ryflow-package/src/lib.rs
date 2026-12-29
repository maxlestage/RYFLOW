//! Ce qui se livre : une archive toujours identique pour un même projet, la liste de ce
//! qu'elle contient et de quoi elle est faite, des empreintes, et une signature.

mod secrets;
mod sign;

pub use secrets::leaks;
pub use sign::{Key, PublicKey, UpdateKey};

use ryflow_core::{Dependency, Error, Project, Result, VERSION};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::Path;

/// Les empreintes d'un dossier de livrables, au format de `sha256sum`.
pub const SUMS: &str = "EMPREINTES.txt";
/// Leur signature.
pub const SIGNATURE: &str = "EMPREINTES.sig";

/// Les fichiers d'un dossier, dans un ordre qui ne change pas ; les noms avec `/`.
fn walk(folder: &Path, before: &str, found: &mut Vec<String>) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(folder).map_err(|e| Error::io(folder, e))?.flatten().collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        let name = format!("{before}{}", entry.file_name().to_string_lossy());
        let kind = entry.file_type().map_err(|e| Error::io(entry.path(), e))?;
        if kind.is_dir() {
            walk(&entry.path(), &format!("{name}/"), found)?;
        } else if kind.is_file() {
            found.push(name);
        }
    }
    Ok(())
}

fn files(folder: &Path) -> Result<Vec<String>> {
    let mut found = Vec::new();
    walk(folder, "", &mut found)?;
    Ok(found)
}

/// L'empreinte SHA-256 d'un contenu.
pub fn sum(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|b| format!("{b:02x}")).collect()
}

/// Met un dossier dans une archive. Le même contenu donne la même archive, octet pour octet :
/// les noms sont dans l'ordre, et aucune date n'y entre.
pub fn archive(folder: &Path, to: &Path) -> Result<()> {
    let wrong = |e: zip::result::ZipError| Error::Invalid(format!("{} : {e}", to.display()));
    let file = fs::File::create(to).map_err(|e| Error::io(to, e))?;
    let mut zip = zip::ZipWriter::new(std::io::BufWriter::new(file));
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated)
        .compression_level(Some(9))
        .last_modified_time(zip::DateTime::default())
        .unix_permissions(0o644);
    for name in files(folder)? {
        let bytes = fs::read(folder.join(&name)).map_err(|e| Error::io(folder.join(&name), e))?;
        zip.start_file(name.as_str(), options).map_err(wrong)?;
        zip.write_all(&bytes).map_err(|e| Error::io(to, e))?;
    }
    zip.finish().map_err(wrong)?.flush().map_err(|e| Error::io(to, e))
}

/// Un outil dont l'application est faite : son nom et sa version.
pub type Tool = (&'static str, String);

/// La nomenclature de l'application (CycloneDX 1.6) : ce qu'elle embarque, et d'où cela vient.
pub fn bill(project: &Project, tools: &[Tool]) -> Value {
    let app = &project.manifest.app;
    let mut parts: Vec<Value> = tools
        .iter()
        .map(|(name, version)| json!({ "type": "framework", "bom-ref": format!("outil:{name}"), "name": name, "version": version }))
        .collect();
    let mut links: Vec<String> = tools.iter().map(|(name, _)| format!("outil:{name}")).collect();
    for (name, from) in &project.manifest.dependencies {
        let (version, address) = match from {
            Dependency::Tag { git, tag } => (tag.clone(), Some(git.clone())),
            Dependency::Commit { git, commit } => (commit.clone(), Some(git.clone())),
            Dependency::Path { path } => (local(&project.root().join(path)), None),
        };
        let reference = format!("paquet:{name}");
        links.push(reference.clone());
        let mut part = json!({ "type": "library", "bom-ref": reference, "name": name, "version": version });
        if let Some(address) = address {
            part["externalReferences"] = json!([{ "type": "vcs", "url": address }]);
        }
        parts.push(part);
    }
    json!({
        "$schema": "http://cyclonedx.org/schema/bom-1.6.schema.json",
        "bomFormat": "CycloneDX",
        "specVersion": "1.6",
        "version": 1,
        "metadata": {
            "tools": { "components": [{ "type": "application", "name": "ryflow", "version": VERSION }] },
            "component": { "type": "application", "bom-ref": "application", "name": app.name, "version": app.version.to_string(), "purl": format!("pkg:generic/{}@{}", app.id, app.version) },
        },
        "components": parts,
        "dependencies": [{ "ref": "application", "dependsOn": links }],
    })
}

/// La version d'un paquet d'un dossier voisin, écrite dans son `rythme.toml`.
fn local(folder: &Path) -> String {
    #[derive(serde::Deserialize)]
    struct Head {
        version: Option<String>,
    }
    let head = fs::read_to_string(folder.join("rythme.toml")).ok().and_then(|t| toml::from_str::<Head>(&t).ok());
    head.and_then(|h| h.version).unwrap_or_else(|| "0".to_string())
}

/// D'où viennent les livrables : le projet et les outils, et l'empreinte de chaque source.
pub fn provenance(project: &Project, tools: &[Tool]) -> Result<Value> {
    let mut sources = serde_json::Map::new();
    for part in ["project.ryflow", "rythme.lock", "src", "server", "assets", "extensions"] {
        let path = project.root().join(part);
        let names = if path.is_dir() {
            files(&path)?.into_iter().map(|n| format!("{part}/{n}")).collect()
        } else if path.is_file() {
            vec![part.to_string()]
        } else {
            Vec::new()
        };
        for name in names {
            let bytes = fs::read(project.root().join(&name)).map_err(|e| Error::io(project.root().join(&name), e))?;
            sources.insert(name, json!(sum(&bytes)));
        }
    }
    let app = &project.manifest.app;
    let tools: serde_json::Map<String, Value> = tools.iter().map(|(n, v)| ((*n).to_string(), json!(v))).collect();
    Ok(json!({ "format": 1, "application": app.id.to_string(), "version": app.version.to_string(), "outils": tools, "sources": sources }))
}

/// Écrit les empreintes d'un dossier de livrables, et leur signature s'il y a une clé.
/// Rend les noms des fichiers.
pub fn seal(folder: &Path, key: Option<&Key>) -> Result<Vec<String>> {
    let names: Vec<String> = files(folder)?.into_iter().filter(|n| n != SUMS && n != SIGNATURE).collect();
    let mut text = String::new();
    for name in &names {
        let bytes = fs::read(folder.join(name)).map_err(|e| Error::io(folder.join(name), e))?;
        text.push_str(&format!("{}  {name}\n", sum(&bytes)));
    }
    let path = folder.join(SUMS);
    fs::write(&path, &text).map_err(|e| Error::io(&path, e))?;
    let path = folder.join(SIGNATURE);
    match key {
        Some(key) => fs::write(&path, key.sign(text.as_bytes())).map_err(|e| Error::io(&path, e))?,
        None if path.exists() => fs::remove_file(&path).map_err(|e| Error::io(&path, e))?,
        None => {}
    }
    Ok(names)
}

/// Vérifie un dossier de livrables : chaque fichier est celui des empreintes, aucun ne manque,
/// aucun n'est en trop ; et la signature est de cette clé, si l'on en donne une.
pub fn verify(folder: &Path, key: Option<&PublicKey>) -> Result<usize> {
    let read = |name: &str| fs::read_to_string(folder.join(name)).map_err(|e| Error::io(folder.join(name), e));
    let text = read(SUMS)?;
    if let Some(key) = key {
        key.verify(text.as_bytes(), &read(SIGNATURE)?)?;
    }
    let mut here: Vec<String> = files(folder)?.into_iter().filter(|n| n != SUMS && n != SIGNATURE).collect();
    let mut wrong = Vec::new();
    let mut count = 0;
    for line in text.lines() {
        let Some((expected, name)) = line.split_once("  ") else {
            return Err(Error::Invalid(format!("{SUMS} : une ligne illisible : {line}")));
        };
        count += 1;
        match here.iter().position(|n| n == name) {
            Some(at) => {
                here.remove(at);
                let bytes = fs::read(folder.join(name)).map_err(|e| Error::io(folder.join(name), e))?;
                if sum(&bytes) != expected {
                    wrong.push(format!("{name} a changé"));
                }
            }
            None => wrong.push(format!("{name} manque")),
        }
    }
    wrong.extend(here.iter().map(|n| format!("{n} est en trop")));
    if wrong.is_empty() { Ok(count) } else { Err(Error::Invalid(wrong.join("\n"))) }
}
