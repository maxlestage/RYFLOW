use crate::{AppId, Dependency, Error, Manifest, Result, folder_name};
use std::fs;
use std::path::{Path, PathBuf};

/// Le nom du fichier qui fait d'un dossier un projet.
pub const MANIFEST_FILE: &str = "project.ryflow";
/// Le dossier de tout ce que RYFLOW produit.
pub const BUILD_FOLDER: &str = "build";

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
        let manifest = match &manifest.theme.from {
            Some(name) => Project::themed(&root, &text, name, &manifest)?,
            None => manifest,
        };
        Ok(Project { root, manifest })
    }

    /// Le même manifeste, avec le thème d'une extension sous celui du projet.
    fn themed(root: &Path, text: &str, name: &str, manifest: &Manifest) -> Result<Manifest> {
        let wrong = |message: String| Error::Manifest { path: PathBuf::from(MANIFEST_FILE), message };
        let Some(Dependency::Path { path }) = manifest.dependencies.get(name) else {
            return Err(wrong(format!("theme.from : le projet n'a pas d'extension `{name}` ; `ryflow add {name}` l'ajoute")));
        };
        let folder = root.join(path);
        let read = |path: PathBuf| -> Result<toml::Table> {
            let text = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
            text.parse().map_err(|e: toml::de::Error| Error::Manifest { path, message: e.to_string() })
        };
        let about = read(folder.join("extension.ryflow"))?;
        let file = about.get("points").and_then(|p| p.get("theme")).and_then(|t| t.as_str()).filter(|f| !f.contains(".."));
        let file = file.ok_or_else(|| wrong(format!("theme.from : l'extension `{name}` n'a pas de thème")))?;
        fn under(base: &mut toml::Table, own: &toml::Table) {
            for (key, value) in own {
                match (base.get_mut(key), value) {
                    (Some(toml::Value::Table(b)), toml::Value::Table(o)) => under(b, o),
                    _ => drop(base.insert(key.clone(), value.clone())),
                }
            }
        }
        let mut theme = read(folder.join(file))?;
        let mut all: toml::Table = text.parse().map_err(|e: toml::de::Error| wrong(e.to_string()))?;
        if let Some(toml::Value::Table(own)) = all.get("theme") {
            under(&mut theme, own);
        }
        all.insert("theme".to_string(), toml::Value::Table(theme));
        Manifest::parse(&toml::to_string(&all).map_err(|e| wrong(e.to_string()))?, Path::new(MANIFEST_FILE))
    }

    /// Crée un projet dans un dossier neuf, `parent/name`. `files` sont ses
    /// fichiers de départ : leur chemin dans le projet et leur texte. Un
    /// dossier qui existe déjà n'est jamais touché.
    pub fn create(parent: &Path, name: &str, files: &[(&str, &str)]) -> Result<Project> {
        let name = folder_name(name)?;
        let manifest = Project::fresh(name)?;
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

    /// Fait un projet d'un dossier qui existe, ou complète celui qui en est
    /// un : seuls les fichiers absents sont écrits. Rend ceux qui l'ont été.
    pub fn init(folder: &Path, files: &[(&str, &str)]) -> Result<(Project, Vec<String>)> {
        let root = fs::canonicalize(folder).map_err(|e| Error::io(folder, e))?;
        let mut written = Vec::new();
        let project = if root.join(MANIFEST_FILE).exists() {
            Project::open(&root)?
        } else {
            let manifest = Project::fresh(root.file_name().and_then(|n| n.to_str()).unwrap_or_default())?;
            let project = Project { root, manifest };
            project.write(MANIFEST_FILE, &project.manifest.to_toml()?)?;
            written.push(MANIFEST_FILE.to_string());
            project
        };
        for (path, text) in files {
            // Un lien symbolique, même cassé, est à l'utilisateur.
            if fs::symlink_metadata(project.root.join(path)).is_err() {
                project.write(path, text)?;
                written.push((*path).to_string());
            }
        }
        Ok((project, written))
    }

    /// Efface ce que RYFLOW a produit : le dossier `build`. Rend s'il existait.
    pub fn clean(&self) -> Result<bool> {
        let build = self.root.join(BUILD_FOLDER);
        match fs::symlink_metadata(&build) {
            Ok(about) if about.is_dir() => fs::remove_dir_all(&build).map(|()| true).map_err(|e| Error::io(&build, e)),
            Ok(_) => Err(Error::Invalid(format!("{} n'est pas un dossier de RYFLOW : je n'y touche pas", build.display()))),
            Err(_) => Ok(false),
        }
    }

    /// Le manifeste d'un projet neuf de ce nom.
    fn fresh(name: &str) -> Result<Manifest> {
        let name = folder_name(name)?;
        let id: String = name.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
        Manifest::new(AppId::new(format!("app.{id}"))?, name)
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
