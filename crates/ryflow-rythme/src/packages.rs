//! Les paquets RYTHME dont un projet se sert. RYTHME les télécharge et les
//! retrouve : RYFLOW écrit son `rythme.toml` à partir de `project.ryflow`.

use crate::{LIMIT, report};
use ryflow_core::{Dependency, Error, Project, RYTHME, Result};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Le fichier de RYTHME, à la racine du projet.
const FILE: &str = "rythme.toml";
const HEADER: &str = "# Écrit par RYFLOW à partir de project.ryflow : changez [dependencies] là-bas.\n";
/// Un fichier qu'aucun paquet n'a : RYTHME dit alors où il l'a cherché.
const PROBE: &str = "ryflow_sonde";

/// Où est un paquet installé.
#[derive(Debug, Clone)]
pub struct Package {
    /// Son dossier.
    pub folder: PathBuf,
    /// Son fichier principal, celui de `use paquet`.
    pub entry: PathBuf,
}

/// Met `rythme.toml` d'accord avec `project.ryflow`. Un `rythme.toml` écrit à
/// la main n'est jamais touché.
pub fn sync(project: &Project) -> Result<()> {
    let path = project.root().join(FILE);
    let here = fs::read_to_string(&path).ok();
    let ours = here.as_ref().is_none_or(|t| t.starts_with(HEADER));
    let wanted = &project.manifest.dependencies;
    if wanted.is_empty() {
        if here.is_some() && ours {
            fs::remove_file(&path).map_err(|e| Error::io(&path, e))?;
        }
        return Ok(());
    }
    if !ours {
        return Err(Error::Invalid(format!("{FILE} n'est pas de RYFLOW : effacez-le, et mettez ses paquets dans project.ryflow")));
    }
    let text =
        format!("{HEADER}name = \"projet\"\nversion = \"{}\"\n\n{}", project.manifest.app.version, project.manifest.dependencies_toml());
    if here.as_ref() != Some(&text) {
        project.write(FILE, &text)?;
    }
    Ok(())
}

/// Télécharge les paquets et écrit `rythme.lock`. Rend ce que RYTHME en dit.
pub fn install(project: &Project) -> Result<String> {
    sync(project)?;
    if project.manifest.dependencies.is_empty() {
        return Ok("✓ aucun paquet à installer".to_string());
    }
    let output = RYTHME.run(project.root(), &["install", "--lang", "fr"], Duration::from_secs(300))?;
    if output.ok { Ok(output.stdout.trim_end().to_string()) } else { Err(Error::Program(output.stderr.trim().to_string())) }
}

/// Les paquets installés, par leur nom.
pub fn packages(project: &Project) -> Result<BTreeMap<String, Package>> {
    sync(project)?;
    let names: Vec<&String> = project.manifest.dependencies.keys().collect();
    if names.is_empty() {
        return Ok(BTreeMap::new());
    }
    let program: String = names.iter().map(|n| format!("use {n}/{PROBE}\n")).collect();
    project.write("build/ir/paquets.ry", &program)?;
    let report = report(project.root(), &["check", "--format", "json", "--lang", "en", "build/ir/paquets.ry"])?;
    let mut found = BTreeMap::new();
    for (i, name) in names.into_iter().enumerate() {
        let notes = report.diagnostics.iter().filter(|d| d.range.as_ref().is_some_and(|r| r.start.line as usize == i + 1));
        let source = notes.flat_map(|d| &d.notes).find_map(|n| n.strip_prefix("looked for: ")?.strip_suffix(&format!("/{PROBE}.ry")));
        // `dossier/src` : le paquet est au-dessus.
        let folder = source.and_then(|s| project.root().join(s).parent().map(Path::to_path_buf)).filter(|f| f.is_dir());
        let Some(folder) = folder else {
            return Err(Error::Program(match project.manifest.dependencies.get(name) {
                Some(Dependency::Path { path }) => format!("project.ryflow : le paquet `{name}` n'est pas dans {path}"),
                _ => format!("le paquet `{name}` n'est pas installé : lancez `ryflow install`"),
            }));
        };
        let entry = folder.join(entry(&folder)?);
        found.insert(name.clone(), Package { folder, entry });
    }
    Ok(found)
}

/// Le fichier principal d'un paquet, écrit dans son `rythme.toml`.
fn entry(folder: &Path) -> Result<String> {
    #[derive(Deserialize)]
    struct Head {
        entry: Option<String>,
    }
    let path = folder.join(FILE);
    let default = "src/main.ry".to_string();
    match fs::read_to_string(&path) {
        Ok(text) => {
            let head: Head = toml::from_str(&text).map_err(|e| Error::Program(format!("{} : {e}", path.display())))?;
            Ok(head.entry.unwrap_or(default))
        }
        Err(_) => Ok(default),
    }
}

/// Lance `rythme` pour tous les tests du projet.
pub fn test(project: &Project) -> Result<ryflow_core::Output> {
    RYTHME.run(project.root(), &["test", "--lang", "fr", "tests"], LIMIT * 20)
}
