//! Le contrat entre RYTHME et RYFLOW.
//!
//! RYFLOW n'analyse pas RYTHME lui-même : le code du projet est exécuté par
//! `rythme`, sans accès aux fichiers, au réseau ni aux autres programmes
//! (`--sandbox`). `view()`, dans `src/app.ry`, donne l'interface ; elle
//! revient en JSON et devient un [`Document`] vérifié.

use ryflow_core::{Error, Project, RYTHME, Result};
use ryflow_ui_ir::Document;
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
const READER: &str = "# Écrit par RYFLOW : donne l'interface de src/app.ry en JSON.
use ../../src/app

print(\"@ryflow-ui-ir \" + to_json(app.view()))
";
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

/// Exécute le code du projet et donne son interface, vérifiée.
pub fn interface(project: &Project) -> Result<Document> {
    if !project.root().join(APP_PATH).is_file() {
        return Err(Error::Program(format!("{APP_PATH} manque : c'est lui qui définit l'interface, avec `fn view() = ...`")));
    }
    project.write(READER_PATH, READER)?;
    let json = evaluate(project.root(), READER_PATH)?;
    Document::from_json(&json).map_err(|problems| {
        let lines: Vec<String> = problems.iter().map(|p| format!("{APP_PATH} {p}")).collect();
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

/// Exécute un programme qui écrit une interface, et rend son JSON.
fn evaluate(folder: &Path, program: &str) -> Result<String> {
    let report = report(folder, &["run", "--sandbox", "--format", "json", "--lang", "fr", program])?;
    if !report.ok {
        let errors = report.shown("error");
        return Err(Error::Program(if errors.is_empty() {
            "le programme s'est arrêté sans dire pourquoi".to_string()
        } else {
            errors.join("\n")
        }));
    }
    // Le code du projet peut écrire lui aussi : seule la dernière ligne marquée compte.
    let line = report.stdout.lines().rev().find_map(|l| l.strip_prefix(MARK));
    line.map(str::to_string).ok_or_else(|| Error::tool(RYTHME.name, "aucune interface reçue"))
}
