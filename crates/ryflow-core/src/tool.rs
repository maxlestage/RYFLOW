use crate::{Error, Result};
use std::io::{ErrorKind, Read};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// Un programme dont RYFLOW se sert sans le remplacer : `rythme`, `facile`...
#[derive(Debug, Clone, Copy)]
pub struct Tool {
    /// Le nom de sa commande.
    pub name: &'static str,
    /// La variable d'environnement qui donne un autre chemin.
    pub variable: &'static str,
    /// Comment l'obtenir.
    pub install: &'static str,
}

/// RYTHME, le langage.
pub const RYTHME: Tool =
    Tool { name: "rythme", variable: "RYFLOW_RYTHME", install: "installez RYTHME : https://maxlestage.github.io/Rythme/" };
/// FACILE, le framework.
pub const FACILE: Tool =
    Tool { name: "facile", variable: "RYFLOW_FACILE", install: "installez FACILE : https://maxlestage.github.io/Facile/" };

/// Ce qu'un programme a écrit, et s'il a réussi.
#[derive(Debug, Clone)]
pub struct Output {
    /// A-t-il réussi ?
    pub ok: bool,
    /// Sa sortie.
    pub stdout: String,
    /// Ses messages.
    pub stderr: String,
}

impl Tool {
    /// La commande, à compléter.
    pub fn command(&self) -> Command {
        Command::new(std::env::var_os(self.variable).filter(|v| !v.is_empty()).unwrap_or_else(|| self.name.into()))
    }

    /// Lance une commande, avec un message utile quand le programme manque.
    pub fn spawn(&self, command: &mut Command) -> Result<Child> {
        command.spawn().map_err(|e| match e.kind() {
            ErrorKind::NotFound => Error::tool(self.name, format!("introuvable ; {}", self.install)),
            _ => Error::tool(self.name, e.to_string()),
        })
    }

    /// Lance le programme dans `folder` et attend sa fin, au plus `limit`.
    pub fn run(&self, folder: &Path, arguments: &[&str], limit: Duration) -> Result<Output> {
        let mut command = self.command();
        command.args(arguments).current_dir(folder).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = self.spawn(&mut command)?;
        // Lues en même temps que le programme tourne : un tube plein l'arrêterait.
        let stdout = child.stdout.take().map(read);
        let stderr = child.stderr.take().map(read);
        let end = Instant::now() + limit;
        let status = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status,
                Ok(None) if Instant::now() < end => thread::sleep(Duration::from_millis(5)),
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Err(Error::tool(self.name, format!("arrêté : pas fini après {} secondes", limit.as_secs())));
                }
                Err(e) => return Err(Error::tool(self.name, e.to_string())),
            }
        };
        let text = |t: Option<thread::JoinHandle<String>>| t.and_then(|t| t.join().ok()).unwrap_or_default();
        Ok(Output { ok: status.success(), stdout: text(stdout), stderr: text(stderr) })
    }

    /// Sa version, telle qu'il l'écrit.
    pub fn version(&self) -> Result<String> {
        let output = self.run(Path::new("."), &["--version"], Duration::from_secs(10))?;
        if output.ok { Ok(output.stdout.trim().to_string()) } else { Err(Error::tool(self.name, output.stderr.trim().to_string())) }
    }
}

fn read(mut from: impl Read + Send + 'static) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = from.read_to_end(&mut bytes);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}
