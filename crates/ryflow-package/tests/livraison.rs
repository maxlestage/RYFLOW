//! Un paquet se refait à l'identique, se vérifie, et ne laisse sortir aucun secret.

use ryflow_package::{Key, PublicKey, SIGNATURE, SUMS, archive, leaks, seal, sum, verify};
use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};

type Outcome = Result<(), Box<dyn Error>>;

fn folder(name: &str) -> Result<PathBuf, Box<dyn Error>> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(folder.join("a/b"))?;
    fs::write(folder.join("a/b/deux.txt"), "deux")?;
    fs::write(folder.join("un.txt"), "un")?;
    Ok(folder)
}

#[test]
fn la_meme_archive() -> Outcome {
    let from = folder("archive")?;
    let to = from.with_extension("zip");
    archive(&from, &to)?;
    let first = fs::read(&to)?;
    std::thread::sleep(std::time::Duration::from_millis(1100));
    fs::write(from.join("un.txt"), "un")?;
    archive(&from, &to)?;
    assert!(fs::read(&to)? == first && first.starts_with(b"PK"));
    Ok(())
}

#[test]
fn les_empreintes_et_la_signature() -> Outcome {
    assert_eq!(sum(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    let from = folder("sceau")?;
    let path = from.with_extension("cle");
    let _ = fs::remove_file(&path);
    let key = Key::create(&path)?;
    assert!(Key::create(&path).is_err(), "une clé ne s'écrase pas");
    let public = PublicKey::parse(&key.public().to_string())?;
    assert_eq!(seal(&from, Some(&Key::read(&path)?))?, ["a/b/deux.txt", "un.txt"]);
    assert_eq!(verify(&from, Some(&public))?, 2);
    let _ = fs::remove_file(from.with_extension("autre"));
    let other = Key::create(&from.with_extension("autre"))?;
    assert!(verify(&from, Some(&other.public())).is_err());
    // Un fichier changé, un en trop, un qui manque ; puis des empreintes refaites sans la clé.
    fs::write(from.join("un.txt"), "UN")?;
    fs::write(from.join("trois.txt"), "")?;
    fs::remove_file(from.join("a/b/deux.txt"))?;
    let said = verify(&from, None).err().map(|e| e.to_string()).unwrap_or_default();
    assert!(said.contains("un.txt a changé") && said.contains("trois.txt est en trop") && said.contains("deux.txt manque"), "{said}");
    let signature = fs::read(from.join(SIGNATURE))?;
    seal(&from, None)?;
    fs::write(from.join(SIGNATURE), signature)?;
    assert!(verify(&from, None).is_ok() && verify(&from, Some(&public)).is_err());
    assert!(fs::read_to_string(from.join(SUMS))?.lines().count() == 2);
    Ok(())
}

#[test]
fn aucun_secret_ne_sort() -> Outcome {
    let from = folder("secret")?;
    assert!(leaks(&from, &from)?.is_empty());
    let root = folder("secret-projet")?;
    fs::write(root.join(".env"), "# note\nMOT_DE_PASSE=\"azertyuiop\"\nPORT=3000\n")?;
    fs::write(from.join("app.js"), "const mot = 'azertyuiop'; const port = 3000;")?;
    fs::write(from.join("a/jeton.txt"), format!("x ghp_{} y", "a1".repeat(18)))?;
    fs::write(from.join("a/faux.txt"), "ghp_court AKIAcourt sk_live_ exempleghp_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")?;
    fs::write(from.join("cle.pem"), "-----BEGIN PRIVATE KEY-----")?;
    let found = leaks(&from, &root)?;
    assert_eq!(found.len(), 4, "{found:?}");
    assert!(found.iter().any(|f| f.contains("MOT_DE_PASSE")) && !found.iter().any(|f| f.contains("azertyuiop")));
    Ok(())
}
