//! Un secret ne sort pas : ce qui se publie est relu avant.

use ryflow_core::{Error, Result};
use std::fs;
use std::path::Path;

/// Des clés que l'on reconnaît à leur début, et ce qui doit les suivre au moins.
const KNOWN: [(&str, usize, &str); 9] = [
    ("-----BEGIN PRIVATE KEY", 0, "une clé privée"),
    ("-----BEGIN RSA PRIVATE KEY", 0, "une clé privée"),
    ("-----BEGIN EC PRIVATE KEY", 0, "une clé privée"),
    ("-----BEGIN OPENSSH PRIVATE KEY", 0, "une clé privée"),
    ("github_pat_", 30, "un jeton GitHub"),
    ("ghp_", 30, "un jeton GitHub"),
    ("AKIA", 16, "une clé Amazon"),
    ("sk_live_", 16, "une clé Stripe"),
    ("xoxb-", 20, "un jeton Slack"),
];

/// Les secrets trouvés dans un dossier à publier : ceux qui se reconnaissent, et les valeurs
/// du fichier `.env` du projet. Chacun avec son fichier, jamais avec sa valeur.
pub fn leaks(folder: &Path, root: &Path) -> Result<Vec<String>> {
    let env = fs::read_to_string(root.join(".env")).unwrap_or_default();
    let own: Vec<(&str, &str)> = env
        .lines()
        .filter_map(|l| l.trim().trim_start_matches("export ").split_once('='))
        .map(|(name, value)| (name.trim(), value.trim().trim_matches(['"', '\''])))
        .filter(|(name, value)| !name.starts_with('#') && value.len() >= 8)
        .collect();
    let mut found = Vec::new();
    for name in crate::files(folder)? {
        let path = folder.join(&name);
        let last = name.rsplit('/').next().unwrap_or_default();
        if last == ".env" || last.ends_with(".pem") || last.ends_with(".p12") || last.ends_with(".keystore") || last.ends_with(".jks") {
            found.push(format!("{name} : ce genre de fichier garde des secrets"));
        }
        let bytes = fs::read(&path).map_err(|e| Error::io(&path, e))?;
        let has = |word: &[u8]| memmem(&bytes, word);
        found.extend(
            KNOWN.iter().filter(|(start, rest, _)| key(&bytes, start.as_bytes(), *rest)).map(|(_, _, what)| format!("{name} : {what}")),
        );
        found.extend(
            own.iter().filter(|(_, value)| has(value.as_bytes())).map(|(n, _)| format!("{name} : la valeur de {n}, du fichier .env")),
        );
    }
    Ok(found)
}

fn memmem(bytes: &[u8], word: &[u8]) -> bool {
    bytes.windows(word.len()).any(|w| w == word)
}

/// `start`, puis au moins `rest` lettres et chiffres, sans rien d'autre qui le précède.
fn key(bytes: &[u8], start: &[u8], rest: usize) -> bool {
    let plain = |b: &u8| b.is_ascii_alphanumeric() || b"_-".contains(b);
    bytes.windows(start.len()).enumerate().any(|(i, w)| {
        w == start
            && (rest == 0 || !i.checked_sub(1).and_then(|p| bytes.get(p)).is_some_and(plain))
            && bytes.iter().skip(i + start.len()).take_while(|b| plain(b)).count() >= rest
    })
}
