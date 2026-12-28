//! Le contrat entre RYTHME et RYFLOW.
//!
//! RYFLOW n'analyse pas RYTHME lui-même : le code du projet est exécuté par
//! `rythme`, sans accès aux fichiers, au réseau ni aux autres programmes
//! (`--sandbox`). `view`, dans `src/app.ry`, donne l'interface ; elle
//! revient en JSON et devient un [`Document`] vérifié.
//!
//! Une application qui réagit définit aussi `init()`, son premier état, et
//! `act(etat action valeur)`, l'état qui suit une action ; `view` reçoit
//! alors l'état. `keep(etat)`, au choix, donne les champs de l'état à garder
//! sur l'appareil. Rien ne change sur place : on peut tout tester sans écran.

mod bundle;

use ryflow_core::{Error, Project, RYTHME, Result};
use ryflow_ui_ir::{Document, Value};
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

/// La bibliothèque de composants, telle que RYFLOW l'écrit dans un projet.
pub const UI_LIBRARY: &str = include_str!("../ryflow/ui.ry");
/// Sa place dans un projet.
pub const UI_LIBRARY_PATH: &str = "src/ryflow/ui.ry";
/// Le fichier qui définit l'interface.
pub const APP_PATH: &str = "src/app.ry";

const READER_PATH: &str = "build/ir/lecture.ry";
const MARK: &str = "@ryflow-ui-ir ";
const LIMIT: Duration = Duration::from_secs(30);

/// Le rapport de `rythme run --format json`, ce que RYFLOW en lit.
#[derive(Deserialize)]
struct Report {
    ok: bool,
    #[serde(default)]
    stdout: String,
    #[serde(default)]
    diagnostics: Vec<Diagnostic>,
}

#[derive(Deserialize)]
struct Diagnostic {
    #[serde(default)]
    code: Option<String>,
    severity: String,
    message: String,
    #[serde(default)]
    file: Option<String>,
    #[serde(default)]
    range: Option<Range>,
    #[serde(default)]
    help: Vec<String>,
}

#[derive(Deserialize)]
struct Range {
    start: Position,
}

#[derive(Deserialize)]
struct Position {
    line: u32,
    column: u32,
}

impl Report {
    fn shown(&self, severity: &str) -> Vec<String> {
        self.diagnostics.iter().filter(|d| d.severity == severity).map(Diagnostic::show).collect()
    }
}

impl Diagnostic {
    fn show(&self) -> String {
        let place = match (&self.file, &self.range) {
            (Some(file), Some(range)) => format!("{file}:{}:{} : ", range.start.line, range.start.column),
            (Some(file), None) => format!("{file} : "),
            _ => String::new(),
        };
        let code = self.code.as_ref().map(|c| format!("[{c}] ")).unwrap_or_default();
        let help: String = self.help.iter().map(|h| format!("\n  aide : {h}")).collect();
        format!("{code}{place}{}{help}", self.message)
    }
}

/// L'application réagit-elle ? Oui si elle définit `init` et `act`.
pub fn is_live(project: &Project) -> Result<bool> {
    let path = project.root().join(APP_PATH);
    if !path.is_file() {
        return Err(Error::Program(format!("{APP_PATH} manque : c'est lui qui définit l'interface, avec `fn view() = ...`")));
    }
    let source = std::fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
    match (bundle::defines(&source, "init"), bundle::defines(&source, "act")) {
        (true, false) => Err(Error::Program(format!("{APP_PATH} définit `init` sans `act` : ajoutez `fn act(etat action valeur) = ...`"))),
        (false, true) => Err(Error::Program(format!("{APP_PATH} définit `act` sans `init` : ajoutez `fn init() = ...`, le premier état"))),
        (live, _) => Ok(live),
    }
}

/// L'application garde-t-elle une part de son état ? Oui si elle définit `keep`.
pub fn keeps(project: &Project) -> Result<bool> {
    let live = is_live(project)?;
    let path = project.root().join(APP_PATH);
    let source = std::fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
    let keeps = bundle::defines(&source, "keep");
    if keeps && !live {
        return Err(Error::Program(format!("{APP_PATH} définit `keep` sans état à garder : ajoutez `init` et `act`")));
    }
    Ok(keeps)
}

/// Vérifie que ce qui est gardé pourra revenir : des champs de l'état, et des
/// valeurs que le JSON rend telles quelles.
fn check_kept(project: &Project) -> Result<()> {
    let expressions = ["app.keep(app.init())", "app.init()", "parse_json(to_json(app.keep(app.init()))) == Ok(app.keep(app.init()))"];
    let answers = evaluate(project, &expressions.map(str::to_string))?;
    let value = |i: usize| answers.get(i).and_then(|json| serde_json::from_str::<serde_json::Value>(json).ok());
    let wrong = |what: String| Err(Error::Program(format!("{APP_PATH} `keep` {what}")));
    let (Some(serde_json::Value::Object(kept)), Some(serde_json::Value::Object(state))) = (value(0), value(1)) else {
        return wrong(
            "attend un état en enregistrement, et rend les champs à garder : `fn keep(etat) = {taches: etat.taches}`".to_string(),
        );
    };
    if let Some(field) = kept.keys().find(|k| !state.contains_key(*k)) {
        return wrong(format!("rend le champ `{field}`, que l'état de `init` n'a pas : il ne reviendrait pas"));
    }
    if value(2) != Some(serde_json::Value::Bool(true)) {
        return wrong("rend une valeur qui ne revient pas telle quelle : gardez des textes, des nombres, true ou false, des listes et des enregistrements".to_string());
    }
    Ok(())
}

/// Exécute le code du projet et donne son premier écran, vérifié.
pub fn interface(project: &Project) -> Result<Document> {
    let view = if is_live(project)? { "app.view(app.init())" } else { "app.view()" };
    let json = evaluate(project, &[view.to_string()])?.pop().unwrap_or_default();
    read(&json, "")
}

/// Lance chaque action du premier écran, une fois, et vérifie l'écran qui
/// suit : une action oubliée dans `act` se voit ici, pas chez l'utilisateur.
/// Rend le nombre d'actions essayées.
pub fn try_actions(project: &Project, first: &Document) -> Result<usize> {
    let keeps = keeps(project)?;
    if !is_live(project)? {
        return Ok(0);
    }
    if keeps {
        check_kept(project)?;
    }
    let events = first.events();
    let screens: Vec<String> = events
        .iter()
        .map(|(node, event, action)| {
            let bound = action.value.as_ref().map(Value::to_rythme);
            // Ce que donnerait le navigateur : un interrupteur change de côté, un champ garde son texte.
            let content = match node.props.get("on") {
                Some(Value::Bool(on)) => Value::Bool(!on),
                _ => Value::from(node.text("value")),
            };
            let value = match (*event == "change", bound) {
                (true, Some(bound)) => format!("[{bound} {}]", content.to_rythme()),
                (true, None) => content.to_rythme(),
                (false, bound) => bound.unwrap_or_else(|| "()".to_string()),
            };
            format!("app.view(app.act(app.init() {} {value}))", Value::from(action.name.as_str()).to_rythme())
        })
        .collect();
    if screens.is_empty() {
        return Ok(0);
    }
    for (json, (_, _, action)) in evaluate(project, &screens)?.iter().zip(&events) {
        read(json, &format!("après l'action `{}` : ", action.name))?;
    }
    Ok(events.len())
}

/// Le projet en un seul fichier RYTHME, où `_app` porte `init`, `act` et `view`.
pub fn bundle(project: &Project) -> Result<String> {
    bundle::write(project.root())
}

fn read(json: &str, when: &str) -> Result<Document> {
    Document::from_json(json).map_err(|problems| {
        let lines: Vec<String> = problems.iter().map(|p| format!("{APP_PATH} {when}{p}")).collect();
        Error::Program(lines.join("\n"))
    })
}

/// Vérifie tout le code du projet sans l'exécuter. Rend les avertissements ;
/// des erreurs arrêtent tout.
pub fn check(project: &Project) -> Result<Vec<String>> {
    let folders: Vec<&str> = ["src", "tests"].into_iter().filter(|f| project.root().join(f).is_dir()).collect();
    let mut words = vec!["check", "--format", "json", "--lang", "fr"];
    words.extend(folders);
    let report = report(project.root(), &words)?;
    if report.ok { Ok(report.shown("warning")) } else { Err(Error::Program(report.shown("error").join("\n"))) }
}

/// Lance `rythme` et lit son rapport.
fn report(folder: &Path, words: &[&str]) -> Result<Report> {
    let output = RYTHME.run(folder, words, LIMIT)?;
    serde_json::from_str(&output.stdout).map_err(|e| {
        let said = output.stderr.trim();
        Error::tool(RYTHME.name, if said.is_empty() { format!("réponse illisible ({e}) ; mettez RYTHME à jour") } else { said.to_string() })
    })
}

/// Calcule des expressions qui se servent de `app`, et rend leur JSON.
fn evaluate(project: &Project, expressions: &[String]) -> Result<Vec<String>> {
    let mut program = "# Écrit par RYFLOW : donne des écrans de src/app.ry en JSON.\nuse ../../src/app\n\n".to_string();
    for (i, expression) in expressions.iter().enumerate() {
        program.push_str(&format!("print(\"{MARK}{i} \" + to_json({expression}))\n"));
    }
    project.write(READER_PATH, &program)?;
    let report = report(project.root(), &["run", "--sandbox", "--format", "json", "--lang", "fr", READER_PATH])?;
    if !report.ok {
        let errors = report.shown("error");
        return Err(Error::Program(if errors.is_empty() {
            "le programme s'est arrêté sans dire pourquoi".to_string()
        } else {
            errors.join("\n")
        }));
    }
    // Le code du projet peut écrire lui aussi : seules les lignes marquées comptent.
    (0..expressions.len())
        .map(|i| {
            let mark = format!("{MARK}{i} ");
            let line = report.stdout.lines().rev().find_map(|l| l.strip_prefix(&mark));
            line.map(str::to_string).ok_or_else(|| Error::tool(RYTHME.name, "aucune interface reçue"))
        })
        .collect()
}
