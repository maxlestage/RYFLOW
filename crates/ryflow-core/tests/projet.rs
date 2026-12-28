//! Le modèle de projet : identifiants, versions, manifeste, création.

use ryflow_core::{AppId, Error, Manifest, Project, Version, folder_name};
use std::path::Path;

const VALID: &str = "format = 1\nryflow = \"0.1\"\n[app]\nid = \"com.exemple.carnet\"\nname = \"Carnet\"\nversion = \"1.2\"\n";

fn refuse(text: &str) -> String {
    match Manifest::parse(text, Path::new("project.ryflow")) {
        Ok(_) => String::new(),
        Err(e) => e.to_string(),
    }
}

#[test]
fn identifiants() {
    for ok in ["app.carnet", "com.exemple.app2"] {
        assert!(AppId::new(ok).is_ok(), "{ok}");
    }
    for wrong in ["", "carnet", "Com.exemple", "com..x", "com.2x", "com.exemple.", "com.é", "com.a b"] {
        assert!(AppId::new(wrong).is_err(), "{wrong}");
    }
    for wrong in ["", "../ailleurs", "a/b", "2app", "mon app", "é", "-x", "."] {
        assert!(folder_name(wrong).is_err(), "{wrong}");
    }
}

#[test]
fn versions() -> Result<(), Error> {
    assert_eq!(Version::parse("1.2")?.to_string(), "1.2.0");
    for wrong in ["", "1.", "1.2.3.4", "+1", "a", "99999999999"] {
        assert!(Version::parse(wrong).is_err(), "{wrong}");
    }
    assert!(Version::parse("0.1.3")?.satisfies(Version::parse("0.1.0")?));
    assert!(!Version::parse("0.2.0")?.satisfies(Version::parse("0.1.0")?));
    assert!(!Version::parse("1.0.0")?.satisfies(Version::parse("1.1.0")?));
    assert!(Version::parse("1.4.0")?.satisfies(Version::parse("1.1.0")?));
    Ok(())
}

#[test]
fn manifeste_valide_et_relu() -> Result<(), Error> {
    let manifest = Manifest::parse(VALID, Path::new("project.ryflow"))?;
    assert!(manifest.targets.web && !manifest.permissions.camera);
    assert_eq!(Manifest::parse(&manifest.to_toml()?, Path::new("project.ryflow"))?, manifest);
    Ok(())
}

#[test]
fn manifeste_strict() {
    assert!(refuse(&VALID.replace("format = 1", "format = 2")).contains("format 2 inconnu"));
    assert!(refuse(&VALID.replace("\"0.1\"", "\"9.0\"")).contains("demande RYFLOW 9.0.0"));
    assert!(refuse(&format!("{VALID}[permissions]\ncamrea = true\n")).contains("camrea"));
    assert!(refuse(&format!("{VALID}couleur = 1\n")).contains("couleur"));
    assert!(refuse(&format!("{VALID}[targets]\nweb = false\n")).contains("au moins une plateforme"));
    for wrong in ["https://a.fr", "a", "a.fr/x", "A.fr", "a.fr:80", "*.a.fr", "-a.fr", "x@a.fr"] {
        assert!(refuse(&format!("{VALID}[network]\nservers = [\"{wrong}\"]\n")).contains("nom d'un serveur"), "{wrong}");
    }
    assert_eq!(refuse(&format!("{VALID}[network]\nservers = [\"api.a-b.fr\"]\n")), "");
    assert!(refuse(&VALID.replace("Carnet", " ")).contains("app.name"));
    assert!(refuse(&format!("{VALID}language = \"français\"\n")).contains("code de langue"));
}

#[test]
fn creer_puis_ouvrir_sans_rien_ecraser() -> Result<(), Box<dyn std::error::Error>> {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("creer");
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder)?;
    let made = Project::create(&folder, "Mon_App", &[("src/app.ry", "x")])?;
    assert_eq!(made.manifest.app.id.as_str(), "app.monapp");
    assert_eq!(Project::open(&made.root().join("src"))?.manifest, made.manifest);
    assert!(Project::create(&folder, "Mon_App", &[]).is_err());
    assert_eq!(std::fs::read_to_string(made.root().join("src/app.ry"))?, "x");
    Ok(())
}
