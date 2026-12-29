//! La commande `ryflow`.

mod dev;
mod extensions;
mod journal;
mod live;
mod native;
mod offline;
mod package;
mod preview;
mod receive;
mod server;
mod studio;
mod templates;
mod update;
mod visual;
mod web;

use ryflow_core::{Error, FACILE, MANIFEST_FILE, Permissions, Profile, Project, RYTHME, Result, Tool, VERSION};
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "RYFLOW — Build Beyond Limits.

  ryflow new NOM              crée un projet ; --template MODÈLE part d'un modèle
  ryflow receive LIEN         fait un projet d'une application dessinée dans le Studio ou l'atelier
  ryflow templates            montre les modèles
  ryflow init                 complète le dossier où vous êtes, sans rien écraser
  ryflow dev [--port N]       ouvre l'application en local, et la refait à chaque changement
  ryflow studio [--port N]    ouvre l'éditeur visuel : l'écran, ses réglages, son code, le thème et la construction
  ryflow check                vérifie le projet et son interface
  ryflow lint                 vérifie, et donne des conseils
  ryflow test                 lance les tests du projet
  ryflow test --ecrans        compare chaque écran à son image gardée ; `--garder` prend les nouvelles
  ryflow build                écrit l'application dans build/web/, prête à publier ;
                              --target web, ios ou android ;
                              --profile development, debug, release, release-small, release-performance
  ryflow search [MOT]         cherche une extension au catalogue
  ryflow add NOM              ajoute une extension, et dit ce qu'elle demande ; `remove NOM` la retire
  ryflow extensions           montre celles du projet
  ryflow run EXTENSION/OUTIL  lance l'outil d'une extension, à part du reste
  ryflow import FICHIER       fait d'un fichier une ressource du projet, avec une extension
  ryflow new NOM --extension  crée une extension ; `ryflow catalogue DE VERS` en fait un catalogue
  ryflow preview [--port N]   construit comme pour publier, et sert le résultat ici et sur le réseau local
  ryflow package              met dans build/livrables/ tout ce qui se livre, avec sa nomenclature et ses empreintes
  ryflow update               écrit dans build/miseajour/ une version que les applications installées prendront seules
  ryflow key FICHIER          crée une clé de signature, hors du projet
  ryflow verify DOSSIER       vérifie des livrables ; --key CLÉ_PUBLIQUE vérifie aussi leur signature
  ryflow ir [--rythme]        montre l'UI IR, en JSON ou en code RYTHME
  ryflow install              télécharge les paquets de [dependencies], et met src/ryflow/ à jour
  ryflow clean                efface build/
  ryflow doctor               dit quels outils sont là

  --help, --version

Pour votre éditeur de texte : `rythme lsp`.
";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    let outcome = command(&words);
    journal::note(&words, &outcome);
    match outcome {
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
        ["new", name] => return new(name, templates::FIRST),
        ["new", name, "--template", template] | ["new", "--template", template, name] => return new(name, template),
        ["new", name, "--extension"] => return extensions::create(name),
        ["receive", link, options @ ..] => {
            let (mut id, mut version) = (None, None);
            for pair in options.chunks(2) {
                match pair {
                    ["--id", value] => id = Some(*value),
                    ["--version", value] => version = Some(*value),
                    _ => return Err(Error::Invalid("ryflow receive LIEN [--id fr.exemple.notes] [--version 1.0.0]".to_string())),
                }
            }
            return receive::receive(link, id, version);
        }
        ["search"] => return extensions::search(""),
        ["search", word] => return extensions::search(word),
        ["add", name] => return extensions::add(&Project::open(Path::new("."))?, name),
        ["remove", name] => return extensions::remove(&Project::open(Path::new("."))?, name),
        ["extensions"] => return extensions::list(&open()?),
        ["run", name] => return extensions::run(&open()?, name),
        ["import", path] => return extensions::import(&open()?, Path::new(path)),
        ["catalogue", from, to] => return extensions::index(Path::new(from), Path::new(to)),
        ["templates"] => print!("{}", templates::list()),
        ["update"] => return update::update(&open()?),
        ["package"] => return package::package(&open()?),
        ["verify", folder] => return package::verify(Path::new(folder), None),
        ["verify", folder, "--key", key] | ["verify", "--key", key, folder] => return package::verify(Path::new(folder), Some(key)),
        ["key", path] => return package::key(Path::new(path)),
        ["studio"] => return studio::serve(4200),
        ["studio", "--port", number] => return studio::serve(port(number)?),
        ["preview"] => return preview::serve(&open()?, 4000),
        ["preview", "--port", number] => return preview::serve(&open()?, port(number)?),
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
            for extension in ryflow_extensions::installed(&project)? {
                if extension.folder.starts_with(project.root().join(ryflow_extensions::FOLDER)) {
                    ryflow_extensions::libraries(&extension.folder)?;
                }
            }
        }
        ["clean"] => println!("{}", if Project::open(Path::new("."))?.clean()? { "✓ build/ est effacé" } else { "✓ rien à effacer" }),
        ["test"] => return test(),
        ["test", "--ecrans"] => return visual::test(&open()?, false),
        ["test", "--ecrans", "--garder"] => return visual::test(&open()?, true),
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
                server::build(&project, web::Purpose::Publish)?;
                println!("✓ {0} : l'application et son serveur ; `facile serve {0}` les lance", server::FOLDER);
            }
        }
        ["ir"] => println!("{}", ryflow_rythme::interface(&open()?)?.to_json()),
        ["ir", "--rythme"] => println!("{}", ryflow_rythme::interface(&open()?)?.to_rythme("ui")),
        ["dev"] => return dev::serve(&open()?, 3000),
        ["dev", "--port", number] => return dev::serve(&open()?, port(number)?),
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

fn port(number: &str) -> Result<u16> {
    number.parse().ok().filter(|p| *p > 0).ok_or_else(|| Error::Invalid("--port attend un nombre de 1 à 65535".to_string()))
}

fn open() -> Result<Project> {
    let project = Project::open(Path::new("."))?;
    ryflow_rythme::sync(&project)?;
    ryflow_extensions::check(&project)?;
    Ok(project)
}

fn new(name: &str, template: &str) -> Result<()> {
    let mut project = match templates::files(template) {
        Ok(files) => Project::create(Path::new("."), name, &files)?,
        // Un modèle du catalogue apporte ses fichiers ; les bibliothèques restent celles d'ici.
        Err(unknown) => {
            let own = extensions::template(template).map_err(|_| unknown)?;
            let files: Vec<(&str, &str)> = templates::base().into_iter().chain(own.iter().map(|(p, t)| (p.as_str(), t.as_str()))).collect();
            Project::create(Path::new("."), name, &files)?
        }
    };
    if template == "appareil" {
        // Il demande tout ce que l'appareil sait faire : chaque permission se déclare.
        project.manifest.permissions =
            Permissions { camera: true, microphone: true, location: true, notifications: true, photos: true, biometrics: true };
        project.write(MANIFEST_FILE, &project.manifest.to_toml()?)?;
    }
    println!("✓ {name} est créé\n\n  cd {name}\n  ryflow dev");
    Ok(())
}

fn init() -> Result<()> {
    let (project, written) = Project::init(Path::new("."), &templates::files(templates::FIRST)?)?;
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
        server::build(project, web::Purpose::Publish)?;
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
