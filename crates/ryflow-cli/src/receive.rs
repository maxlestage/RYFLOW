//! `ryflow receive LIEN` : une application dessinée sur un téléphone devient un projet.
//!
//! Le Studio et l'atelier mettent toute l'application dans l'adresse, après le `#` : son nom et
//! son code, et le thème s'il y en a un. Rien n'est téléchargé : tout est dans le lien.

use ryflow_core::{AppId, Error, MANIFEST_FILE, Manifest, Project, Result, Version};
use std::fs;
use std::path::Path;

/// Un lien plus long ne vient pas du Studio.
const LONGEST: usize = 400_000;

macro_rules! icons {
    ($($letter:literal),*) => { [$(($letter, include_bytes!(concat!("../studio/icones/", $letter, ".png")).as_slice())),*] };
}

/// Les icônes que le Studio donne aux applications installées, une par initiale.
const ICONS: [(&str, &[u8]); 36] = icons![
    "a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k", "l", "m", "n", "o", "p", "q", "r", "s", "t", "u", "v", "w", "x", "y", "z", "0",
    "1", "2", "3", "4", "5", "6", "7", "8", "9"
];

/// Ce que contient un lien : le nom, le code, et `project.ryflow` s'il a un thème.
struct Received {
    name: String,
    code: String,
    project: Option<String>,
}

fn wrong() -> Error {
    Error::Invalid("ce lien n'est pas celui d'une application : copiez-le depuis le Studio, avec Partager".to_string())
}

/// Le texte d'un morceau de lien : base64, dans l'alphabet des adresses.
fn unpack(piece: &str) -> Result<String> {
    let mut bytes = Vec::with_capacity(piece.len() * 3 / 4);
    let (mut held, mut bits) = (0u32, 0u32);
    for c in piece.bytes() {
        let value = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' | b'+' => 62,
            b'_' | b'/' => 63,
            _ => return Err(wrong()),
        };
        held = (held << 6) | u32::from(value);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            bytes.push(u8::try_from((held >> bits) & 0xff).unwrap_or_default());
        }
    }
    String::from_utf8(bytes).map_err(|_| wrong())
}

fn read(link: &str) -> Result<Received> {
    let link = link.trim();
    if link.len() > LONGEST {
        return Err(wrong());
    }
    let (_, place) = link.split_once("#/").ok_or_else(wrong)?;
    let parts: Vec<&str> = place.split('/').collect();
    let (packet, theme) = match parts.as_slice() {
        ["app", theme, packet, ..] => (*packet, (*theme != "0").then(|| unpack(theme)).transpose()?),
        ["recevoir" | "essai", packet, ..] => (*packet, None),
        _ => return Err(wrong()),
    };
    let [name, code]: [String; 2] = serde_json::from_str(&unpack(packet)?).map_err(|_| wrong())?;
    Ok(Received { name, code, project: theme })
}

/// Sans accent ni signe, pour un dossier et un identifiant : « L'été à Nîmes » donne `LEteANimes`.
fn plain(name: &str) -> String {
    let fold = |c: char| match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'ç' => 'c',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ñ' => 'n',
        'ô' | 'ö' | 'ó' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        other => other,
    };
    let mut out = String::new();
    let mut first = true;
    for c in name.chars().flat_map(char::to_lowercase).map(fold) {
        if c.is_ascii_alphanumeric() {
            // Un identifiant ne commence pas par un chiffre.
            if out.is_empty() && c.is_ascii_digit() {
                out.push_str("App");
            }
            out.push(if first { c.to_ascii_uppercase() } else { c });
            first = false;
        } else {
            first = true;
        }
    }
    out.truncate(40);
    if out.is_empty() { "Application".to_string() } else { out }
}

/// Écrit le projet dans un dossier à son nom. `id` et `version` sont ceux du magasin, s'il y en a.
pub fn receive(link: &str, id: Option<&str>, version: Option<&str>) -> Result<()> {
    let received = read(link)?;
    let name = plain(&received.name);
    let mut files: Vec<(&str, &str)> = crate::templates::files(crate::templates::FIRST)?;
    files.retain(|(path, _)| !path.starts_with("tests/"));
    let test = "use ../src/app\nuse ../src/ryflow/net\n\ntest \"le premier écran se dessine\"\n  assert(app.view(net.state(app.init())) != ())\nend\n";
    for file in &mut files {
        if file.0 == ryflow_rythme::APP_PATH {
            file.1 = &received.code;
        }
    }
    files.push(("tests/app_test.ry", test));
    let mut project = Project::create(Path::new("."), &name, &files)?;
    let manifest = &mut project.manifest;
    if !received.name.trim().is_empty() {
        manifest.app.name = received.name.trim().chars().take(60).collect();
    }
    if let Some(text) = &received.project {
        let theirs = Manifest::parse(text, Path::new(MANIFEST_FILE))?;
        manifest.theme = theirs.theme;
        manifest.app.language = theirs.app.language;
        manifest.app.theme = theirs.app.theme;
    }
    if let Some(id) = id.filter(|i| !i.trim().is_empty()) {
        manifest.app.id = AppId::new(id.trim())?;
    }
    if let Some(version) = version.filter(|v| !v.trim().is_empty()) {
        manifest.app.version = Version::parse(version.trim())?;
    }
    // Ce que le code demande à l'appareil se déclare : la personne qui s'en sert, elle, dira oui ou non.
    let uses = |what: &str| received.code.contains(&format!("device.{what}("));
    let given = &mut manifest.permissions;
    given.location |= uses("locate");
    given.microphone |= uses("record");
    given.notifications |= uses("notify");
    given.biometrics |= uses("unlock");
    given.camera |= uses("photo");
    given.photos |= uses("photo");
    let text = manifest.to_toml()?;
    project.write(MANIFEST_FILE, &text)?;
    let letter = name.chars().next().map(|c| c.to_ascii_lowercase().to_string()).unwrap_or_default();
    if let Some((_, icon)) = ICONS.iter().find(|(l, _)| *l == letter) {
        let path = project.root().join(crate::offline::ICON);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|e| Error::io(folder, e))?;
        }
        fs::write(&path, icon).map_err(|e| Error::io(&path, e))?;
    }
    println!("✓ {} est dans {name}/\n\n  cd {name}\n  ryflow build --target android", project.manifest.app.name);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_lien_se_lit() -> Result<()> {
        // ["Été","x = 1"]
        let link = "https://a.fr/studio/apercu/#/app/0/WyLDiXTDqSIsInggPSAxIl0";
        let received = read(link)?;
        assert_eq!((received.name.as_str(), received.code.as_str()), ("Été", "x = 1"));
        assert!(received.project.is_none() && read("https://a.fr/#/recevoir/WyLDiXTDqSIsInggPSAxIl0")?.name == "Été");
        for bad in [
            "",
            "https://a.fr",
            "https://a.fr/#/app/0",
            "https://a.fr/#/app/0/a%20b",
            "https://a.fr/#/app/0/AAAA",
            "#/autre/WyLDiXTDqSIsInggPSAxIl0",
        ] {
            assert!(read(bad).is_err(), "{bad}");
        }
        Ok(())
    }

    #[test]
    fn un_nom_devient_un_dossier() {
        assert_eq!(plain("L'été à Nîmes"), "LEteANimes");
        assert_eq!(plain("2048"), "App2048");
        assert_eq!(plain("🎉"), "Application");
    }
}
