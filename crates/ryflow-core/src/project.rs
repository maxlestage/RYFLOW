use crate::{AppId, Error, Manifest, Result, folder_name};
use std::fs;
use std::path::{Path, PathBuf};

/// Le nom du fichier qui fait d'un dossier un projet.
pub const MANIFEST_FILE: &str = "project.ryflow";

/// Un projet ouvert : son dossier et son manifeste.
#[derive(Debug, Clone)]
pub struct Project {
    root: PathBuf,
    /// Le contenu de `project.ryflow`.
    pub manifest: Manifest,
}

impl Project {
    /// Ouvre le projet de ce dossier, ou du premier dossier au-dessus qui en est un.
    pub fn open(start: &Path) -> Result<Project> {
        let start = fs::canonicalize(start).map_err(|e| Error::io(start, e))?;
        let root =
            start.ancestors().find(|d| d.join(MANIFEST_FILE).is_file()).ok_or_else(|| Error::NoProject(start.clone()))?.to_path_buf();
        let path = root.join(MANIFEST_FILE);
        let text = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
        let manifest = Manifest::parse(&text, Path::new(MANIFEST_FILE))?;
        Ok(Project { root, manifest })
    }

    /// Crée un projet dans un dossier neuf, `parent/name`. `files` sont ses
    /// fichiers de départ : leur chemin dans le projet et leur texte. Un
    /// dossier qui existe déjà n'est jamais touché.
    pub fn create(parent: &Path, name: &str, files: &[(&str, &str)]) -> Result<Project> {
        let name = folder_name(name)?;
        let id: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        let manifest = Manifest::new(AppId::new(format!("app.{id}"))?, name)?;
        let root = parent.join(name);
        fs::create_dir(&root).map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => Error::Invalid(format!("{} existe déjà : choisissez un autre nom", root.display())),
            _ => Error::io(&root, e),
        })?;
        let project = Project { root, manifest };
        project.write(MANIFEST_FILE, &project.manifest.to_toml()?)?;
        for (path, text) in files {
            project.write(path, text)?;
        }
        Ok(project)
    }

    /// Le dossier du projet.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Écrit un fichier du projet, avec ses dossiers.
    pub fn write(&self, path: impl AsRef<Path>, text: &str) -> Result<PathBuf> {
        let path = self.root.join(path);
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder).map_err(|e| Error::io(folder, e))?;
        }
        fs::write(&path, text).map_err(|e| Error::io(&path, e))?;
        Ok(path)
    }
}
