use crate::{AppId, Error, Result, Style, VERSION, Version};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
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
    /// Les mises à jour qui ne passent pas par un magasin.
    #[serde(default, skip_serializing_if = "Updates::is_off")]
    pub updates: Updates,
    /// Ses couleurs, ses arrondis et sa police.
    #[serde(default, skip_serializing_if = "is_default")]
    pub theme: Style,
    /// Les paquets RYTHME dont elle se sert, par leur nom.
    #[serde(default)]
    pub dependencies: BTreeMap<String, Dependency>,
    /// Les réglages de compilation.
    #[serde(default)]
    pub build: Build,
}

fn is_default(style: &Style) -> bool {
    *style == Style::default()
}

/// D'où vient un paquet RYTHME.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "un paquet s'écrit { git = \"https://...\", tag = \"v1.0.0\" }, avec commit à la place de tag, ou { path = \"../dossier\" }"
)]
pub enum Dependency {
    /// D'un dépôt git, à une étiquette.
    Tag {
        /// L'adresse du dépôt.
        git: String,
        /// L'étiquette.
        tag: String,
    },
    /// D'un dépôt git, à un commit.
    Commit {
        /// L'adresse du dépôt.
        git: String,
        /// Le commit.
        commit: String,
    },
    /// D'un dossier de cet ordinateur.
    Path {
        /// Son chemin, à partir du projet.
        path: String,
    },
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
    /// Ce qu'elle fait, en une phrase : les moteurs de recherche et les magasins la montrent.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub description: String,
    /// Son adresse sur le Web, comme `https://exemple.fr/carnet/` : celle que l'on partage,
    /// et où les applications iOS et Android trouvent son serveur.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub site: String,
    /// Comment on tient le téléphone. Une tablette tourne toujours.
    #[serde(default, skip_serializing_if = "Orientation::is_any")]
    pub orientation: Orientation,
}

/// Comment une application se tient sur un téléphone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Orientation {
    /// Comme la personne veut.
    #[default]
    Any,
    /// Debout.
    Portrait,
    /// Couché, comme un jeu ou une vidéo.
    Landscape,
}

impl Orientation {
    fn is_any(&self) -> bool {
        *self == Orientation::Any
    }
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
    /// Le visage, le doigt ou le code qui déverrouillent l'appareil.
    pub biometrics: bool,
}

/// Les serveurs à qui l'application parle, en plus du sien. Une demande à un
/// autre serveur est refusée.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Network {
    /// Leurs noms, comme `api.exemple.fr`, toujours en https.
    pub servers: Vec<String>,
}

/// Les mises à jour à distance d'une application iOS ou Android.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Updates {
    /// Le dossier où l'application les cherche, comme `https://exemple.fr/maj/`.
    pub address: String,
    /// La clé publique de celui qui les signe, donnée par `ryflow key`.
    pub key: String,
}

/// Le début de l'adresse d'un serveur de cette machine.
const LOCAL: &str = "http://localhost:";

impl Updates {
    /// L'application ne se met à jour que par son magasin.
    pub fn is_off(&self) -> bool {
        self.address.is_empty()
    }

    fn validate(&self) -> Result<()> {
        if *self == Updates::default() {
            return Ok(());
        }
        if !is_site(&self.address) && !is_here(&self.address) {
            return Err(Error::Invalid(format!(
                "updates.address : « {} » n'est pas l'adresse d'un dossier, comme https://exemple.fr/maj/, avec la barre de fin",
                self.address
            )));
        }
        // Une clé P-256, dans son enveloppe : son début est toujours le même.
        let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
        if self.key.len() != 182 || !self.key.starts_with("3059301306072a8648ce3d0201") || !self.key.bytes().all(hex) {
            return Err(Error::Invalid("updates.key : la clé des mises à jour est celle que montre `ryflow key FICHIER`".to_string()));
        }
        Ok(())
    }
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
    Development,
    /// Pour chercher une erreur.
    Debug,
    /// Pour publier.
    #[default]
    Release,
    /// Pour publier, optimisé.
    ReleaseOptimized,
    /// Pour publier, le plus petit possible.
    ReleaseSmall,
    /// Pour publier, le plus rapide possible.
    ReleasePerformance,
}

impl Profile {
    /// Tous, par leur nom.
    pub const ALL: [(&'static str, Profile); 6] = [
        ("development", Profile::Development),
        ("debug", Profile::Debug),
        ("release", Profile::Release),
        ("release-optimized", Profile::ReleaseOptimized),
        ("release-small", Profile::ReleaseSmall),
        ("release-performance", Profile::ReleasePerformance),
    ];

    /// Celui qui porte ce nom.
    pub fn named(name: &str) -> Result<Profile> {
        let found = Profile::ALL.into_iter().find(|(n, _)| *n == name).map(|(_, p)| p);
        found.ok_or_else(|| {
            let names: Vec<&str> = Profile::ALL.iter().map(|(n, _)| *n).collect();
            Error::Invalid(format!("« {name} » n'est pas un profil : {}", names.join(", ")))
        })
    }

    /// Pour publier : sans les commentaires du code.
    pub fn is_release(self) -> bool {
        !matches!(self, Profile::Development | Profile::Debug)
    }

    /// L'application se garde-t-elle sur l'appareil ?
    pub fn is_offline(self) -> bool {
        self.is_release() && self != Profile::ReleaseSmall
    }
}

impl Manifest {
    /// L'application parle-t-elle à un serveur de cette machine ? C'est bon pour l'essayer, pas pour la publier.
    pub fn is_trial(&self) -> bool {
        is_here(&self.app.site) || is_here(&self.updates.address)
    }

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
                description: String::new(),
                site: String::new(),
                orientation: Orientation::Any,
            },
            // Une application neuve vise le téléphone : iPhone, Android, et le Web.
            targets: Targets { web: true, ios: true, android: true },
            permissions: Permissions::default(),
            network: Network::default(),
            updates: Updates::default(),
            theme: Style::default(),
            dependencies: BTreeMap::new(),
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
        if self.app.description.chars().count() > 300 || self.app.description.chars().any(char::is_control) {
            return Err(Error::Invalid("app.description a 300 caractères au plus, sur une ligne".to_string()));
        }
        if !self.app.site.is_empty() && !is_site(&self.app.site) && !is_here(&self.app.site) {
            return Err(Error::Invalid(format!(
                "app.site : « {} » n'est pas l'adresse d'un dossier, comme https://exemple.fr/carnet/, avec la barre de fin",
                self.app.site
            )));
        }
        self.updates.validate()?;
        if let Some(wrong) = self.network.servers.iter().find(|s| !is_server(s)) {
            return Err(Error::Invalid(format!("network.servers : « {wrong} » n'est pas le nom d'un serveur, comme api.exemple.fr")));
        }
        if self.theme.radius.is_some_and(|r| r > 32) {
            return Err(Error::Invalid("theme.radius va de 0 à 32".to_string()));
        }
        if self.theme.text.is_some_and(|n| !(80..=130).contains(&n)) {
            return Err(Error::Invalid("theme.text va de 80 à 130, en pour cent".to_string()));
        }
        if self.theme.spacing.is_some_and(|n| !(50..=200).contains(&n)) {
            return Err(Error::Invalid("theme.spacing va de 50 à 200, en pour cent".to_string()));
        }
        // Ces noms vont dans les styles de la page.
        let plain = |name: &str| {
            (1..=24).contains(&name.len())
                && name.starts_with(|c: char| c.is_ascii_lowercase())
                && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        };
        if let Some(wrong) = self.theme.accents.keys().find(|name| !plain(name)) {
            return Err(Error::Invalid(format!(
                "theme.accents : « {wrong} » n'est pas un nom de couleur : des lettres minuscules sans accent, des chiffres et des tirets, 24 au plus"
            )));
        }
        if self.theme.accents.len() > 12 {
            return Err(Error::Invalid("theme.accents : 12 couleurs au plus".to_string()));
        }
        for (name, from) in &self.dependencies {
            check_dependency(name, from).map_err(|m| Error::Invalid(format!("dependencies.{name} : {m}")))?;
        }
        if self.targets == (Targets { web: false, ios: false, android: false }) {
            return Err(Error::Invalid("targets : choisissez au moins une plateforme".to_string()));
        }
        Ok(())
    }

    /// La partie `[dependencies]` seule, telle que RYTHME la lit : un paquet
    /// par ligne. Les valeurs, vérifiées, n'ont ni guillemet ni `\\`.
    pub fn dependencies_toml(&self) -> String {
        let mut text = "[dependencies]\n".to_string();
        for (name, from) in &self.dependencies {
            text.push_str(&match from {
                Dependency::Tag { git, tag } => format!("{name} = {{ git = \"{git}\", tag = \"{tag}\" }}\n"),
                Dependency::Commit { git, commit } => format!("{name} = {{ git = \"{git}\", commit = \"{commit}\" }}\n"),
                Dependency::Path { path } => format!("{name} = {{ path = \"{path}\" }}\n"),
            });
        }
        text
    }

    /// Le manifeste en TOML.
    pub fn to_toml(&self) -> Result<String> {
        toml::to_string(self).map_err(|e| Error::Invalid(e.to_string()))
    }
}

/// L'adresse d'un serveur de cette machine, comme `http://localhost:4000/`.
fn is_here(address: &str) -> bool {
    address.strip_prefix(LOCAL).and_then(|rest| rest.strip_suffix('/')).is_some_and(|port| port.parse::<u16>().is_ok())
}

/// L'adresse d'un dossier en https : un serveur, puis un chemin simple qui finit par `/`.
fn is_site(address: &str) -> bool {
    let path = |b: u8| b.is_ascii_alphanumeric() || b"-._~/".contains(&b);
    address.strip_prefix("https://").and_then(|rest| rest.split_once('/')).is_some_and(|(server, rest)| {
        is_server(server) && address.ends_with('/') && address.len() <= 300 && rest.bytes().all(path) && !rest.contains("..")
    })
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

/// Un paquet qui se nomme et se trouve : rien qui ressemble à une option ou à
/// un fichier caché de git.
fn check_dependency(name: &str, from: &Dependency) -> std::result::Result<(), String> {
    let start = name.starts_with(|c: char| c.is_ascii_lowercase());
    if !start || !name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_') {
        return Err("un nom de paquet a des minuscules, des chiffres et des _, comme mes_outils".to_string());
    }
    if ["projet", "ryflow"].contains(&name) {
        return Err("ce nom est pris par RYFLOW".to_string());
    }
    let plain = |t: &str| !t.is_empty() && t.len() <= 500 && !t.chars().any(|c| c.is_control() || c == '\\' || c == '"');
    let (git, version) = match from {
        Dependency::Path { path } => return if plain(path) { Ok(()) } else { Err("path n'est pas un dossier".to_string()) },
        Dependency::Tag { git, tag } => {
            let good = tag.starts_with(|c: char| c.is_ascii_alphanumeric())
                && tag.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b));
            (git, if good { Ok(()) } else { Err(format!("« {tag} » n'est pas une étiquette, comme v1.0.0")) })
        }
        Dependency::Commit { git, commit } => {
            let good = commit.len() == 40 && commit.bytes().all(|b| b.is_ascii_hexdigit());
            (git, if good { Ok(()) } else { Err("commit attend les 40 lettres et chiffres d'un commit".to_string()) })
        }
    };
    let rest = git.strip_prefix("https://").unwrap_or_default();
    if !plain(git) || git.contains(char::is_whitespace) || !rest.starts_with(|c: char| c.is_ascii_alphanumeric()) || rest.contains('@') {
        return Err("git attend une adresse en https://, sans mot de passe".to_string());
    }
    version
}

/// Change une ligne d'un fichier TOML écrit à la main : `key` dans `section`, sans toucher
/// au reste, ni aux commentaires. `value` est du TOML ; rien l'enlève.
pub fn set_line(text: &str, section: &str, key: &str, value: Option<&str>) -> String {
    let header = format!("[{section}]");
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let start = lines.iter().position(|l| l.split('#').next().unwrap_or_default().trim() == header);
    let mine = |l: &str| l.trim_start().strip_prefix(key).is_some_and(|rest| rest.trim_start().starts_with('='));
    match start {
        Some(start) => {
            let end = lines.iter().skip(start + 1).position(|l| l.trim_start().starts_with('[')).map_or(lines.len(), |n| start + 1 + n);
            let at = (start + 1..end).find(|i| lines.get(*i).is_some_and(|l| mine(l)));
            match (at, value) {
                (Some(at), Some(value)) => lines[at] = format!("{key} = {value}"),
                (Some(at), None) => drop(lines.remove(at)),
                (None, Some(value)) => lines.insert(start + 1, format!("{key} = {value}")),
                (None, None) => {}
            }
        }
        None => {
            if let Some(value) = value {
                lines.extend([String::new(), header, format!("{key} = {value}")]);
            }
        }
    }
    lines.join("\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::set_line;

    #[test]
    fn une_ligne_change_seule() {
        let text = "# Mon projet\n[app]\nname = \"A\"  # le nom\n\n[theme]\nradius = 8\n[theme.light]\nradius = 1\n";
        assert_eq!(set_line(text, "theme", "radius", Some("12")), text.replacen("radius = 8", "radius = 12", 1));
        assert_eq!(set_line(text, "theme", "radius", None), text.replacen("radius = 8\n", "", 1));
        assert_eq!(set_line(text, "theme", "font", Some("\"mono\"")), text.replacen("[theme]\n", "[theme]\nfont = \"mono\"\n", 1));
        assert_eq!(set_line(text, "theme.dark", "text", Some("\"#fff\"")), format!("{text}\n[theme.dark]\ntext = \"#fff\"\n"));
        assert_eq!(set_line(text, "build", "profile", None), text);
    }
}
