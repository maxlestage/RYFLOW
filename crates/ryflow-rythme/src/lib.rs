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
//! sur l'appareil. Un champ `screen` donne plusieurs écrans ([`Opening::screens`]),
//! un champ `theme` choisit les couleurs ([`Opening::theme`]),
//! un champ `accent` la couleur principale ([`Opening::accent`]),
//! et un champ `glass` le verre ([`Opening::glass`]).
//! `init` et `act` peuvent rendre, avec l'état, des demandes à un serveur. Rien ne change sur place : on peut tout tester sans écran.

mod bundle;
mod packages;

pub use bundle::{Bundled, reachable, without_comments};
pub use packages::{Package, install, packages, sync, test};

use ryflow_core::{Error, Project, RYTHME, Result};
use ryflow_ui_ir::{Action, Document, Kind, Node, Value};
use serde::Deserialize;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

/// Les bibliothèques, telles que RYFLOW les écrit dans un projet, et leur place.
pub const LIBRARIES: [(&str, &str); 6] = [
    ("src/ryflow/ui.ry", include_str!("../ryflow/ui.ry")),
    ("src/ryflow/net.ry", include_str!("../ryflow/net.ry")),
    ("src/ryflow/code.ry", include_str!("../ryflow/code.ry")),
    ("src/ryflow/time.ry", include_str!("../ryflow/time.ry")),
    ("src/ryflow/device.ry", include_str!("../ryflow/device.ry")),
    ("src/ryflow/base.ry", include_str!("../ryflow/base.ry")),
];
/// Le fichier qui définit l'interface.
pub const APP_PATH: &str = "src/app.ry";

/// Le programme que l'application exécute avec `code.execute`, pendant une visite.
const PROGRAM_PATH: &str = "build/ir/programme.ry";
const READER_PATH: &str = "build/ir/lecture.ry";
const MARK: &str = "@ryflow-ui-ir ";
/// L'état à une adresse, lue comme le fait le navigateur.
const HELPERS: &str = "fn _etat(rendu) = match rendu
  {ryflow_ask: _liste state} -> state
  _ -> rendu
end
fn _demandes(rendu) = match rendu
  {ryflow_ask state: _reste} -> ryflow_ask
  _ -> []
end
_init = _etat(app.init())
fn _net(etat) = {..etat screen: etat.screen |> map(fn(x) = \"{x}\")}
fn _suivi(avant rendu) = do
  etat = _net(_etat(rendu))
  if etat.screen == avant.screen then etat else _net(_etat(_entrer(etat)))
end
fn _a(lien) = {.._init screen: split(lien \"/\") |> filter(fn(x) = x != \"\") |> map(fn(x) = unwrap_or(url_decode(x) x))}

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
    #[serde(default)]
    notes: Vec<String>,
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

/// L'application fait-elle quelque chose en arrivant sur un écran ? Oui si
/// elle définit `enter`.
pub fn enters(project: &Project) -> Result<bool> {
    let live = is_live(project)?;
    let path = project.root().join(APP_PATH);
    let source = std::fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
    if !bundle::defines(&source, "enter") {
        return Ok(false);
    }
    if !live || !has_screens(project)? {
        let message = "définit `enter` sans écran où arriver : ajoutez `screen: []` à l'état de `init`";
        return Err(Error::Program(format!("{APP_PATH} {message}")));
    }
    Ok(true)
}

/// Vérifie que ce qui est gardé pourra revenir : des champs de l'état, et des
/// valeurs que le JSON rend telles quelles.
fn check_kept(project: &Project) -> Result<()> {
    let expressions = ["app.keep(_init)", "_init", "parse_json(to_json(app.keep(_init))) == Ok(app.keep(_init))"];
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
    if kept.contains_key("screen") {
        return wrong("rend `screen` : l'écran suit l'adresse, il ne se garde pas".to_string());
    }
    if value(2) != Some(serde_json::Value::Bool(true)) {
        return wrong("rend une valeur qui ne revient pas telle quelle : gardez des textes, des nombres, true ou false, des listes et des enregistrements".to_string());
    }
    Ok(())
}

/// Exécute le code du projet et donne son premier écran, vérifié.
pub fn interface(project: &Project) -> Result<Document> {
    let view = if is_live(project)? { "app.view(_init)" } else { "app.view()" };
    let json = evaluate(project, &[view.to_string()])?.pop().unwrap_or_default();
    read(&json, "")
}

/// Ce que la page doit savoir de l'application avant qu'elle démarre.
#[derive(Debug)]
pub struct Opening {
    /// Son premier écran.
    pub document: Document,
    /// A-t-elle plusieurs écrans ? Oui si son état a un champ `screen` : l'adresse
    /// de l'écran, comme `["tache" "3"]`, et `[]` au départ. Changer ce champ change
    /// d'écran, et l'adresse de la page le suit.
    pub screens: bool,
    /// Le thème de départ qu'elle choisit elle-même : le champ `theme` de son état,
    /// qui vaut "system", "light", "dark" ou "contrast".
    pub theme: Option<String>,
    /// La couleur de départ qu'elle choisit elle-même, si le projet en propose dans
    /// `[theme.accents]` : le champ `accent` de son état, un de leurs noms, ou "".
    pub accent: Option<String>,
    /// Le verre, si elle en décide elle-même : le champ `glass` de son état.
    pub glass: Option<bool>,
}

/// Exécute le code du projet, une seule fois, et lit son premier écran et son état de départ.
pub fn opening(project: &Project) -> Result<Opening> {
    if !is_live(project)? {
        return Ok(Opening { document: interface(project)?, screens: false, theme: None, accent: None, glass: None });
    }
    let asked = ["app.view(_init)".to_string(), field("screen"), field("theme"), field("accent"), field("glass")];
    let answers = evaluate(project, &asked)?;
    let [view, screen, theme, accent, glass] = answers.as_slice() else {
        return Err(Error::tool(RYTHME.name, "aucune interface reçue"));
    };
    let accents = &project.manifest.theme.accents;
    Ok(Opening {
        document: read(view, "")?,
        screens: many_screens(screen)?,
        theme: chosen(
            theme,
            |t: &String| ["system", "light", "dark", "contrast"].contains(&t.as_str()),
            || "`theme`, dans l'état de `init`, choisit les couleurs : \"system\", \"light\", \"dark\" ou \"contrast\"".to_string(),
        )?,
        accent: if accents.is_empty() {
            None
        } else {
            chosen(
                accent,
                |a: &String| a.is_empty() || accents.contains_key(a),
                || {
                    format!(
                        "`accent`, dans l'état de `init`, est un nom de [theme.accents] ({}), ou \"\" pour la couleur du projet",
                        accents.keys().cloned().collect::<Vec<_>>().join(", ")
                    )
                },
            )?
        },
        glass: chosen(
            glass,
            |_: &bool| true,
            || "`glass`, dans l'état de `init`, vaut true, ou false pour se passer du verre".to_string(),
        )?,
    })
}

/// Un champ de l'état de départ, seul dans une liste ; `()` s'il n'y est pas.
fn field(name: &str) -> String {
    format!("match _init\n  {{{name}}} -> [{name}]\n  _ -> ()\nend")
}

/// La réponse à [`field`], si la valeur convient.
fn chosen<T: serde::de::DeserializeOwned>(json: &str, fits: impl Fn(&T) -> bool, wrong: impl Fn() -> String) -> Result<Option<T>> {
    if json == "null" {
        return Ok(None);
    }
    match serde_json::from_str::<[T; 1]>(json) {
        Ok([value]) if fits(&value) => Ok(Some(value)),
        _ => Err(Error::Program(format!("{APP_PATH} : {}", wrong()))),
    }
}

fn many_screens(json: &str) -> Result<bool> {
    match json {
        "[[]]" => Ok(true),
        "null" => Ok(false),
        _ => Err(Error::Program(format!("{APP_PATH} : `screen`, dans l'état de `init`, est l'adresse du premier écran : elle vaut `[]`"))),
    }
}

fn has_screens(project: &Project) -> Result<bool> {
    if !is_live(project)? {
        return Ok(false);
    }
    many_screens(evaluate(project, &[field("screen")])?.first().map_or("null", String::as_str))
}

/// Ce qu'une visite de l'application a vu.
#[derive(Debug, Clone, Default)]
pub struct Tour {
    /// Les écrans ouverts.
    pub screens: usize,
    /// Leurs composants.
    pub nodes: usize,
    /// Les actions lancées.
    pub actions: usize,
    /// Chaque écran, tel qu'il s'ouvre : son adresse, et ce qu'il montre.
    pub pages: Vec<(String, Document)>,
}

/// Le plus d'écrans qu'une visite ouvre.
const MAX_SCREENS: usize = 200;

/// Visite l'application : suit les liens d'écran en écran, lance une fois
/// chaque action de chacun, et vérifie ce qui suit. Un lien qui ne mène nulle
/// part ou une action oubliée se voit ici, pas chez l'utilisateur.
pub fn tour(project: &Project, first: &Document) -> Result<Tour> {
    if keeps(project)? {
        check_kept(project)?;
    }
    let mut tour = Tour { screens: 1, nodes: first.len(), actions: 0, pages: vec![("/".to_string(), first.clone())] };
    if !is_live(project)? {
        return Ok(tour);
    }
    let screens = has_screens(project)?;
    let mut seen = BTreeSet::from(["/".to_string()]);
    let enters = enters(project)?;
    let mut open = vec![("_init".to_string(), String::new(), first.clone())];
    if screens {
        // N'importe qui peut écrire n'importe quelle adresse.
        let state = at("/adresse/inconnue", enters);
        let page = view(&state);
        look(project, &[("à une adresse inconnue (il faut un dernier cas `_ -> ...`) : ".to_string(), page)])?;
    }
    // Ce que rend `init`, puis chaque action, peut demander à un serveur.
    let mut asks = vec![("au départ : ".to_string(), "_init".to_string(), "app.init()".to_string())];
    if enters {
        let raw = "app.enter(_init)".to_string();
        let state = settled(&raw, "_init", screens);
        open = vec![(state.clone(), "au départ : ".to_string(), look(project, &[("au départ : ".to_string(), view(&state))])?.remove(0))];
        asks.push(("au départ : ".to_string(), "_init".to_string(), raw));
    }
    while !open.is_empty() {
        let mut actions = Vec::new();
        let mut links = Vec::new();
        for (state, place, document) in &open {
            for (node, event, action) in document.events() {
                for value in given(node, event, action) {
                    let raw = format!("app.act({state} {} {value})", Value::from(action.name.as_str()).to_rythme());
                    let after = settled(&raw, state, screens);
                    asks.push((format!("{place}après l'action `{}` : ", action.name), state.clone(), raw));
                    actions.push((format!("{place}après l'action `{}` : ", action.name), view(&after)));
                }
            }
            for link in document.links().into_iter().filter(|l| screens && l.starts_with('/')) {
                if seen.len() < MAX_SCREENS && seen.insert(link.to_string()) {
                    let place = format!("à l'adresse {link} : ");
                    if enters {
                        let arrived = at(link, false);
                        asks.push((place.clone(), arrived.clone(), format!("app.enter({arrived})")));
                    }
                    links.push((at(link, enters), place));
                }
            }
        }
        look(project, &actions)?;
        look(project, &answers(project, &asks, screens)?)?;
        asks.clear();
        let pages: Vec<(String, String)> = links.iter().map(|(state, place)| (place.clone(), view(state))).collect();
        let documents = look(project, &pages)?;
        let address = |place: &str| place.trim_start_matches("à l'adresse ").trim_end_matches(" : ").to_string();
        tour.pages.extend(links.iter().zip(&documents).map(|((_, place), document)| (address(place), document.clone())));
        tour.actions += actions.len();
        tour.screens += documents.len();
        tour.nodes += documents.iter().map(Document::len).sum::<usize>();
        open = links.into_iter().zip(documents).map(|((state, place), document)| (state, place, document)).collect();
    }
    Ok(tour)
}

/// L'état qu'un appel de `act` ou de `init` laisse.
fn settled(raw: &str, before: &str, screens: bool) -> String {
    if screens { format!("_suivi({before} {raw})") } else { format!("_etat({raw})") }
}

/// Une demande à un serveur, telle que `net.load` et `net.submit` la rendent.
#[derive(Deserialize)]
struct Ask {
    method: String,
    to: String,
    action: String,
    value: Option<Value>,
    #[serde(default)]
    body: serde_json::Value,
}

/// Les bibliothèques qu'un programme de `code.execute` peut utiliser, chacune en
/// un bloc : `[["ui", "ui = do…"], …]`, sans leurs commentaires.
pub fn embedded() -> Vec<(&'static str, String)> {
    let names = |source: &'static str| {
        let names = source.lines().filter_map(|l| l.strip_prefix("fn ")?.split('(').next()).filter(|n| !n.starts_with('_'));
        names.map(|n| format!("{n}: {n}")).collect::<Vec<_>>().join(" ")
    };
    [("ui", LIBRARIES[0].1), ("net", LIBRARIES[1].1), ("time", LIBRARIES[3].1), ("device", LIBRARIES[4].1), ("base", LIBRARIES[5].1)]
        .map(|(name, source)| {
            let code: Vec<&str> = source.lines().filter(|l| !l.is_empty() && !l.starts_with('#')).collect();
            (name, format!("{name} = do\n{}\n{{{}}}\nend\n", code.join("\n"), names(source)))
        })
        .into()
}

/// Exécute pour de vrai un programme de `code.execute`, et donne ce que `act` reçoit.
fn ran(project: &Project, program: &str) -> Result<String> {
    project.write(PROGRAM_PATH, &program.replace("use ryflow/", "use ../../src/ryflow/"))?;
    let report = report(project.root(), &["run", "--sandbox", "--format", "json", "--lang", "fr", PROGRAM_PATH])?;
    if report.ok {
        return Ok(format!("Ok({})", Value::from(report.stdout.as_str()).to_rythme()));
    }
    let first = report.diagnostics.iter().find(|d| d.severity == "error");
    let line = first.and_then(|d| d.range.as_ref()).map_or(0, |r| r.start.line);
    let message = first.map_or("", |d| d.message.as_str());
    Ok(format!("Err({{message: {} line: {line}}})", Value::from(message).to_rythme()))
}

/// Ce que `ryflow/device` et `ryflow/base` demandent à l'appareil, par leur méthode.
pub const DEVICE: [&str; 23] = [
    "share", "copy", "photo", "record", "locate", "notify", "forget", "haptic", "can", "resumed", "open", "unlock", "hide", "reveal",
    "erase", "file", "save", "contact", "paste", "awake", "badge", "info", "base",
];

const CAN_NOTHING: &str = "Ok({share: \"no\" copy: \"no\" photo: \"no\" haptic: \"no\" locate: \"no\" notify: \"no\" record: \"no\" unlock: \"no\" contact: \"no\" online: \"no\"})";
const CAN_ALL: &str = "Ok({share: \"yes\" copy: \"yes\" photo: \"yes\" haptic: \"yes\" locate: \"ask\" notify: \"ask\" record: \"ask\" unlock: \"yes\" contact: \"yes\" online: \"yes\"})";

/// Refuse une méthode de l'appareil dont la permission n'est pas déclarée.
pub fn allowed(project: &Project, uses: impl Fn(&str) -> bool) -> Result<()> {
    let given = &project.manifest.permissions;
    for (method, yes, name) in [
        ("record", given.microphone, "microphone"),
        ("locate", given.location, "location"),
        ("notify", given.notifications, "notifications"),
        ("unlock", given.biometrics, "biometrics"),
    ] {
        if uses(method) && !yes {
            return Err(Error::Program(format!(
                "device.{method} demande une permission : écrivez `{name} = true` sous [permissions], dans project.ryflow"
            )));
        }
    }
    Ok(())
}

/// Vérifie une demande à l'appareil, et donne ce qui peut revenir ; rien si ce n'en est pas une.
fn from_device(ask: &Ask) -> std::result::Result<Option<Vec<(&'static str, &'static str)>>, String> {
    let number = |name: &str| ask.body.get(name).and_then(serde_json::Value::as_f64);
    let text = |name: &str| ask.body.get(name).and_then(serde_json::Value::as_str);
    let refused = ("sans la permission", "Err(\"refused\")");
    let cannot = ("quand l'appareil ne sait pas faire", "Err(\"unavailable\")");
    let done = ("quand c'est fait", "Ok(true)");
    Ok(Some(match ask.method.as_str() {
        "share" | "copy" => {
            shareable(ask)?;
            vec![cannot, done]
        }
        "photo" => vec![
            ("sans photo", "Err(\"cancelled\")"),
            ("quand l'appareil est plein", "Err(\"full\")"),
            ("avec une photo", "Ok(\"data:image/jpeg;base64,/9j/2Q==\")"),
        ],
        "record" => {
            if !number("seconds").is_some_and(|s| (1.0..=60.0).contains(&s)) {
                return Err("device.record attend de 1 à 60 secondes".to_string());
            }
            vec![refused, cannot, ("avec un son", "Ok(\"data:audio/mp4;base64,AAAA\")")]
        }
        "locate" => vec![refused, cannot, ("avec une position", "Ok({latitude: 48.8566 longitude: 2.3522 accuracy: 25.0})")],
        "notify" => {
            if text("title").is_none_or(str::is_empty) || text("text").is_none() || text("id").is_none_or(str::is_empty) {
                return Err("device.notify attend {title text}, des textes, avec un titre".to_string());
            }
            if !text("to").is_some_and(|t| t.is_empty() || t.starts_with("#/")) {
                return Err("device.notify : `to` est un écran de l'application, comme \"#/tache/3\"".to_string());
            }
            if !number("after").is_some_and(|s| (0.0..=2_592_000.0).contains(&s)) {
                return Err("device.notify : `after` va de 0 à 2592000 secondes, trente jours".to_string());
            }
            vec![refused, cannot, done]
        }
        "forget" => Vec::new(),
        "haptic" => {
            if !text("style").is_some_and(|s| ["light", "medium", "heavy", "success", "warning", "error"].contains(&s)) {
                return Err("device.haptic attend \"light\", \"medium\", \"heavy\", \"success\", \"warning\" ou \"error\"".to_string());
            }
            Vec::new()
        }
        "can" => {
            vec![("quand rien n'est possible", CAN_NOTHING), ("quand tout est possible", CAN_ALL)]
        }
        "resumed" => vec![("au retour dans l'application", "Ok(true)")],
        "open" => {
            let known = |u: &str| {
                (u.starts_with("https://") && ryflow_ui_ir::is_address(u))
                    || ["tel:", "sms:", "mailto:"].iter().any(|s| u.len() > s.len() && u.starts_with(s))
            };
            if !text("url").is_some_and(known) {
                return Err("device.open attend une adresse https://, tel:, sms: ou mailto:".to_string());
            }
            vec![cannot, done]
        }
        "unlock" => {
            if text("reason").is_none_or(|t| t.trim().is_empty()) {
                return Err("device.unlock attend une raison, que la personne lira".to_string());
            }
            vec![refused, cannot, ("quand la personne renonce", "Err(\"cancelled\")"), ("quand c'est elle", "Ok(true)")]
        }
        "hide" | "reveal" | "erase" => {
            if !text("name").is_some_and(|n| !n.is_empty() && n.len() <= 100)
                || (ask.method == "hide" && !text("text").is_some_and(|t| t.len() <= 4096))
            {
                return Err(format!("device.{} attend un nom d'au plus 100 caractères, et un texte d'au plus 4096", ask.method));
            }
            match ask.method.as_str() {
                "hide" => vec![cannot, done],
                "reveal" => vec![("quand il n'y a rien à ce nom", "Err(\"missing\")"), cannot, ("avec le secret", "Ok(\"secret\")")],
                _ => Vec::new(),
            }
        }
        "file" => {
            let types = ask.body.get("types").and_then(serde_json::Value::as_array);
            if !types.is_some_and(|l| {
                l.iter().all(|t| t.as_str().is_some_and(|t| t.len() > 1 && t.starts_with('.') && t[1..].chars().all(char::is_alphanumeric)))
            }) {
                return Err("device.file attend des fins de nom, comme [\".csv\" \".txt\"], ou []".to_string());
            }
            vec![
                ("sans fichier", "Err(\"cancelled\")"),
                ("quand il est trop gros", "Err(\"full\")"),
                ("avec un texte", "Ok({name: \"liste.csv\" size: 9 text: \"Pain;1,20\" data: \"\"})"),
                ("avec autre chose", "Ok({name: \"a.pdf\" size: 3 text: \"\" data: \"data:application/pdf;base64,AAAA\"})"),
            ]
        }
        "save" => {
            let named =
                text("name").is_some_and(|n| !n.is_empty() && n.len() <= 120 && !n.starts_with('.') && !n.contains(['/', '\\', '\n', ':']));
            if !named || text("content").is_none() {
                return Err("device.save attend un nom de fichier, comme \"liste.csv\", et un texte".to_string());
            }
            vec![("quand la personne renonce", "Err(\"cancelled\")"), cannot, done]
        }
        "contact" => vec![
            ("quand la personne renonce", "Err(\"cancelled\")"),
            cannot,
            ("avec une personne", "Ok({name: \"Léa Martin\" phone: \"+33 6 12 34 56 78\" email: \"\"})"),
        ],
        "paste" => vec![refused, cannot, ("avec un texte", "Ok(\"copié\")")],
        "awake" => Vec::new(),
        "badge" => {
            if !number("count").is_some_and(|n| (0.0..=9999.0).contains(&n)) {
                return Err("device.badge attend un nombre, de 0 à 9999".to_string());
            }
            Vec::new()
        }
        "info" => vec![
            ("sur un iPhone", "Ok({platform: \"ios\" system: \"iOS 26\" model: \"iPhone\" version: \"0.1.0\" language: \"fr\"})"),
            ("sur Android", "Ok({platform: \"android\" system: \"Android 16\" model: \"Pixel 9\" version: \"0.1.0\" language: \"fr\"})"),
            ("dans un navigateur", "Ok({platform: \"web\" system: \"\" model: \"\" version: \"0.1.0\" language: \"fr\"})"),
        ],
        "base" => {
            // Une table se nomme comme une variable : son nom devient celui d'un magasin.
            let table =
                text("table").is_some_and(|t| (1..=40).contains(&t.len()) && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'));
            if !table {
                return Err("une table de ryflow/base se nomme avec des lettres, des chiffres et _, quarante au plus".to_string());
            }
            if text("id").is_some_and(|i| i.is_empty() || i.len() > 200) {
                return Err("dans ryflow/base, un nom a de 1 à 200 caractères".to_string());
            }
            match text("do").unwrap_or_default() {
                "get" => vec![("quand il n'y a rien à ce nom", "Err(\"missing\")"), cannot],
                "all" => vec![cannot, ("quand la table est vide", "Ok([])")],
                "count" => vec![cannot, ("avec un nombre", "Ok(3)")],
                "put" => vec![("quand l'appareil est plein", "Err(\"full\")"), done],
                _ => vec![cannot, done],
            }
        }
        _ => return Ok(None),
    }))
}

/// Ce qui se partage ou se copie : des textes, et une adresse que l'on peut ouvrir.
fn shareable(ask: &Ask) -> std::result::Result<(), String> {
    let field = |name: &str| ask.body.get(name).map(|v| v.as_str());
    let known =
        ask.body.as_object().is_some_and(|b| b.iter().all(|(k, v)| ["title", "text", "url"].contains(&k.as_str()) && v.is_string()));
    if ask.method == "copy" {
        return if known { Ok(()) } else { Err("device.copy attend un texte".to_string()) };
    }
    if !known || (field("text").is_none() && field("url").is_none()) {
        return Err("device.share attend {title text url}, des textes, avec au moins `text` ou `url`".to_string());
    }
    match field("url").flatten() {
        Some(url) if !url.starts_with("#/") && !ryflow_ui_ir::is_address(url) => {
            Err(format!("« {url} » n'est pas une adresse à partager : #/tache/3, un fichier du projet ou https://"))
        }
        _ => Ok(()),
    }
}

/// Vérifie les demandes, et donne les écrans qui suivent leurs réponses : un
/// serveur qui ne répond pas, et le contenu du fichier s'il est au projet.
fn answers(project: &Project, asks: &[(String, String, String)], screens: bool) -> Result<Vec<(String, String)>> {
    let expressions: Vec<String> = asks.iter().map(|(_, _, raw)| format!("_demandes({raw})")).collect();
    if expressions.is_empty() {
        return Ok(Vec::new());
    }
    let mut pages = Vec::new();
    let after = |raw: &str, before: &str, place: &str, ask: &Ask, when: &str, result: &str| {
        let value = ask.value.as_ref().map_or(result.to_string(), |v| format!("[{} {result}]", v.to_rythme()));
        let state = settled(raw, before, screens);
        let next = format!("app.act({state} {} {value})", Value::from(ask.action.as_str()).to_rythme());
        (format!("{place}après la réponse `{}`, {when} : ", ask.action), view(&settled(&next, &state, screens)))
    };
    for (json, (place, before, raw)) in evaluate(project, &expressions)?.iter().zip(asks) {
        let wrong = |what: String| Error::Program(format!("{APP_PATH} {place}{what}"));
        let demands: Vec<Ask> = serde_json::from_str(json)
            .map_err(|e| wrong(format!("une demande illisible : écrivez-la avec net.load ou net.submit ({e})")))?;
        for ask in demands {
            // Certaines demandes n'attendent rien en retour, ou s'en passent quand on ne le dit pas.
            let silent = ask.action.is_empty()
                && ["forget", "haptic", "erase", "awake", "badge", "open", "hide", "save", "base"].contains(&ask.method.as_str())
                && !["get", "all", "count"].contains(&ask.body.get("do").and_then(serde_json::Value::as_str).unwrap_or_default());
            if !silent && !ryflow_ui_ir::is_name(&ask.action) {
                return Err(wrong(format!("« {} » ne peut pas nommer une action", ask.action)));
            }
            if ask.method == "wait" {
                if !ask.body.as_f64().is_some_and(|s| (0.0..=86_400.0).contains(&s)) {
                    return Err(wrong(format!("time.later attend de 0 à 86400 secondes, et non {}", ask.body)));
                }
                pages.push(after(raw, before, place, &ask, "plus tard", "1800000000.5"));
                continue;
            }
            if let Some(results) = from_device(&ask).map_err(wrong)? {
                allowed(project, |m| m == ask.method)?;
                for (when, result) in if silent { Vec::new() } else { results } {
                    pages.push(after(raw, before, place, &ask, when, result));
                }
                continue;
            }
            if ask.method == "run" {
                let Some(program) = ask.body.as_str() else {
                    return Err(wrong("code.execute attend un programme, en texte".to_string()));
                };
                for (when, result) in [
                    ("quand le programme échoue", "Err({message: \"faux\" line: 1})".to_string()),
                    ("quand le programme a fini", ran(project, program)?),
                ] {
                    pages.push(after(raw, before, place, &ask, when, &result));
                }
                continue;
            }
            if !["get", "post", "put", "patch", "delete"].contains(&ask.method.as_str()) {
                return Err(wrong(format!("net.submit ne connaît pas « {} » : post, put, patch ou delete", ask.method)));
            }
            if !ryflow_ui_ir::is_address(&ask.to) {
                return Err(wrong(format!("« {} » n'est pas une adresse : /api/taches, un fichier du projet ou https://", ask.to)));
            }
            if let Some(rest) = ask.to.strip_prefix("https://") {
                let server = rest.split(['/', '?', '#']).next().unwrap_or_default();
                if !project.manifest.network.servers.iter().any(|s| s == server) {
                    return Err(wrong(format!("{server} n'est pas déclaré : ajoutez-le à `servers`, sous [network], dans project.ryflow")));
                }
            }
            let mut results = vec![("sans réponse du serveur", "Err(\"network\")".to_string())];
            let path = ask.to.split(['?', '#']).next().unwrap_or_default();
            if path.starts_with("assets/") && ask.method == "get" {
                let file = project.root().join(path);
                let text = std::fs::read_to_string(&file).map_err(|e| Error::io(&file, e))?;
                results.push(("avec le fichier", format!("Ok(unwrap(parse_json({})))", Value::from(text.as_str()).to_rythme())));
            }
            for (when, result) in results {
                pages.push(after(raw, before, place, &ask, when, &result));
            }
        }
    }
    Ok(pages)
}

fn view(state: &str) -> String {
    format!("app.view({state})")
}

/// Le premier état, à cette adresse.
fn at(link: &str, enters: bool) -> String {
    let state = format!("_a({})", Value::from(link).to_rythme());
    if enters { format!("_net(_etat(app.enter({state})))") } else { state }
}

/// Ce que le navigateur donnerait à `act` avec cette action. Chaque ligne d'un
/// menu fait autre chose : toutes s'essaient.
fn given(node: &Node, event: &str, action: &Action) -> Vec<String> {
    let bound = action.value.as_ref().map(Value::to_rythme);
    // Un interrupteur change de côté, un choix de réponse, un champ garde son texte.
    let now = node.text("value");
    let end = |name: &str| node.props.get(name).filter(|_| node.kind == Kind::Slider);
    let content = || match (node.props.get("on"), end("low"), end("high")) {
        (Some(Value::Bool(on)), ..) => Value::Bool(!on),
        // Un réglage va à l'autre bout.
        (_, Some(low), Some(high)) => if node.number("value") == high.as_number() { low } else { high }.clone(),
        _ => Value::from(node.answers().iter().map(|(value, _)| *value).find(|value| *value != now).unwrap_or(now)),
    };
    let all = match node.kind {
        Kind::Menu => node.answers().iter().map(|(value, _)| Value::from(*value)).collect(),
        Kind::Collection => node.items().iter().map(|[key, ..]| Value::from(*key)).collect(),
        _ => vec![content()],
    };
    match (event == "change", bound) {
        (true, Some(bound)) => all.iter().map(|v| format!("[{bound} {}]", v.to_rythme())).collect(),
        (true, None) => all.iter().map(Value::to_rythme).collect(),
        (false, bound) => vec![bound.unwrap_or_else(|| "()".to_string())],
    }
}

/// Calcule et vérifie des écrans ; une erreur dit lequel.
fn look(project: &Project, pages: &[(String, String)]) -> Result<Vec<Document>> {
    if pages.is_empty() {
        return Ok(Vec::new());
    }
    let expressions: Vec<String> = pages.iter().map(|(_, page)| page.clone()).collect();
    let answers = match evaluate(project, &expressions) {
        Ok(answers) => answers,
        Err(all) => {
            // Un par un, pour trouver celui qui s'arrête.
            for (when, page) in pages {
                evaluate(project, std::slice::from_ref(page)).map_err(|e| Error::Program(format!("{when}{e}")))?;
            }
            return Err(all);
        }
    };
    answers.iter().zip(pages).map(|(json, (when, _))| read(json, when)).collect()
}

/// Le projet en un seul fichier RYTHME, où `_app` porte `init`, `act` et `view`.
pub fn bundle(project: &Project) -> Result<Bundled> {
    bundle::write(project.root(), &packages(project)?, false)
}

/// Le même, où chaque composant porte `source` : son fichier et son rang parmi ceux que
/// `ryflow_editor::calls` y trouve. C'est l'aperçu du Studio.
pub fn marked_bundle(project: &Project) -> Result<Bundled> {
    bundle::write(project.root(), &packages(project)?, true)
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

/// Exécute à part une fonction d'un paquet, avec des valeurs en JSON : ni fichiers, ni réseau,
/// ni variables d'environnement. Rend sa réponse, en JSON elle aussi.
pub fn call(project: &Project, file: &str, function: &str, input: &[serde_json::Value]) -> Result<serde_json::Value> {
    packages(project)?;
    let words = input.iter().map(|v| format!("unwrap(parse_json({}))", Value::from(v.to_string().as_str()).to_rythme()));
    let program = format!(
        "# Écrit par RYFLOW : lance un outil d'extension.\nuse {file} as outil\n\nprint(\"{MARK}0 \" + to_json(outil.{function}({})))\n",
        words.collect::<Vec<_>>().join(" ")
    );
    project.write("build/ir/outil.ry", &program)?;
    let report = report(project.root(), &["run", "--sandbox", "--format", "json", "--lang", "fr", "build/ir/outil.ry"])?;
    if !report.ok {
        return Err(Error::Program(report.shown("error").join("\n")));
    }
    let mark = format!("{MARK}0 ");
    let line = report.stdout.lines().rev().find_map(|l| l.strip_prefix(&mark)).unwrap_or("null");
    serde_json::from_str(line).map_err(|e| Error::Program(format!("une réponse illisible ({e})")))
}

/// Lit un texte à une adresse https, par RYTHME : RYFLOW n'a pas son propre accès au réseau.
pub fn download(address: &str) -> Result<String> {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-._~/:?=&%".contains(&b);
    if !address.starts_with("https://") || !address.bytes().all(plain) {
        return Err(Error::Invalid(format!("« {address} » n'est pas une adresse en https")));
    }
    let code =
        format!("match http_get(\"{address}\")\n  Ok(texte) -> print(to_json([texte]))\n  Err(raison) -> print(to_json(raison))\nend\n");
    let output = RYTHME.run(Path::new("."), &["-e", &code], LIMIT * 4)?;
    match serde_json::from_str::<serde_json::Value>(output.stdout.trim()) {
        Ok(serde_json::Value::Array(all)) => Ok(all.first().and_then(|t| t.as_str()).unwrap_or_default().to_string()),
        Ok(reason) => Err(Error::Invalid(format!("{address} : {}", reason.as_str().unwrap_or("pas de réponse")))),
        Err(_) => Err(Error::tool(RYTHME.name, output.stderr.trim().to_string())),
    }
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
    if is_live(project)? {
        program.push_str(HELPERS);
        let source = std::fs::read_to_string(project.root().join(APP_PATH)).unwrap_or_default();
        program.push_str(if bundle::defines(&source, "enter") { "_entrer = app.enter\n" } else { "fn _entrer(etat) = etat\n" });
    }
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
