//! Le journal des opérations sensibles : `.ryflow/journal.log`, dans le projet.
//!
//! Il dit quand, quelle commande et si elle a abouti ; jamais le contenu d'un message, qui
//! pourrait citer un secret. Il reste sur la machine : son dossier s'ignore lui-même dans Git.

use ryflow_core::{Project, Result, VERSION};
use std::io::Write as _;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

const FOLDER: &str = ".ryflow";
/// Au-delà, le journal repart de sa seconde moitié.
const LIMIT: u64 = 256 * 1024;

/// Les commandes qui ajoutent du code d'ailleurs, l'exécutent, ouvrent un port, ou font des livrables.
fn sensitive(words: &[&str]) -> bool {
    matches!(words, ["add" | "remove" | "import" | "run" | "install" | "package" | "verify" | "key" | "studio" | "build", ..])
}

/// Note cette commande et son issue. Un journal qui ne s'écrit pas n'arrête rien.
pub fn note(words: &[&str], outcome: &Result<()>) {
    if !sensitive(words) {
        return;
    }
    if let Ok(project) = Project::open(Path::new(".")) {
        let _ = write(&project, words, outcome.is_ok());
    }
}

fn write(project: &Project, words: &[&str], done: bool) -> std::io::Result<()> {
    let folder = project.root().join(FOLDER);
    std::fs::create_dir_all(&folder)?;
    let path = folder.join("journal.log");
    if !folder.join(".gitignore").exists() {
        std::fs::write(folder.join(".gitignore"), "*\n")?;
    }
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > LIMIT) {
        let lines = std::fs::read_to_string(&path)?;
        let kept: Vec<&str> = lines.lines().skip(lines.lines().count() / 2).collect();
        std::fs::write(&path, kept.join("\n") + "\n")?;
    }
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let command: String = words.join(" ").chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let outcome = if done { "fait" } else { "refusé" };
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{} ryflow {VERSION} {command} : {outcome}", stamp(now))
}

/// La date et l'heure universelles de ces secondes : `2026-12-29T13:05:00Z`.
fn stamp(seconds: u64) -> String {
    let (mut days, rest) = (seconds / 86_400, seconds % 86_400);
    let mut year = 1970;
    let leap = |y: u64| y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400));
    while days >= 365 + u64::from(leap(year)) {
        days -= 365 + u64::from(leap(year));
        year += 1;
    }
    let mut month = 1;
    for length in [31, 28 + u64::from(leap(year)), 31, 30, 31, 30, 31, 31, 30, 31, 30, 31] {
        if days < length {
            break;
        }
        days -= length;
        month += 1;
    }
    format!("{year}-{month:02}-{:02}T{:02}:{:02}:{:02}Z", days + 1, rest / 3600, rest / 60 % 60, rest % 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_date_juste() {
        assert_eq!(stamp(0), "1970-01-01T00:00:00Z");
        assert_eq!(stamp(1_709_164_800), "2024-02-29T00:00:00Z");
        assert_eq!(stamp(1_798_549_500), "2026-12-29T13:05:00Z");
        assert_eq!(stamp(1_798_761_599), "2026-12-31T23:59:59Z");
    }
}
