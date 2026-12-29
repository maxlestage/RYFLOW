//! Le catalogue : une liste d'extensions sur le Web, et un fichier par extension.
//! Chacun peut avoir le sien ; l'empreinte dit que le fichier reçu est celui de la liste.

use crate::{EXTENSION_FILE, Extension};
use ryflow_core::{Error, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// L'adresse du catalogue de RYFLOW.
pub const CATALOG: &str = "https://maxlestage.github.io/RYFLOW/catalogue/";
/// Le nom de sa liste.
pub const INDEX: &str = "index.json";
/// Une extension est faite de textes : elle reste petite.
const LARGEST: usize = 2_000_000;

/// Une ligne du catalogue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    /// L'identifiant de l'extension.
    pub id: String,
    /// Son nom.
    pub name: String,
    /// Sa version.
    pub version: String,
    /// La version de RYFLOW dont elle a besoin.
    pub ryflow: String,
    /// Ce qu'elle fait.
    pub description: String,
    /// Ce qu'elle ajoute.
    pub kinds: Vec<crate::Kind>,
    /// Les permissions qu'elle demande.
    pub permissions: Vec<String>,
    /// Les serveurs à qui elle parle.
    pub servers: Vec<String>,
    /// Son fichier, à côté de la liste.
    pub file: String,
    /// L'empreinte de ce fichier.
    pub sha256: String,
}

/// Une extension dans un seul fichier.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Bundle {
    /// Le format du fichier.
    pub format: u32,
    /// Ses fichiers, par leur chemin.
    pub files: BTreeMap<String, String>,
}

/// Met une extension dans un seul fichier.
pub fn pack(folder: &Path) -> Result<(Extension, String)> {
    fn walk(folder: &Path, before: &str, files: &mut BTreeMap<String, String>) -> Result<()> {
        for entry in fs::read_dir(folder).map_err(|e| Error::io(folder, e))?.flatten() {
            let (path, name) = (entry.path(), entry.file_name().to_string_lossy().into_owned());
            let kind = entry.file_type().map_err(|e| Error::io(&path, e))?;
            // Les bibliothèques de RYFLOW reviennent à l'arrivée, à la version du projet.
            if name.starts_with('.') || (before.is_empty() && name == "build") || (before == "src/" && name == "ryflow") {
                continue;
            }
            if kind.is_dir() {
                walk(&path, &format!("{before}{name}/"), files)?;
            } else if kind.is_file() {
                files.insert(format!("{before}{name}"), fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?);
            }
        }
        Ok(())
    }
    let about = Extension::read(folder)?;
    let mut files = BTreeMap::new();
    walk(folder, "", &mut files)?;
    let text = serde_json::to_string(&Bundle { format: 1, files }).map_err(|e| Error::Invalid(e.to_string()))?;
    if text.len() > LARGEST {
        return Err(Error::Invalid(format!("{} est trop grosse : {LARGEST} octets au plus", about.name)));
    }
    Ok((about, text))
}

/// Écrit un catalogue : chaque extension de `from` dans `to`, et leur liste.
pub fn index(from: &Path, to: &Path) -> Result<Vec<Entry>> {
    fs::create_dir_all(to).map_err(|e| Error::io(to, e))?;
    let mut folders: Vec<_> = fs::read_dir(from).map_err(|e| Error::io(from, e))?.flatten().map(|e| e.path()).collect();
    folders.sort();
    let mut all = Vec::new();
    for folder in folders.iter().filter(|f| f.join(EXTENSION_FILE).is_file()) {
        let (about, text) = pack(folder)?;
        let file = format!("{}-{}.json", about.id, about.version);
        fs::write(to.join(&file), &text).map_err(|e| Error::io(to.join(&file), e))?;
        all.push(Entry {
            sha256: ryflow_package::sum(text.as_bytes()),
            file,
            id: about.id,
            name: about.name,
            version: about.version.to_string(),
            ryflow: about.ryflow.to_string(),
            description: about.description,
            kinds: about.kinds,
            permissions: about.permissions,
            servers: about.servers,
        });
    }
    let text = serde_json::to_string_pretty(&all).map_err(|e| Error::Invalid(e.to_string()))?;
    fs::write(to.join(INDEX), text + "\n").map_err(|e| Error::io(to.join(INDEX), e))?;
    Ok(all)
}

/// Lit un fichier du catalogue : d'une adresse https, ou d'un dossier de cette machine.
fn read(catalog: &str, name: &str) -> Result<String> {
    if catalog.starts_with("https://") {
        let address = format!("{}/{name}", catalog.trim_end_matches('/'));
        return ryflow_rythme::download(&address);
    }
    if catalog.contains("://") {
        return Err(Error::Invalid(format!("« {catalog} » : un catalogue se lit en https, ou dans un dossier")));
    }
    let path = Path::new(catalog).join(name);
    fs::read_to_string(&path).map_err(|e| Error::io(&path, e))
}

/// Les extensions d'un catalogue.
fn entries(catalog: &str) -> Result<Vec<Entry>> {
    serde_json::from_str(&read(catalog, INDEX)?).map_err(|e| Error::Invalid(format!("{catalog} : une liste illisible ({e})")))
}

/// Celles dont le nom, l'identifiant ou la description contient ce mot.
pub fn find(catalog: &str, word: &str) -> Result<Vec<Entry>> {
    let word = word.to_lowercase();
    let has = |t: &str| t.to_lowercase().contains(&word);
    Ok(entries(catalog)?
        .into_iter()
        .filter(|e| has(&e.id) || has(&e.name) || has(&e.description) || e.kinds.iter().any(|k| has(k.label())))
        .collect())
}

impl Entry {
    /// Reçoit l'extension, et vérifie que c'est bien celle de la liste.
    pub fn fetch(&self, catalog: &str) -> Result<Bundle> {
        if self.file.contains(['/', '\\']) || self.file.starts_with('.') {
            return Err(Error::Invalid(format!("{} : « {} » n'est pas un fichier du catalogue", self.id, self.file)));
        }
        let text = read(catalog, &self.file)?;
        if ryflow_package::sum(text.as_bytes()) != self.sha256 {
            return Err(Error::Invalid(format!("{} : le fichier reçu n'est pas celui du catalogue ; rien n'est ajouté", self.id)));
        }
        serde_json::from_str(&text).map_err(|e| Error::Invalid(format!("{} : {e}", self.id)))
    }
}

/// Écrit les fichiers d'une extension dans un dossier neuf. Aucun n'en sort.
pub fn unpack(bundle: &Bundle, folder: &Path) -> Result<()> {
    let plain = |p: &str| {
        !p.is_empty() && p.len() <= 100 && !p.starts_with('.') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
    };
    if let Some(wrong) = bundle.files.keys().find(|p| !p.split('/').all(plain)) {
        return Err(Error::Invalid(format!("l'extension veut écrire « {wrong} » : refusé")));
    }
    let Some(about) = bundle.files.get(EXTENSION_FILE) else {
        return Err(Error::Invalid(format!("ce n'est pas une extension : {EXTENSION_FILE} manque")));
    };
    Extension::parse(about)?;
    for (path, text) in &bundle.files {
        let path = folder.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        fs::write(&path, text).map_err(|e| Error::io(&path, e))?;
    }
    libraries(folder)
}

/// Écrit les bibliothèques de RYFLOW dans une extension : son code s'en sert, ses tests aussi.
pub fn libraries(folder: &Path) -> Result<()> {
    for (path, text) in ryflow_rythme::LIBRARIES {
        let path = folder.join(path);
        if fs::read_to_string(&path).ok().as_deref() == Some(text) {
            continue;
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        fs::write(&path, text).map_err(|e| Error::io(&path, e))?;
    }
    Ok(())
}
