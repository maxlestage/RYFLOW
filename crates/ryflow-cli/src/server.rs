//! Le serveur de l'application : une application FACILE qui donne la version
//! Web et, si le projet en a, les routes de `server/api.ry`.

use crate::web::Purpose;
use crate::{live, web};
use ryflow_core::{Error, FACILE, Project, Result};
use ryflow_ui_ir::Value;
use std::fs;
use std::path::Path;
use std::time::Duration;

/// Le dossier que FACILE sert, complet : il se copie tel quel sur une machine.
pub const FOLDER: &str = "build/server";
/// Le code du serveur, dans le projet.
pub const SOURCE: &str = "server";
/// Ce que `ryflow dev` a vu passer : le journal des actions, pour les outils de diagnostic.
pub const JOURNAL: &str = "build/server/journal.json";
/// Le fichier qui définit `routes(serveur)`.
const API: &str = "server/api.ry";

/// Pendant `ryflow dev`, la page demande si l'application a été refaite, et change d'elle-même.
const RELOAD: &str = include_str!("dev.js");
/// Le journal, l'état, l'écran et la vitesse, à côté de l'application.
const TOOLS: &str = include_str!("outils.js");
/// Ce que l'aperçu du Studio répond au Studio.
const PREVIEW: &str = include_str!("../studio/apercu.js");

/// Le projet a-t-il un serveur ?
pub fn exists(project: &Project) -> bool {
    project.root().join(API).is_file()
}

/// Écrit le serveur, à partir de `build/web`, et le vérifie.
pub fn build(project: &Project, purpose: Purpose) -> Result<()> {
    let folder = project.root().join(FOLDER);
    let web = folder.join("web");
    replace(&project.root().join(web::FOLDER), &web)?;
    for name in ["assets", live::FOLDER] {
        fs::create_dir_all(web.join(name)).map_err(|e| Error::io(&web, e))?;
    }
    let source = project.root().join(SOURCE);
    let code = folder.join(SOURCE);
    replace(&source, &code)?;
    // FACILE cherche les tests à côté de `app.ry`, et une seule fois.
    replace(&source.join("tests"), &folder.join("tests"))?;
    let copied = code.join("tests");
    if copied.is_dir() {
        fs::remove_dir_all(&copied).map_err(|e| Error::io(&copied, e))?;
    }
    packages(project, &folder)?;
    let mut app = "# Écrit par RYFLOW : l'application et son serveur, servis par FACILE.\n".to_string();
    if exists(project) {
        app.push_str("use server/api\n");
    }
    let (script, routes) = if purpose.is_live() {
        let path = web.join(live::FOLDER).join("dev.js");
        fs::write(&path, RELOAD).map_err(|e| Error::io(&path, e))?;
        let path = path.with_file_name("outils.js");
        fs::write(&path, TOOLS).map_err(|e| Error::io(&path, e))?;
        // Le Studio dit quoi montrer du doigt, à la place des outils de `ryflow dev`.
        let path = path.with_file_name("apercu.js");
        let preview = if purpose == Purpose::Studio { PREVIEW } else { "" };
        fs::write(&path, preview).map_err(|e| Error::io(&path, e))?;
        // Écrite en dernier : la page ne se recharge que sur une version entière.
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        project.write(format!("{FOLDER}/version"), &stamp.to_string())?;
        (
            " |> replace(\"</head>\" \"<script src=\\\"_ryflow/dev.js?v=1\\\"></script><script src=\\\"_ryflow/outils.js?v=1\\\"></script><script src=\\\"_ryflow/apercu.js?v=1\\\"></script></head>\")",
            "\n  |> on_get(\"/_ryflow_dev\" fn(req) = unwrap(read_file(\"version\")) |> with_header(\"cache-control\" \"no-store\"))\n  |> on_post(\"/_ryflow_journal\" fn(req) = do\n    unwrap(write_file(\"journal.json\" to_json(unwrap_or(req.json() []))))\n    json(true)\n  end)",
        )
    } else {
        ("", "")
    };
    app.push_str(&format!(
        "\nfn _page(req) = unwrap(read_file(\"web/index.html\")){script}\n  |> with_header(\"content-type\" \"text/html; charset=utf-8\")\n  |> with_header(\"cache-control\" \"no-cache\")\n  |> with_header(\"permissions-policy\" \"{}\")\n\nfn _garde(req) = unwrap(read_file(\"web/sw.js\")) |> with_header(\"content-type\" \"text/javascript; charset=utf-8\") |> with_header(\"cache-control\" \"no-cache\")\n\napp({})\n  |> on_get(\"/\" _page)\n  |> on_get(\"/sw.js\" _garde)\n  |> assets(\"/assets\" \"web/assets\")\n  |> assets(\"/_ryflow\" \"web/_ryflow\"){routes}\n",
        permissions(project),
        Value::from(project.manifest.app.name.as_str()).to_rythme()
    ));
    if exists(project) {
        // Un autre site ne peut pas écrire à la place de la personne.
        app.push_str("  |> middleware(mw.csrf())\n  |> api.routes\n");
        // Ce que FACILE dit lui-même, comme un mot de passe refusé, dans la langue de l'application.
        let language = if project.manifest.app.language.starts_with("fr") { "fr" } else { "en" };
        app.push_str(&format!("  |> settings({{lang: \"{language}\"}})\n"));
    }
    project.write(format!("{FOLDER}/app.ry"), &app)?;
    let checked = FACILE.run(project.root(), &["check", FOLDER, "--lang", "fr"], Duration::from_secs(60))?;
    if checked.ok { Ok(()) } else { Err(Error::Program(format!("{}{}", checked.stdout, checked.stderr).trim().to_string())) }
}

/// Ce que la page peut demander à l'appareil : rien qui ne soit déclaré dans `[permissions]`.
fn permissions(project: &Project) -> String {
    let asked = &project.manifest.permissions;
    [("camera", asked.camera), ("microphone", asked.microphone), ("geolocation", asked.location)]
        .map(|(name, yes)| format!("{name}=({})", if yes { "self" } else { "" }))
        .join(", ")
}

/// Copie les paquets à côté du serveur : son dossier se suffit à lui-même.
fn packages(project: &Project, folder: &Path) -> Result<()> {
    let to = folder.join("paquets");
    if to.exists() {
        fs::remove_dir_all(&to).map_err(|e| Error::io(&to, e))?;
    }
    let toml = folder.join("rythme.toml");
    let found = ryflow_rythme::packages(project)?;
    if found.is_empty() {
        return if toml.exists() { fs::remove_file(&toml).map_err(|e| Error::io(&toml, e)) } else { Ok(()) };
    }
    let mut text = "# Écrit par RYFLOW.\nname = \"projet\"\nversion = \"0.1.0\"\n\n[dependencies]\n".to_string();
    for (name, package) in found {
        let copy = to.join(&name);
        replace(&package.folder.join("src"), &copy.join("src"))?;
        let about = package.folder.join("rythme.toml");
        if about.is_file() {
            fs::create_dir_all(&copy).map_err(|e| Error::io(&copy, e))?;
            fs::copy(&about, copy.join("rythme.toml")).map_err(|e| Error::io(&about, e))?;
        }
        text.push_str(&format!("{name} = {{ path = \"paquets/{name}\" }}\n"));
    }
    fs::write(&toml, text).map_err(|e| Error::io(&toml, e))
}

/// Lance les tests de `server/tests`, avec le serveur en mémoire.
pub fn test(project: &Project) -> Result<bool> {
    if !project.root().join(SOURCE).join("tests").is_dir() {
        return Ok(true);
    }
    let output = FACILE.run(project.root(), &["test", FOLDER, "--lang", "fr"], Duration::from_secs(600))?;
    print!("{}{}", output.stdout, output.stderr);
    Ok(output.ok)
}

/// Remplace un dossier de `build` par la copie d'un autre, s'il existe.
fn replace(from: &Path, to: &Path) -> Result<()> {
    if to.exists() {
        fs::remove_dir_all(to).map_err(|e| Error::io(to, e))?;
    }
    if from.is_dir() { web::copy(from, to) } else { Ok(()) }
}
