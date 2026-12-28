//! Le serveur de l'application : une application FACILE qui donne la version
//! Web et, si le projet en a, les routes de `server/api.ry`.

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
/// Le fichier qui définit `routes(serveur)`.
const API: &str = "server/api.ry";

/// Pendant `ryflow dev`, la page demande si l'application a été refaite.
const RELOAD: &str = "let avant = null;
setInterval(async () => {
  try {
    const maintenant = await (await fetch(\"/_ryflow_dev\", {cache: \"no-store\"})).text();
    if (avant !== null && maintenant !== avant) location.reload();
    avant = maintenant;
  } catch (_) {}
}, 700);
";

/// Le projet a-t-il un serveur ?
pub fn exists(project: &Project) -> bool {
    project.root().join(API).is_file()
}

/// Écrit le serveur, à partir de `build/web`, et le vérifie.
pub fn build(project: &Project, dev: bool) -> Result<()> {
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
    let mut app = "# Écrit par RYFLOW : l'application et son serveur, servis par FACILE.\n".to_string();
    if exists(project) {
        app.push_str("use server/api\n");
    }
    let (script, routes) = if dev {
        let path = web.join(live::FOLDER).join("dev.js");
        fs::write(&path, RELOAD).map_err(|e| Error::io(&path, e))?;
        // Écrite en dernier : la page ne se recharge que sur une version entière.
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
        project.write(format!("{FOLDER}/version"), &stamp.to_string())?;
        (
            " |> replace(\"</head>\" \"<script src=\\\"_ryflow/dev.js?v=1\\\" defer></script></head>\")",
            "\n  |> on_get(\"/_ryflow_dev\" fn(req) = unwrap(read_file(\"version\")) |> with_header(\"cache-control\" \"no-store\"))",
        )
    } else {
        ("", "")
    };
    app.push_str(&format!(
        "\nfn _page(req) = unwrap(read_file(\"web/index.html\")){script}\n  |> with_header(\"content-type\" \"text/html; charset=utf-8\")\n  |> with_header(\"cache-control\" \"no-cache\")\n\napp({})\n  |> on_get(\"/\" _page)\n  |> assets(\"/assets\" \"web/assets\")\n  |> assets(\"/_ryflow\" \"web/_ryflow\"){routes}\n",
        Value::from(project.manifest.app.name.as_str()).to_rythme()
    ));
    if exists(project) {
        // Un autre site ne peut pas écrire à la place de la personne.
        app.push_str("  |> middleware(mw.csrf())\n  |> api.routes\n");
    }
    project.write(format!("{FOLDER}/app.ry"), &app)?;
    let checked = FACILE.run(project.root(), &["check", FOLDER, "--lang", "fr"], Duration::from_secs(60))?;
    if checked.ok { Ok(()) } else { Err(Error::Program(format!("{}{}", checked.stdout, checked.stderr).trim().to_string())) }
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
