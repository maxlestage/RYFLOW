//! La commande `ryflow`.

mod dev;
mod web;

use ryflow_core::{Error, FACILE, Project, RYTHME, Result, Tool, VERSION};
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

const HELP: &str = "RYFLOW — Build Beyond Limits.

  ryflow new NOM              crée un projet
  ryflow dev [--port N]       ouvre l'application en local, et la refait à chaque changement
  ryflow check                vérifie le projet et son interface
  ryflow test                 lance les tests du projet
  ryflow build [--target web] écrit l'application dans build/web/
  ryflow ir [--rythme]        montre l'UI IR, en JSON ou en code RYTHME
  ryflow doctor               dit quels outils sont là

  --help, --version

RYFLOW est en conception : iOS, Android, le Studio et les actions des boutons viendront avec les phases suivantes.
";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match command(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erreur : {e}");
            ExitCode::FAILURE
        }
    }
}

fn command(words: &[&str]) -> Result<()> {
    match words {
        [] | ["help" | "--help" | "-h"] => print!("{HELP}"),
        ["--version" | "-V" | "version"] => println!("ryflow {VERSION}"),
        ["new", name] => return new(name),
        ["check"] => {
            let project = open()?;
            let document = ryflow_rythme::interface(&project)?;
            println!("✓ {} : {} composants, aucun problème", project.manifest.app.name, document.len());
        }
        ["test"] => return test(),
        ["build"] | ["build", "--target", "web"] => {
            let page = web::build(&open()?)?;
            println!("✓ {}", page.display());
        }
        ["build", "--target", target @ ("ios" | "android")] => {
            return Err(Error::Invalid(format!("la cible {target} est prévue en phase 5 ; aujourd'hui, seule web existe")));
        }
        ["ir"] => println!("{}", ryflow_rythme::interface(&open()?)?.to_json()),
        ["ir", "--rythme"] => println!("{}", ryflow_rythme::interface(&open()?)?.to_rythme("ui")),
        ["dev"] => return dev::serve(&open()?, 3000),
        ["dev", "--port", port] => {
            let port = port.parse().ok().filter(|p| *p > 0);
            return dev::serve(&open()?, port.ok_or_else(|| Error::Invalid("--port attend un nombre de 1 à 65535".to_string()))?);
        }
        ["doctor"] => return doctor(),
        _ => {
            return Err(Error::Invalid(format!(
                "« ryflow {} » : je ne connais pas cette commande ; `ryflow --help` les montre toutes",
                words.join(" ")
            )));
        }
    }
    Ok(())
}

fn open() -> Result<Project> {
    Project::open(Path::new("."))
}

fn new(name: &str) -> Result<()> {
    let files = [
        (ryflow_rythme::APP_PATH, include_str!("../modele/src/app.ry")),
        (ryflow_rythme::UI_LIBRARY_PATH, ryflow_rythme::UI_LIBRARY),
        ("tests/app_test.ry", include_str!("../modele/tests/app_test.ry")),
        (".gitignore", "/build/\n"),
    ];
    Project::create(Path::new("."), name, &files)?;
    println!("✓ {name} est créé\n\n  cd {name}\n  ryflow dev");
    Ok(())
}

fn test() -> Result<()> {
    let project = open()?;
    ryflow_rythme::interface(&project)?;
    let output = RYTHME.run(project.root(), &["test", "--lang", "fr", "tests"], Duration::from_secs(600))?;
    print!("{}{}", output.stdout, output.stderr);
    if output.ok { Ok(()) } else { Err(Error::Program("des tests échouent".to_string())) }
}

fn doctor() -> Result<()> {
    println!("ryflow {VERSION}");
    let mut missing = Vec::new();
    for tool in [RYTHME, FACILE] {
        match tool.version() {
            Ok(version) => println!("✓ {version}"),
            Err(e) => {
                println!("✗ {e}");
                missing.push(tool.name);
            }
        }
    }
    if missing.is_empty() { Ok(()) } else { Err(Error::Invalid(format!("il manque {}", missing.join(" et ")))) }
}

/// Dit d'attendre un outil : gardé ici pour que `dev` n'ait que son travail.
pub(crate) fn needs(tool: Tool) -> Result<()> {
    tool.version().map(|_| ())
}
