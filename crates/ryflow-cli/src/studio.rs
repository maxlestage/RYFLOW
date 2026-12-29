//! `ryflow studio` : l'éditeur visuel, servi à cette machine seule.
//!
//! Le Studio ne garde rien à lui : chaque geste change un fichier du projet, que l'on peut
//! aussi changer ailleurs. L'aperçu est l'application elle-même, refaite à chaque changement.

use crate::dev::{self, Status};
use crate::web::Purpose;
use ryflow_core::{Error, FACILE, MANIFEST_FILE, Manifest, Project, RYTHME, Result, set_line};
use ryflow_editor::Edit;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

const PAGE: &str = include_str!("../studio/index.html");
const STYLE: &str = include_str!("../studio/studio.css");
const SCRIPT: &str = include_str!("../studio/studio.js");
/// Le plus gros fichier que l'on peut déposer.
const LARGEST: usize = 25 * 1024 * 1024;

/// Un fichier avant et après un geste.
struct Step {
    label: String,
    path: String,
    before: Option<String>,
    after: Option<String>,
}

#[derive(Default)]
struct History {
    done: Vec<Step>,
    undone: Vec<Step>,
}

struct Studio {
    root: PathBuf,
    /// Le mot que seule la page du Studio connaît : un autre site ne peut rien demander.
    word: String,
    port: u16,
    preview: u16,
    status: Mutex<Status>,
    history: Mutex<History>,
}

fn lock<T>(what: &Mutex<T>) -> MutexGuard<'_, T> {
    what.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ouvre le Studio, jusqu'à Ctrl-C.
pub fn serve(port: u16) -> Result<()> {
    crate::needs(FACILE)?;
    let project = Project::open(Path::new("."))?;
    let stop = dev::until_asked()?;
    let wrong = |e: std::io::Error| Error::Invalid(format!("le port {port} est pris, ou refusé : {e}"));
    let listener = TcpListener::bind(("127.0.0.1", port)).map_err(wrong)?;
    listener.set_nonblocking(true).map_err(wrong)?;
    // Deux hasards du système, mis bout à bout.
    let chance = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let studio = Arc::new(Studio {
        root: project.root().to_path_buf(),
        word: format!("{:016x}{:016x}", chance(), chance()),
        port,
        preview: port + 1,
        status: Mutex::default(),
        history: Mutex::default(),
    });
    println!("Studio, {} : http://localhost:{port}   (Ctrl-C pour arrêter)", project.manifest.app.name);
    let (here, ended) = (Arc::clone(&studio), Arc::clone(&stop));
    thread::scope(|scope| {
        scope.spawn(move || {
            while !ended.load(Ordering::SeqCst) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let studio = Arc::clone(&here);
                        thread::spawn(move || {
                            // Une page qui s'en va au milieu d'une réponse n'est pas une erreur du Studio.
                            let _ = answer(&studio, stream);
                        });
                    }
                    Err(_) => thread::sleep(Duration::from_millis(15)),
                }
            }
        });
        let done = dev::run(&project, studio.preview, Purpose::Studio, &stop, |status| *lock(&studio.status) = status.clone());
        stop.store(true, Ordering::SeqCst);
        done
    })
}

struct Request {
    method: String,
    path: String,
    query: BTreeMap<String, String>,
    headers: BTreeMap<String, String>,
    body: Vec<u8>,
}

fn read(stream: &TcpStream) -> std::io::Result<Option<Request>> {
    stream.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_secs(20)))?;
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    reader.by_ref().take(16_384).read_line(&mut line)?;
    let mut words = line.split_whitespace();
    let (Some(method), Some(target)) = (words.next(), words.next()) else { return Ok(None) };
    let (method, target) = (method.to_string(), target.to_string());
    let mut headers = BTreeMap::new();
    loop {
        let mut line = String::new();
        reader.by_ref().take(16_384).read_line(&mut line)?;
        let Some((name, value)) = line.trim_end().split_once(':') else { break };
        headers.insert(name.to_ascii_lowercase(), value.trim().to_string());
        if headers.len() > 100 {
            return Ok(None);
        }
    }
    let length: usize = headers.get("content-length").and_then(|n| n.parse().ok()).unwrap_or(0);
    if length > LARGEST {
        return Ok(None);
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body)?;
    let (path, query) = target.split_once('?').unwrap_or((&target, ""));
    let query = query.split('&').filter_map(|p| p.split_once('=')).map(|(k, v)| (k.to_string(), decode(v))).collect();
    Ok(Some(Request { method, path: decode(path), query, headers, body }))
}

/// Un texte d'adresse, `%C3%A9` compris.
fn decode(text: &str) -> String {
    let mut out = Vec::new();
    let mut bytes = text.bytes();
    while let Some(b) = bytes.next() {
        let hex = |b: Option<u8>| b.and_then(|b| char::from(b).to_digit(16));
        match b {
            b'%' => {
                let (high, low) = (hex(bytes.next()), hex(bytes.next()));
                if let (Some(high), Some(low)) = (high, low) {
                    out.push(u8::try_from(high * 16 + low).unwrap_or(b'?'));
                }
            }
            b => out.push(b),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn send(mut stream: &TcpStream, code: &str, kind: &str, body: &[u8]) -> std::io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nReferrer-Policy: no-referrer\r\nConnection: close\r\n\r\n",
        body.len()
    )?;
    stream.write_all(body)
}

fn answer(studio: &Studio, stream: TcpStream) -> std::io::Result<()> {
    let Some(request) = read(&stream)? else { return send(&stream, "400 Bad Request", "text/plain", b"") };
    // Le nom demandé doit être celui de cette machine : un site ne peut pas se faire passer pour elle.
    let host = request.headers.get("host").map(String::as_str).unwrap_or_default();
    if ![format!("localhost:{}", studio.port), format!("127.0.0.1:{}", studio.port)].iter().any(|h| h == host) {
        return send(&stream, "421 Misdirected Request", "text/plain", b"");
    }
    match request.path.as_str() {
        "/" => {
            let page = PAGE.replace("{{mot}}", &studio.word).replace("{{apercu}}", &studio.preview.to_string());
            return send(&stream, "200 OK", "text/html; charset=utf-8", page.as_bytes());
        }
        "/studio.css" => return send(&stream, "200 OK", "text/css; charset=utf-8", STYLE.as_bytes()),
        "/studio.js" => return send(&stream, "200 OK", "text/javascript; charset=utf-8", SCRIPT.as_bytes()),
        _ => {}
    }
    // Une image s'affiche par son adresse : elle ne porte pas d'en-tête, mais le mot.
    let word = request.headers.get("x-ryflow").or_else(|| request.query.get("mot"));
    if word != Some(&studio.word) {
        return send(&stream, "403 Forbidden", "text/plain", b"");
    }
    if request.method == "GET" && request.path == "/api/ressource" {
        let name = request.query.get("nom").map(String::as_str).unwrap_or_default();
        return match studio.inside(name).and_then(|p| fs::read(&p).map_err(|e| Error::io(p, e))) {
            Ok(bytes) => send(&stream, "200 OK", kind_of(name), &bytes),
            Err(_) => send(&stream, "404 Not Found", "text/plain", b""),
        };
    }
    let (code, value) = match studio.handle(&request) {
        Ok(value) => ("200 OK", value),
        Err(e) => ("422 Unprocessable Content", json!({ "erreur": e.to_string() })),
    };
    send(&stream, code, "application/json; charset=utf-8", value.to_string().as_bytes())
}

fn kind_of(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase().as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "gif" => "image/gif",
        "mp4" => "video/mp4",
        "mp3" => "audio/mpeg",
        // Un SVG peut porter un script : il se montre comme un texte.
        _ => "text/plain; charset=utf-8",
    }
}

/// Un fichier que l'éditeur de code ouvre.
fn is_text(path: &str) -> bool {
    path == MANIFEST_FILE || [".ry", ".json", ".md", ".txt", ".csv", ".toml", ".ryflow"].iter().any(|end| path.ends_with(end))
}

impl Studio {
    fn project(&self) -> Result<Project> {
        Project::open(&self.root)
    }

    /// Un chemin du projet : rien qui en sorte, ni de caché, ni de construit.
    fn inside(&self, path: &str) -> Result<PathBuf> {
        let relative = Path::new(path);
        let plain = relative.components().all(|c| matches!(c, Component::Normal(name) if !name.to_string_lossy().starts_with('.')));
        let first = path.split('/').next().unwrap_or_default();
        let known = path == MANIFEST_FILE || ["src", "tests", "assets", "server", "extensions"].contains(&first);
        if path.is_empty() || !plain || !known {
            return Err(Error::Invalid(format!("« {path} » n'est pas un fichier que le Studio ouvre")));
        }
        let full = self.root.join(relative);
        // Un lien symbolique pourrait mener ailleurs : le dossier réel doit être dans le projet.
        let parent = full.ancestors().skip(1).find(|p| p.exists()).unwrap_or(&self.root);
        let real = fs::canonicalize(parent).map_err(|e| Error::io(parent, e))?;
        let root = fs::canonicalize(&self.root).map_err(|e| Error::io(&self.root, e))?;
        if !real.starts_with(&root) || fs::symlink_metadata(&full).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(Error::Invalid(format!("« {path} » mène hors du projet")));
        }
        Ok(full)
    }

    fn text(&self, path: &str) -> Result<String> {
        let full = self.inside(path)?;
        fs::read_to_string(&full).map_err(|e| Error::io(full, e))
    }

    fn put(&self, path: &str, text: Option<&str>) -> Result<()> {
        let full = self.inside(path)?;
        match text {
            Some(text) => {
                if let Some(parent) = full.parent() {
                    fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
                }
                fs::write(&full, text).map_err(|e| Error::io(full, e))
            }
            None => fs::remove_file(&full).map_err(|e| Error::io(full, e)),
        }
    }

    /// Change un fichier, et retient ce qu'il était.
    fn change(&self, label: &str, path: &str, after: Option<&str>) -> Result<Value> {
        let before = self.inside(path)?.is_file().then(|| self.text(path)).transpose()?;
        if before.as_deref() != after {
            self.put(path, after)?;
            let mut history = lock(&self.history);
            // Écrire dans un même fichier sans s'arrêter ne fait qu'un geste.
            let writing = "Écrire dans ";
            match history.done.last_mut() {
                Some(last) if label.starts_with(writing) && last.label == label => last.after = after.map(str::to_string),
                _ => history.done.push(Step { label: label.to_string(), path: path.to_string(), before, after: after.map(str::to_string) }),
            }
            history.undone.clear();
            if history.done.len() > 200 {
                history.done.remove(0);
            }
        }
        self.file(path)
    }

    /// Un fichier, tel que la page le montre.
    fn file(&self, path: &str) -> Result<Value> {
        let text = if self.inside(path)?.is_file() { Some(self.text(path)?) } else { None };
        let calls = text.as_deref().filter(|_| path.ends_with(".ry")).map(ryflow_editor::calls).unwrap_or_default();
        let history = lock(&self.history);
        let labels = |all: &[Step]| all.iter().rev().take(30).map(|s| s.label.clone()).collect::<Vec<_>>();
        Ok(
            json!({ "chemin": path, "texte": text, "composants": calls, "faits": labels(&history.done), "defaits": labels(&history.undone) }),
        )
    }

    fn step(&self, back: bool) -> Result<Value> {
        let mut history = lock(&self.history);
        let from = if back { &mut history.done } else { &mut history.undone };
        let Some(step) = from.pop() else { return Err(Error::Invalid("il n'y a plus rien à reprendre".to_string())) };
        let (expected, wanted) = if back { (&step.after, &step.before) } else { (&step.before, &step.after) };
        let here = if self.inside(&step.path)?.is_file() { Some(self.text(&step.path)?) } else { None };
        if here != *expected {
            history.done.clear();
            history.undone.clear();
            return Err(Error::Invalid(format!("{} a changé ailleurs depuis : l'historique repart de maintenant", step.path)));
        }
        self.put(&step.path, wanted.as_deref())?;
        let path = step.path.clone();
        if back {
            history.undone.push(step)
        } else {
            history.done.push(step)
        }
        drop(history);
        self.file(&path)
    }

    fn handle(&self, request: &Request) -> Result<Value> {
        let body = || serde_json::from_slice::<Value>(&request.body).map_err(|e| Error::Invalid(e.to_string()));
        let word = |v: &Value, name: &str| v.get(name).and_then(Value::as_str).unwrap_or_default().to_string();
        match (request.method.as_str(), request.path.as_str()) {
            ("GET", "/api/projet") => self.overview(),
            ("GET", "/api/etat") => {
                let status = lock(&self.status).clone();
                Ok(json!({ "version": status.version, "erreur": status.error }))
            }
            ("GET", "/api/fichier") => self.file(request.query.get("chemin").map(String::as_str).unwrap_or_default()),
            ("POST", "/api/ecrire") => {
                let body = body()?;
                let path = word(&body, "chemin");
                if !is_text(&path) {
                    return Err(Error::Invalid(format!("« {path} » n'est pas un texte")));
                }
                let text = word(&body, "texte");
                if path == MANIFEST_FILE {
                    Manifest::parse(&text, Path::new(MANIFEST_FILE))?;
                }
                self.change(&format!("Écrire dans {path}"), &path, Some(&text))
            }
            ("POST", "/api/changer") => {
                let body = body()?;
                let path = word(&body, "chemin");
                let edit: Edit =
                    serde_json::from_value(body.get("geste").cloned().unwrap_or_default()).map_err(|e| Error::Invalid(e.to_string()))?;
                let after = ryflow_editor::apply(&self.text(&path)?, &edit)?;
                self.change(&word(&body, "nom"), &path, Some(&self.tidy(&after)?))
            }
            ("POST", "/api/theme") => {
                let body = body()?;
                let (section, key) = (word(&body, "section"), word(&body, "cle"));
                let plain = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_lowercase() || b == b'_' || b == b'-');
                if !["theme", "theme.light", "theme.dark"].contains(&section.as_str()) || !plain(&key) {
                    return Err(Error::Invalid("ce réglage n'est pas du thème".to_string()));
                }
                let value = match body.get("valeur") {
                    Some(Value::String(t)) => Some(Value::String(t.clone()).to_string()),
                    Some(Value::Number(n)) => Some(n.to_string()),
                    Some(Value::Bool(b)) => Some(b.to_string()),
                    _ => None,
                };
                let after = set_line(&self.text(MANIFEST_FILE)?, &section, &key, value.as_deref());
                Manifest::parse(&after, Path::new(MANIFEST_FILE))?;
                self.change(&format!("Thème : {key}"), MANIFEST_FILE, Some(&after))?;
                self.overview()
            }
            ("POST", "/api/annuler") => self.step(true),
            ("POST", "/api/retablir") => self.step(false),
            ("POST", "/api/supprimer") => {
                let path = word(&body()?, "chemin");
                if path == MANIFEST_FILE || path == ryflow_rythme::APP_PATH {
                    return Err(Error::Invalid(format!("sans {path}, il n'y a plus d'application")));
                }
                if is_text(&path) {
                    self.change(&format!("Supprimer {path}"), &path, None)?;
                } else {
                    // Une image ne se retient pas dans l'historique : la page l'a dit avant.
                    let full = self.inside(&path)?;
                    fs::remove_file(&full).map_err(|e| Error::io(full, e))?;
                }
                self.overview()
            }
            ("POST", "/api/deposer") => {
                let name = request.query.get("nom").map(String::as_str).unwrap_or_default();
                let safe = |c: char| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '-' };
                let name: String = name.chars().map(safe).collect::<String>().trim_start_matches(['.', '-']).to_ascii_lowercase();
                let path = format!("assets/{name}");
                let full = self.inside(&path)?;
                if full.exists() {
                    return Err(Error::Invalid(format!("{path} existe déjà : je n'y touche pas")));
                }
                if let Some(parent) = full.parent() {
                    fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
                }
                fs::write(&full, &request.body).map_err(|e| Error::io(full, e))?;
                self.overview()
            }
            ("POST", "/api/lancer") => self.launch(&word(&body()?, "quoi")),
            _ => Err(Error::Invalid("le Studio ne connaît pas cette demande".to_string())),
        }
    }

    /// Le code, mis en forme par RYTHME ; tel quel s'il ne se lit pas encore.
    fn tidy(&self, code: &str) -> Result<String> {
        let path = self.root.join("build/ir/mise_en_forme.ry");
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
        }
        fs::write(&path, code).map_err(|e| Error::io(&path, e))?;
        RYTHME.run(&self.root, &["fmt", "build/ir/mise_en_forme.ry"], Duration::from_secs(20))?;
        fs::read_to_string(&path).map_err(|e| Error::io(path, e))
    }

    /// `ryflow check`, `test`, `lint` ou `build`, et ce qu'ils disent.
    fn launch(&self, what: &str) -> Result<Value> {
        let words: &[&str] = match what {
            "check" => &["check"],
            "lint" => &["lint"],
            "test" => &["test"],
            "web" => &["build"],
            "android" => &["build", "--target", "android"],
            "ios" => &["build", "--target", "ios"],
            "package" => &["package"],
            _ => return Err(Error::Invalid(format!("« {what} » ne se lance pas d'ici"))),
        };
        let exe = std::env::current_exe().map_err(|e| Error::Invalid(e.to_string()))?;
        let done = Command::new(exe).args(words).current_dir(&self.root).output().map_err(|e| Error::Invalid(e.to_string()))?;
        let said = format!("{}{}", String::from_utf8_lossy(&done.stdout), String::from_utf8_lossy(&done.stderr));
        Ok(json!({ "ok": done.status.success(), "dit": said.trim() }))
    }

    /// Le projet entier, pour la page.
    fn overview(&self) -> Result<Value> {
        fn walk(folder: &Path, before: &str, files: &mut Vec<Value>) {
            let mut entries: Vec<_> = fs::read_dir(folder).into_iter().flatten().flatten().collect();
            entries.sort_by_key(fs::DirEntry::file_name);
            for entry in entries {
                let name = format!("{before}{}", entry.file_name().to_string_lossy());
                let Ok(about) = entry.metadata() else { continue };
                if name.rsplit('/').next().is_some_and(|n| n.starts_with('.')) || name.ends_with("/ryflow") {
                    continue;
                }
                if about.is_dir() {
                    walk(&entry.path(), &format!("{name}/"), files);
                } else {
                    files.push(json!({ "chemin": name, "taille": about.len(), "texte": is_text(&name) }));
                }
            }
        }
        let mut files = vec![json!({ "chemin": MANIFEST_FILE, "taille": 0, "texte": true })];
        for part in ["src", "assets", "tests", "server", "extensions"] {
            walk(&self.root.join(part), &format!("{part}/"), &mut files);
        }
        let project = self.project()?;
        let theme = serde_json::to_value(&project.manifest.theme).map_err(|e| Error::Invalid(e.to_string()))?;
        let targets = project.manifest.targets;
        Ok(json!({
            "nom": project.manifest.app.name,
            "fichiers": files,
            "theme": theme,
            "cibles": { "web": targets.web, "android": targets.android, "ios": targets.ios },
            "catalogue": ryflow_editor::catalog(),
        }))
    }
}
