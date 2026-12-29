//! Les extensions, dans la commande : les chercher, les ajouter, et lancer leurs outils.

use crate::web;
use ryflow_core::{Error, Project, Result, VERSION};
use ryflow_extensions::{Bundle, CATALOG, EXTENSION_FILE, Entry, Installed, Kind};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Un autre catalogue que celui de RYFLOW : une adresse https, ou un dossier.
fn catalog() -> String {
    std::env::var("RYFLOW_CATALOGUE").unwrap_or_else(|_| CATALOG.to_string())
}

fn labels(kinds: &[Kind]) -> String {
    kinds.iter().map(|k| k.label()).collect::<Vec<_>>().join(", ")
}

/// Ce qu'une extension demande, à lire avant de l'ajouter.
fn asks(permissions: &[String], servers: &[String]) -> String {
    let all: Vec<&str> = permissions.iter().chain(servers).map(String::as_str).collect();
    if all.is_empty() { "ne demande rien".to_string() } else { format!("demande : {}", all.join(", ")) }
}

/// `ryflow search MOT`.
pub fn search(word: &str) -> Result<()> {
    let found = ryflow_extensions::find(&catalog(), word)?;
    for e in &found {
        println!("  {:<14} {} {} ({}) — {}", e.id, e.name, e.version, labels(&e.kinds), e.description);
    }
    println!("{} extension(s) ; `ryflow add NOM` en ajoute une", found.len());
    Ok(())
}

fn named(catalog: &str, name: &str) -> Result<Entry> {
    ryflow_extensions::find(catalog, name)?
        .into_iter()
        .find(|e| e.id == name)
        .ok_or_else(|| Error::Invalid(format!("« {name} » n'est pas au catalogue ; `ryflow search` montre ce qui y est")))
}

/// `ryflow add NOM`, ou `ryflow add ./dossier` pour une extension de cette machine.
pub fn add(project: &Project, name: &str) -> Result<()> {
    let (id, bundle) = if name.contains('/') {
        let (about, text) = ryflow_extensions::pack(Path::new(name))?;
        (about.id, serde_json::from_str(&text).map_err(|e| Error::Invalid(e.to_string()))?)
    } else {
        let catalog = catalog();
        let entry = named(&catalog, name)?;
        (entry.id.clone(), entry.fetch(&catalog)?)
    };
    ryflow_extensions::add(project, &id, &bundle)?;
    let project = Project::open(project.root())?;
    let all = ryflow_extensions::installed(&project)?;
    let Some(Installed { about, .. }) = all.iter().find(|e| e.name == id) else {
        return Err(Error::Invalid(format!("« {id} » n'a pas pu être ajoutée")));
    };
    println!("+ {} {} ({}) : {}", about.name, about.version, labels(&about.kinds), asks(&about.permissions, &about.servers));
    if about.points.theme.is_some() {
        println!("  son thème : `from = \"{id}\"` sous [theme], dans project.ryflow");
    }
    for tool in about.points.tools.keys() {
        println!("  son outil : `ryflow run {id}/{tool}`");
    }
    for kind in about.points.imports.keys() {
        println!("  elle lit les fichiers .{kind} : `ryflow import FICHIER.{kind}`");
    }
    // Ce qu'elle demande n'est pas accordé d'office : le projet doit le dire lui aussi.
    ryflow_extensions::check(&project).map(|_| ())
}

/// `ryflow remove NOM`.
pub fn remove(project: &Project, name: &str) -> Result<()> {
    ryflow_extensions::remove(project, name)?;
    println!("- {name}");
    Ok(())
}

/// `ryflow extensions`.
pub fn list(project: &Project) -> Result<()> {
    let all = ryflow_extensions::installed(project)?;
    for Installed { name, about, .. } in &all {
        println!("  {name:<14} {} {} ({}) — {}", about.name, about.version, labels(&about.kinds), asks(&about.permissions, &about.servers));
    }
    println!("{} extension(s)", all.len());
    Ok(())
}

/// Ce qu'un outil sait du projet : jamais ses fichiers.
fn known(project: &Project) -> Value {
    let app = &project.manifest.app;
    json!({ "name": app.name, "version": app.version.to_string(), "language": app.language, "description": app.description, "site": app.site })
}

/// `ryflow run EXTENSION/OUTIL`.
pub fn run(project: &Project, name: &str) -> Result<()> {
    let unknown = || Error::Invalid(format!("« {name} » n'est pas un outil : `ryflow extensions` montre celles du projet"));
    let (extension, tool) = name.split_once('/').ok_or_else(unknown)?;
    let all = ryflow_extensions::check(project)?;
    let extension = all.iter().find(|e| e.name == extension).ok_or_else(unknown)?;
    let file = extension.about.points.tools.get(tool).ok_or_else(unknown)?;
    let document = ryflow_rythme::interface(project)?;
    let screen: Value = serde_json::from_str(&document.to_json()).map_err(|e| Error::Invalid(e.to_string()))?;
    let mut input = json!({ "application": known(project), "ecran": screen });
    if extension.about.kinds.contains(&Kind::Debug) {
        let path = project.root().join(crate::server::JOURNAL);
        let journal = fs::read_to_string(path).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok());
        input["journal"] = journal.unwrap_or(json!([]));
    }
    match ryflow_extensions::call(project, extension, file, "outil", &[input])? {
        Value::String(text) => println!("{}", text.trim_end()),
        other => println!("{other}"),
    }
    Ok(())
}

/// `ryflow import FICHIER` : une extension lit le fichier, et rend ceux à mettre dans `assets/`.
pub fn import(project: &Project, path: &Path) -> Result<()> {
    let end = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    let all = ryflow_extensions::check(project)?;
    let Some((extension, file)) = all.iter().find_map(|e| e.about.points.imports.get(&end).map(|f| (e, f))) else {
        return Err(Error::Invalid(format!(
            "aucune extension du projet ne lit les fichiers .{end} ; `ryflow search import` en cherche une"
        )));
    };
    let text = fs::read_to_string(path).map_err(|e| Error::io(path, e))?;
    if text.len() > 2_000_000 {
        return Err(Error::Invalid(format!("{} est trop gros : 2 Mo au plus", path.display())));
    }
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("donnees");
    let made = ryflow_extensions::call(project, extension, file, "importer", &[json!(stem), json!(text)])?;
    for (name, text) in ryflow_extensions::added(&made).map_err(|e| Error::Program(format!("extension {} : {e}", extension.name)))? {
        let path = format!("assets/{name}");
        if project.root().join(&path).exists() {
            return Err(Error::Invalid(format!("{path} existe déjà : je n'y touche pas")));
        }
        project.write(&path, &text)?;
        println!("+ {path}");
    }
    Ok(())
}

/// Les fichiers que les extensions ajoutent à la version publiée.
pub fn publish(project: &Project, screens: &[&str]) -> Result<()> {
    for extension in ryflow_extensions::installed(project)? {
        let Some(file) = &extension.about.points.build else { continue };
        let input = json!({ "application": known(project), "ecrans": screens });
        let made = ryflow_extensions::call(project, &extension, file, "fichiers", &[input])?;
        for (name, text) in ryflow_extensions::added(&made).map_err(|e| Error::Program(format!("extension {} : {e}", extension.name)))? {
            let path = format!("{}/{name}", web::FOLDER);
            project.write(&path, &text)?;
        }
    }
    Ok(())
}

/// `ryflow catalogue DE VERS` : fait un catalogue d'un dossier d'extensions.
pub fn index(from: &Path, to: &Path) -> Result<()> {
    for e in ryflow_extensions::index(from, to)? {
        println!("+ {} {} ({})", e.id, e.version, labels(&e.kinds));
    }
    Ok(())
}

/// Les fichiers d'un projet neuf, d'après un modèle du catalogue.
pub fn template(name: &str) -> Result<Vec<(String, String)>> {
    let catalog = catalog();
    let entry = named(&catalog, name)?;
    let bundle: Bundle = entry.fetch(&catalog)?;
    let about = bundle.files.get(EXTENSION_FILE).map(|t| ryflow_extensions::Extension::parse(t)).transpose()?;
    let folder = about.and_then(|a| a.points.template).ok_or_else(|| Error::Invalid(format!("« {name} » n'est pas un modèle")))?;
    let start = format!("{folder}/");
    Ok(bundle.files.iter().filter_map(|(path, text)| path.strip_prefix(&start).map(|p| (p.to_string(), text.clone()))).collect())
}

/// `ryflow new NOM --extension` : une extension neuve, prête à changer.
pub fn create(name: &str) -> Result<()> {
    let id: String = ryflow_core::folder_name(name)?.to_ascii_lowercase().replace('-', "_");
    let files = BTreeMap::from([
        (
            EXTENSION_FILE.to_string(),
            format!(
                "format = 1\nid = \"{id}\"\nname = \"{name}\"\nversion = \"0.1.0\"\nryflow = \"{VERSION}\"\ndescription = \"Une carte avec un titre et un texte.\"\nkinds = [\"components\"]\n"
            ),
        ),
        ("rythme.toml".to_string(), format!("name = \"{id}\"\nversion = \"0.1.0\"\nentry = \"src/main.ry\"\n")),
        (
            "src/main.ry".to_string(),
            format!(
                "# {name} : une extension de RYFLOW. Dans un projet : `use {id}`, puis `{id}.carte(\"Titre\" \"Texte\")`.\n\nuse ryflow/ui\n\n## Une carte de verre avec un titre et un texte.\nfn carte(titre texte) = ui.glass_card({{material: \"liquid\" padding: 16}} [ui.heading(titre) ui.paragraph(texte)])\n"
            ),
        ),
    ]);
    let folder = Path::new(name);
    if folder.exists() {
        return Err(Error::Invalid(format!("{name} existe déjà : choisissez un autre nom")));
    }
    ryflow_extensions::unpack(&Bundle { format: 1, files }, folder)?;
    println!("✓ {name} est créée\n\n  dans un projet : ryflow add ../{name}/");
    Ok(())
}
