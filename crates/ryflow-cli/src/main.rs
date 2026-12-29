//! La commande `ryflow`.

mod dev;
mod live;
mod native;
mod offline;
mod server;
mod web;

use ryflow_core::{Error, FACILE, Profile, Project, RYTHME, Result, Tool, VERSION};
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "RYFLOW — Build Beyond Limits.

  ryflow new NOM              crée un projet
  ryflow init                 complète le dossier où vous êtes, sans rien écraser
  ryflow dev [--port N]       ouvre l'application en local, et la refait à chaque changement
  ryflow check                vérifie le projet et son interface
  ryflow lint                 vérifie, et donne des conseils
  ryflow test                 lance les tests du projet
  ryflow build                écrit l'application dans build/web/, prête à publier ;
                              --target web, ios ou android ;
                              --profile development, debug, release, release-small, release-performance
  ryflow ir [--rythme]        montre l'UI IR, en JSON ou en code RYTHME
  ryflow install              télécharge les paquets de [dependencies], et met src/ryflow/ à jour
  ryflow clean                efface build/
  ryflow doctor               dit quels outils sont là

  --help, --version

RYFLOW est en conception : le Studio viendra avec les phases suivantes.
";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match command(&words) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("erreur : {e}");
            // Une fonction toute neuve manque à une bibliothèque d'avant.
            if let (true, Ok(project)) = (matches!(e, Error::Program(_)), Project::open(Path::new("."))) {
                outdated(&project).iter().for_each(|line| eprintln!("conseil : {line}"));
            }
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
            check_server(&project)?;
            let tour = ryflow_rythme::tour(&project, &document)?;
            println!(
                "✓ {} : {} écran(s), {} composants, {} action(s) essayée(s), aucun problème",
                project.manifest.app.name, tour.screens, tour.nodes, tour.actions
            );
        }
        ["init"] => return init(),
        ["lint"] => return lint(),
        ["install"] => {
            let project = Project::open(Path::new("."))?;
            for (path, library) in ryflow_rythme::LIBRARIES {
                if std::fs::read_to_string(project.root().join(path)).ok().as_deref() != Some(library) {
                    project.write(path, library)?;
                    println!("+ {path}, de RYFLOW {VERSION}");
                }
            }
            println!("{}", ryflow_rythme::install(&project)?);
        }
        ["clean"] => println!("{}", if Project::open(Path::new("."))?.clean()? { "✓ build/ est effacé" } else { "✓ rien à effacer" }),
        ["test"] => return test(),
        ["build", options @ ..] if options.len() % 2 == 0 && options.chunks(2).all(|o| ["--target", "--profile"].contains(&o[0])) => {
            let last = |name: &str| options.chunks(2).rev().find(|o| o[0] == name).map(|o| o[1]);
            let project = open()?;
            let profile = last("--profile").map(Profile::named).transpose()?.unwrap_or(project.manifest.build.profile);
            let platform = match last("--target") {
                None | Some("web") => None,
                Some("android") => Some(native::Platform::Android),
                Some("ios") => Some(native::Platform::Ios),
                Some(other) => return Err(Error::Invalid(format!("« {other} » n'est pas une cible : web, ios ou android"))),
            };
            if let Some(platform) = platform {
                return native::build(&project, platform, profile);
            }
            println!("✓ {}", web::build(&project, profile, web::Purpose::Publish)?.display());
            if server::exists(&project) {
                server::build(&project, false)?;
                println!("✓ {0} : l'application et son serveur ; `facile serve {0}` les lance", server::FOLDER);
            }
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
    let project = Project::open(Path::new("."))?;
    ryflow_rythme::sync(&project)?;
    Ok(project)
}

/// Les fichiers de départ d'un projet.
const FILES: [(&str, &str); 8] = [
    (ryflow_rythme::APP_PATH, include_str!("../modele/src/app.ry")),
    ryflow_rythme::LIBRARIES[0],
    ryflow_rythme::LIBRARIES[1],
    ryflow_rythme::LIBRARIES[2],
    ryflow_rythme::LIBRARIES[3],
    ryflow_rythme::LIBRARIES[4],
    ("tests/app_test.ry", include_str!("../modele/tests/app_test.ry")),
    (".gitignore", "/build/\n"),
];

fn new(name: &str) -> Result<()> {
    Project::create(Path::new("."), name, &FILES)?;
    println!("✓ {name} est créé\n\n  cd {name}\n  ryflow dev");
    Ok(())
}

fn init() -> Result<()> {
    let (project, written) = Project::init(Path::new("."), &FILES)?;
    for path in &written {
        println!("+ {path}");
    }
    println!("✓ {} est complet", project.manifest.app.name);
    Ok(())
}

/// Les bibliothèques de RYFLOW qui ne sont pas celles de cette version.
fn outdated(project: &Project) -> Vec<String> {
    let old = |(path, library): &(&str, &str)| std::fs::read_to_string(project.root().join(path)).is_ok_and(|here| here != *library);
    let advice = |(path, _)| format!("{path} n'est pas celui de RYFLOW {VERSION} : `ryflow install` le remplace");
    ryflow_rythme::LIBRARIES.into_iter().filter(old).map(advice).collect()
}

fn lint() -> Result<()> {
    let project = open()?;
    let mut advice = ryflow_rythme::check(&project)?;
    advice.extend(project.manifest.theme.advice());
    advice.extend(outdated(&project));
    check_server(&project)?;
    let document = ryflow_rythme::interface(&project)?;
    ryflow_rythme::tour(&project, &document)?;
    advice.extend(document.advice().iter().map(|a| format!("{} {a}", ryflow_rythme::APP_PATH)));
    if !document.events().is_empty() && !ryflow_rythme::is_live(&project)? {
        advice.push(format!("{} : l'écran lance des actions, mais rien ne les reçoit : ajoutez `init` et `act`", ryflow_rythme::APP_PATH));
    }
    for line in &advice {
        println!("conseil : {line}");
    }
    println!("✓ aucune erreur, {} conseil(s)", advice.len());
    Ok(())
}

fn test() -> Result<()> {
    let project = open()?;
    ryflow_rythme::interface(&project)?;
    let output = ryflow_rythme::test(&project)?;
    print!("{}{}", output.stdout, output.stderr);
    check_server(&project)?;
    if output.ok & server::test(&project)? { Ok(()) } else { Err(Error::Program("des tests échouent".to_string())) }
}

/// Construit et vérifie le serveur du projet, s'il en a un.
fn check_server(project: &Project) -> Result<()> {
    if server::exists(project) {
        web::build(project, project.manifest.build.profile, web::Purpose::Publish)?;
        server::build(project, false)?;
    }
    Ok(())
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
    native::doctor();
    if missing.is_empty() { Ok(()) } else { Err(Error::Invalid(format!("il manque {}", missing.join(" et ")))) }
}

/// Dit d'attendre un outil : gardé ici pour que `dev` n'ait que son travail.
pub(crate) fn needs(tool: Tool) -> Result<()> {
    tool.version().map(|_| ())
}
