//! Les hôtes natifs d'une application RYFLOW, écrits en entier à chaque construction :
//! un projet Gradle pour Android, un projet Xcode pour iOS. Chacun montre la même
//! interface, rangée dans l'application, et répond à ce qu'elle demande à l'appareil.
//!
//! RYFLOW ne remplace ni Gradle ni Xcode : il leur donne un projet prêt à construire.

mod android;
mod ios;

pub use android::{ANDROID_FOLDER, android};
pub use ios::{IOS_FOLDER, ios};

use ryflow_core::{Color, DARK, Error, LIGHT, Manifest, Project, Result, Version};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

/// Un fichier d'un projet natif : son chemin et son texte, où `{{nom}}` attend une valeur.
type Template = (&'static str, &'static str);

/// Ce que l'hôte natif d'une application sait faire, en une empreinte : elle change avec RYFLOW, avec
/// les permissions et avec la tenue. Une mise à jour à distance n'ouvre que l'hôte pour lequel elle
/// est faite ; les autres passent par le magasin.
pub fn host(project: &Project) -> String {
    let manifest = &project.manifest;
    let mut hash = Sha256::new();
    for (path, text) in android::FILES.iter().chain(&ios::FILES) {
        hash.update(path);
        hash.update(text);
    }
    hash.update(format!("{:?} {:?} {}", manifest.permissions, manifest.app.orientation, manifest.app.site));
    hash.finalize().iter().take(8).map(|b| format!("{b:02x}")).collect()
}

/// Remplace chaque `{{nom}}`. Un nom sans valeur est une faute de RYFLOW, pas du projet.
fn fill(text: &str, values: &[(&str, String)]) -> Result<String> {
    let mut out = text.to_string();
    for (name, value) in values {
        out = out.replace(&format!("{{{{{name}}}}}"), value);
    }
    match out.find("{{") {
        Some(at) => Err(Error::Invalid(format!("un modèle natif attend encore {}", out[at..].chars().take(20).collect::<String>()))),
        None => Ok(out),
    }
}

/// Écrit les fichiers d'un projet natif. Un fichier qui n'a pas changé garde sa date :
/// Gradle et Xcode ne refont que ce qui le doit.
fn write(project: &Project, folder: &str, files: &[Template], values: &[(&str, String)]) -> Result<()> {
    for (path, text) in files {
        let text = fill(text, values)?;
        let path = format!("{folder}/{path}");
        if fs::read_to_string(project.root().join(&path)).ok().as_deref() != Some(&text) {
            project.write(&path, &text)?;
        }
    }
    Ok(())
}

/// Remplace un dossier par une copie d'un autre.
fn mirror(from: &Path, to: &Path) -> Result<()> {
    if to.exists() {
        fs::remove_dir_all(to).map_err(|e| Error::io(to, e))?;
    }
    fn copy(from: &Path, to: &Path) -> Result<()> {
        fs::create_dir_all(to).map_err(|e| Error::io(to, e))?;
        for entry in fs::read_dir(from).map_err(|e| Error::io(from, e))? {
            let entry = entry.map_err(|e| Error::io(from, e))?;
            let (source, target) = (entry.path(), to.join(entry.file_name()));
            if source.is_dir() {
                copy(&source, &target)?;
            } else {
                fs::copy(&source, &target).map_err(|e| Error::io(&source, e))?;
            }
        }
        Ok(())
    }
    copy(from, to)
}

/// Un texte dans du XML.
fn xml(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Le numéro qui grandit avec la version, comme le demandent les magasins.
pub fn number(version: Version) -> Result<u32> {
    let Version { major, minor, patch } = version;
    let number = (major < 2000 && minor < 1000 && patch < 1000)
        .then_some(major * 1_000_000 + minor * 1000 + patch)
        .ok_or_else(|| Error::Invalid(format!("app.version : {version} est trop grande pour les magasins (1999.999.999 au plus)")))?;
    Ok(number.max(1))
}

/// Le fond clair, le fond sombre et la couleur principale.
fn colors(manifest: &Manifest) -> [Color; 3] {
    let (light, dark) = (manifest.theme.light.palette(LIGHT), manifest.theme.dark.palette(DARK));
    [light.background, dark.background, light.accent]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_modele_se_remplit() -> Result<()> {
        assert_eq!(fill("a {{b}} {{b}}", &[("b", "c".to_string())])?, "a c c");
        assert!(fill("{{oubli}}", &[]).is_err());
        assert_eq!(xml("<\"Léa\" & co>"), "&lt;&quot;Léa&quot; &amp; co&gt;");
        Ok(())
    }

    #[test]
    fn le_numero_suit_la_version() -> Result<()> {
        let of = |t: &str| Version::parse(t).and_then(number);
        assert!(of("0.0.0")? == 1 && of("0.9.12")? < of("0.10.0")? && of("0.999.999")? < of("1.0.0")?);
        assert!(of("0.1000.0").is_err());
        Ok(())
    }
}
