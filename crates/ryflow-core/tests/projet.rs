//! Le modèle de projet : identifiants, versions, manifeste, création.

use ryflow_core::{AppId, Color, DARK, Error, LIGHT, Manifest, Project, Version, folder_name};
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
    for (wrong, expected) in [
        ("[theme]\nradius = 40", "theme.radius va de 0 à 32"),
        ("[theme]\ntext = 60", "theme.text va de 80 à 130"),
        ("[theme]\nspacing = 20", "theme.spacing va de 50 à 200"),
        ("[theme]\nmaterial = \"bois\"", "material"),
        ("[theme]\nfont = \"comic\"", "comic"),
        ("[theme]\nbackdrop = \"photo\"", "photo"),
        ("[theme.light]\naccent = \"bleu\"", "« bleu » n'est pas une couleur"),
        ("[theme.dark]\naccent = \"#12345é\"", "n'est pas une couleur"),
        ("[theme.dark]\nacent = \"#123456\"", "acent"),
        ("[dependencies]\nOutils = { path = \"a\" }", "un nom de paquet"),
        ("[dependencies]\nryflow = { path = \"a\" }", "pris par RYFLOW"),
        ("[dependencies]\na = { git = \"https://a.fr/x\" }", "un paquet s'écrit"),
        ("[dependencies]\na = { path = \"a\", tag = \"v1\" }", "un paquet s'écrit"),
        ("[dependencies]\na = { git = \"http://a.fr/x\", tag = \"v1\" }", "https://"),
        ("[dependencies]\na = { git = \"https://moi:secret@a.fr/x\", tag = \"v1\" }", "sans mot de passe"),
        ("[dependencies]\na = { git = \"https://a.fr/x\", tag = \"--upload-pack=x\" }", "n'est pas une étiquette"),
        ("[dependencies]\na = { git = \"https://a.fr/x\", commit = \"abc\" }", "40"),
    ] {
        let said = refuse(&format!("{VALID}{wrong}\n"));
        assert!(said.contains(expected), "{wrong} : {said}");
    }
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

#[test]
fn les_couleurs_se_lisent_bien() -> Result<(), Box<dyn std::error::Error>> {
    let style = |text: &str| Manifest::parse(&format!("{VALID}{text}\n"), Path::new("project.ryflow")).map(|m| m.theme);
    // Celles de RYFLOW, d'abord.
    assert_eq!(style("")?.advice(), Vec::<String>::new());
    let pale = style("[theme.light]\naccent = \"#ffee88\"")?;
    let advice = pale.advice();
    assert_eq!(advice.len(), 2, "{advice:?}");
    assert!(advice[0].contains("[theme.light] : `accent` #ffee88 se lit mal sur `background`"), "{advice:?}");
    // Le texte des boutons suit la couleur choisie.
    assert_eq!(pale.light.palette(LIGHT).on_accent.to_string(), "#000000");
    // Le texte et les liens restent lisibles sur les formes du fond, quel que soit `accent`.
    for accent in ["#1a56d6", "#a83c12", "#0b6b3a", "#7a1fa2", "#8a5a00"] {
        let p = style(&format!("[theme]\nbackdrop = \"color\"\n[theme.light]\naccent = \"{accent}\""))?.light.palette(LIGHT);
        for tint in p.tints() {
            assert!(tint != p.background, "{accent} : une forme invisible");
            assert!(
                p.text.contrast(tint) >= 4.5 && p.accent.contrast(tint) >= f64::min(4.5, p.accent.contrast(p.background)),
                "{accent} sur {tint}"
            );
        }
    }
    assert_eq!(style("[theme.light]\naccent = \"#102030\"")?.light.palette(LIGHT).on_accent.to_string(), "#ffffff");
    // Une couleur choisie dans l'application se lit partout, même pâle ou très sombre.
    let chosen = style(
        "[theme]\nbackdrop = \"color\"\n[theme.accents]\npale = \"#ffee88\"\nnuit = \"#0a0a20\"\nbleu = \"#1a56d6\"\ngris = \"#808080\"",
    )?
    .accents;
    assert_eq!(chosen.len(), 4);
    for color in chosen.values() {
        for (dark, base) in [(false, LIGHT), (true, DARK)] {
            let p = base.accented(*color);
            assert!(p.accent.contrast(p.background) >= 4.5 && p.accent.contrast(p.surface) >= 4.5, "{color}, {dark}");
            assert!(p.on_accent.contrast(p.accent) >= 4.5, "{color}, {dark}");
            assert!(p.tints().iter().all(|t| p.text.contrast(*t) >= 4.5), "{color}, {dark}");
            let sharp = p.contrasted(dark);
            assert!(sharp.accent.contrast(sharp.background) >= 7.0 && sharp.on_accent.contrast(sharp.accent) >= 7.0, "{color}, {dark}");
        }
    }
    // Une couleur qui se lit déjà bien n'est pas touchée.
    assert_eq!(LIGHT.accented(chosen["bleu"]).accent, chosen["bleu"]);
    assert!(style("[theme.accents]\n\"Bleu ciel\" = \"#1a56d6\"").is_err());
    assert_eq!(format!("{:.1}", Color::new(0, 0, 0).contrast(Color::new(255, 255, 255))), "21.0");
    Ok(())
}
