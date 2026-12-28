use std::fmt;
use std::path::{Path, PathBuf};

/// Le résultat d'une opération de RYFLOW.
pub type Result<T> = std::result::Result<T, Error>;

/// Ce qui peut empêcher RYFLOW de continuer. Chaque message dit quoi faire.
#[derive(Debug)]
pub enum Error {
    /// Un fichier ou un dossier n'a pas pu être lu ou écrit.
    Io {
        /// Le fichier ou le dossier.
        path: PathBuf,
        /// Ce que dit le système.
        source: std::io::Error,
    },
    /// `project.ryflow` n'est pas valide.
    Manifest {
        /// Le fichier.
        path: PathBuf,
        /// Ce qui ne va pas, et où.
        message: String,
    },
    /// Aucun projet dans ce dossier ni au-dessus.
    NoProject(PathBuf),
    /// Une valeur donnée n'est pas acceptée.
    Invalid(String),
    /// Un outil manque ou a échoué (`rythme`, `facile`...).
    Tool {
        /// Le nom de l'outil.
        name: String,
        /// Ce qui s'est passé.
        message: String,
    },
    /// Le programme de l'utilisateur a des erreurs, déjà écrites pour lui.
    Program(String),
}

impl Error {
    /// Une erreur de lecture ou d'écriture, avec son fichier.
    pub fn io(path: impl AsRef<Path>, source: std::io::Error) -> Error {
        Error::Io { path: path.as_ref().to_path_buf(), source }
    }

    /// Une erreur d'outil.
    pub fn tool(name: impl Into<String>, message: impl Into<String>) -> Error {
        Error::Tool { name: name.into(), message: message.into() }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io { path, source } => write!(f, "{} : {source}", path.display()),
            Error::Manifest { path, message } => write!(f, "{} : {}", path.display(), message.trim_end()),
            Error::NoProject(path) => {
                write!(f, "aucun projet RYFLOW dans {} ni au-dessus : créez-en un avec `ryflow new MonApplication`", path.display())
            }
            Error::Invalid(message) | Error::Program(message) => f.write_str(message),
            Error::Tool { name, message } => write!(f, "{name} : {message}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
