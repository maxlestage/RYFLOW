use crate::{AppId, Error, Result, VERSION, Version};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// Le numéro du format de `project.ryflow` que cette version sait lire.
pub const MANIFEST_FORMAT: u32 = 1;

/// Le contenu de `project.ryflow`, écrit en TOML. Un champ inconnu est une
/// erreur : une faute de frappe ne passe jamais inaperçue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Le numéro du format du fichier.
    pub format: u32,
    /// La version de RYFLOW dont le projet a besoin.
    pub ryflow: Version,
    /// L'application.
    pub app: App,
    /// Les plateformes visées.
    #[serde(default)]
    pub targets: Targets,
    /// Ce que l'application demandera à l'appareil.
    #[serde(default)]
    pub permissions: Permissions,
    /// Les serveurs à qui l'application parle.
    #[serde(default)]
    pub network: Network,
    /// Les réglages de compilation.
    #[serde(default)]
    pub build: Build,
}

/// L'identité de l'application.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct App {
    /// Son identifiant, comme `com.exemple.carnet`.
    pub id: AppId,
    /// Le nom que voient les gens.
    pub name: String,
    /// Sa version.
    pub version: Version,
    /// La langue de ses textes, comme `fr` ou `pt-BR`.
    #[serde(default = "default_language")]
    pub language: String,
    /// Son thème de départ.
    #[serde(default)]
    pub theme: Theme,
}

fn default_language() -> String {
    "fr".to_string()
}

/// Le thème d'une application.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Celui de l'appareil.
    #[default]
    System,
    /// Clair.
    Light,
    /// Sombre.
    Dark,
}

/// Les plateformes visées.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Targets {
    /// Le Web.
    pub web: bool,
    /// iPhone et iPad.
    pub ios: bool,
    /// Android.
    pub android: bool,
}

impl Default for Targets {
    fn default() -> Targets {
        Targets { web: true, ios: false, android: false }
    }
}

/// Les permissions déclarées. Aucune n'est donnée d'office : la plateforme
/// demandera toujours à la personne.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Permissions {
    /// L'appareil photo.
    pub camera: bool,
    /// Le microphone.
    pub microphone: bool,
    /// La position.
    pub location: bool,
    /// Les notifications.
    pub notifications: bool,
    /// Les photos.
    pub photos: bool,
}

/// Les serveurs à qui l'application parle, en plus du sien. Une demande à un
/// autre serveur est refusée.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Network {
    /// Leurs noms, comme `api.exemple.fr`, toujours en https.
    pub servers: Vec<String>,
}

/// Les réglages de compilation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Build {
    /// Le profil utilisé quand la commande n'en donne pas.
    pub profile: Profile,
}

/// Un profil de compilation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Profile {
    /// Pour travailler : tout de suite, avec les aides.
    #[default]
    Development,
    /// Pour chercher une erreur.
    Debug,
    /// Pour publier.
    Release,
    /// Pour publier, optimisé.
    ReleaseOptimized,
    /// Pour publier, le plus petit possible.
    ReleaseSmall,
    /// Pour publier, le plus rapide possible.
    ReleasePerformance,
}

impl Manifest {
    /// Le manifeste d'une application neuve.
    pub fn new(id: AppId, name: impl Into<String>) -> Result<Manifest> {
        Ok(Manifest {
            format: MANIFEST_FORMAT,
            ryflow: Version::parse(VERSION)?,
            app: App {
                id,
                name: name.into(),
                version: Version { major: 0, minor: 1, patch: 0 },
                language: default_language(),
                theme: Theme::default(),
            },
            targets: Targets::default(),
            permissions: Permissions::default(),
            network: Network::default(),
            build: Build::default(),
        })
    }

    /// Lit et vérifie un manifeste ; `path` sert aux messages.
    pub fn parse(text: &str, path: &Path) -> Result<Manifest> {
        let wrong = |message: String| Error::Manifest { path: path.to_path_buf(), message };
        // Le format d'abord : un fichier plus récent a des champs inconnus ici.
        #[derive(Deserialize)]
        struct Format {
            format: u32,
        }
        let Format { format } = toml::from_str(text).map_err(|e| wrong(e.to_string()))?;
        if format != MANIFEST_FORMAT {
            return Err(wrong(format!("format {format} inconnu : cette version de RYFLOW lit le format {MANIFEST_FORMAT}")));
        }
        let manifest: Manifest = toml::from_str(text).map_err(|e| wrong(e.to_string()))?;
        manifest.validate().map_err(|e| wrong(e.to_string()))?;
        Ok(manifest)
    }

    fn validate(&self) -> Result<()> {
        let here = Version::parse(VERSION)?;
        if !here.satisfies(self.ryflow) {
            return Err(Error::Invalid(format!("ce projet demande RYFLOW {}, et vous avez la version {here}", self.ryflow)));
        }
        if self.app.name.trim().is_empty() || self.app.name.chars().count() > 80 || self.app.name.chars().any(char::is_control) {
            return Err(Error::Invalid("app.name doit avoir de 1 à 80 caractères, sur une ligne".to_string()));
        }
        let mut parts = self.app.language.split('-');
        let first = parts.next().unwrap_or_default();
        let language = (2..=3).contains(&first.len()) && first.bytes().all(|b| b.is_ascii_lowercase());
        if !language || !parts.all(|p| (2..=8).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric())) {
            return Err(Error::Invalid(format!("app.language : « {} » n'est pas un code de langue, comme fr ou pt-BR", self.app.language)));
        }
        if let Some(wrong) = self.network.servers.iter().find(|s| !is_server(s)) {
            return Err(Error::Invalid(format!("network.servers : « {wrong} » n'est pas le nom d'un serveur, comme api.exemple.fr")));
        }
        if self.targets == (Targets { web: false, ios: false, android: false }) {
            return Err(Error::Invalid("targets : choisissez au moins une plateforme".to_string()));
        }
        Ok(())
    }

    /// Le manifeste en TOML.
    pub fn to_toml(&self) -> Result<String> {
        toml::to_string(self).map_err(|e| Error::Invalid(e.to_string()))
    }
}

/// Un nom de serveur : des lettres minuscules, des chiffres et des tirets, entre des points.
fn is_server(name: &str) -> bool {
    let part = |p: &str| {
        (1..=63).contains(&p.len())
            && p.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            && !p.starts_with('-')
            && !p.ends_with('-')
    };
    name.len() <= 253 && name.contains('.') && name.split('.').all(part)
}
