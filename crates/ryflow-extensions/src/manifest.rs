use ryflow_core::{Error, Result, VERSION, Version};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

/// Le fichier qui fait d'un paquet RYTHME une extension.
pub const EXTENSION_FILE: &str = "extension.ryflow";
/// Le format de ce fichier.
const FORMAT: u32 = 1;

/// Ce qu'une extension ajoute.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    /// Des composants, faits de ceux de RYFLOW.
    Components,
    /// Des réglages de verre.
    Materials,
    /// Des couleurs et une allure.
    Theme,
    /// Un projet de départ.
    Template,
    /// De quoi parler à l'appareil.
    Platform,
    /// Des fichiers de plus dans la version publiée.
    Build,
    /// Un outil de `ryflow run`.
    Tool,
    /// La lecture d'un genre de fichier.
    Import,
    /// Un outil qui reçoit aussi le journal de `ryflow dev`.
    Debug,
}

impl Kind {
    /// Son nom, pour les gens.
    pub fn label(self) -> &'static str {
        match self {
            Kind::Components => "composants",
            Kind::Materials => "verres",
            Kind::Theme => "thème",
            Kind::Template => "modèle",
            Kind::Platform => "appareil",
            Kind::Build => "publication",
            Kind::Tool => "outil",
            Kind::Import => "import",
            Kind::Debug => "diagnostic",
        }
    }
}

/// Où RYFLOW trouve ce qu'elle ajoute, dans son dossier.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Points {
    /// Un fichier TOML, avec ce que contient `[theme]`.
    pub theme: Option<String>,
    /// Un dossier : les fichiers d'un projet neuf.
    pub template: Option<String>,
    /// Le nom de chaque outil, et son fichier dans `src/` ; sa fonction `outil` le lance.
    pub tools: BTreeMap<String, String>,
    /// La fin de chaque genre de fichier, et le fichier de `src/` dont la fonction `importer` le lit.
    pub imports: BTreeMap<String, String>,
    /// Le fichier de `src/` dont la fonction `fichiers` donne ceux à publier.
    pub build: Option<String>,
}

/// Le contenu de `extension.ryflow`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Extension {
    /// Le format du fichier.
    pub format: u32,
    /// Son identifiant, comme `aurore` : le nom qu'elle prend dans un projet.
    pub id: String,
    /// Son nom, pour les gens.
    pub name: String,
    /// Sa version.
    pub version: Version,
    /// La version de RYFLOW dont elle a besoin.
    pub ryflow: Version,
    /// Ce qu'elle fait, en une phrase.
    pub description: String,
    /// Ce qu'elle ajoute.
    pub kinds: Vec<Kind>,
    /// Les permissions dont son code a besoin.
    #[serde(default)]
    pub permissions: Vec<String>,
    /// Les serveurs à qui son code parle.
    #[serde(default)]
    pub servers: Vec<String>,
    /// Les paquets dont elle a besoin, et leur version.
    #[serde(default)]
    pub dependencies: BTreeMap<String, String>,
    /// Où trouver ce qu'elle ajoute.
    #[serde(default)]
    pub points: Points,
}

impl Extension {
    /// Lit et vérifie celui d'un dossier.
    pub fn read(folder: &Path) -> Result<Extension> {
        let path = folder.join(EXTENSION_FILE);
        let text = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
        Extension::parse(&text).map_err(|e| Error::Manifest { path, message: e.to_string() })
    }

    /// Lit et vérifie un texte.
    pub fn parse(text: &str) -> Result<Extension> {
        let wrong = |t: String| Error::Invalid(t);
        let about: Extension = toml::from_str(text).map_err(|e| wrong(e.to_string()))?;
        if about.format != FORMAT {
            return Err(wrong(format!("format {} inconnu : cette version de RYFLOW lit le format {FORMAT}", about.format)));
        }
        let here = Version::parse(VERSION)?;
        if !here.satisfies(about.ryflow) {
            return Err(wrong(format!("elle demande RYFLOW {}, et vous avez la version {here}", about.ryflow)));
        }
        let plain = |t: &str| {
            (2..=40).contains(&t.len())
                && t.starts_with(|c: char| c.is_ascii_lowercase())
                && t.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        };
        if !plain(&about.id) || ["projet", "ryflow"].contains(&about.id.as_str()) {
            return Err(wrong(format!("id : « {} » n'est pas un nom, comme aurore ou mes_cartes", about.id)));
        }
        for (what, text, most) in [("name", &about.name, 60), ("description", &about.description, 200)] {
            if text.trim().is_empty() || text.chars().count() > most || text.chars().any(char::is_control) {
                return Err(wrong(format!("{what} : de 1 à {most} caractères, sur une ligne")));
            }
        }
        if about.kinds.is_empty() {
            return Err(wrong("kinds : dites ce qu'elle ajoute, comme [\"components\"]".to_string()));
        }
        if let Some(p) =
            about.permissions.iter().find(|p| !["camera", "microphone", "location", "notifications", "photos"].contains(&p.as_str()))
        {
            return Err(wrong(format!("permissions : « {p} » n'en est pas une")));
        }
        let points = &about.points;
        for (kind, there) in [
            (Kind::Theme, points.theme.is_some()),
            (Kind::Template, points.template.is_some()),
            (Kind::Build, points.build.is_some()),
            (Kind::Import, !points.imports.is_empty()),
        ] {
            if about.kinds.contains(&kind) != there {
                return Err(wrong(format!("« {} » se dit dans `kinds` et dans [points], ou nulle part", kind.label())));
            }
        }
        if (about.kinds.contains(&Kind::Tool) || about.kinds.contains(&Kind::Debug)) == points.tools.is_empty() {
            return Err(wrong("« outil » se dit dans `kinds` et dans [points.tools], ou nulle part".to_string()));
        }
        let inside = |p: &str| !p.is_empty() && p.split('/').all(|s| !s.is_empty() && !s.starts_with('.')) && !p.contains(['\\', ':']);
        let paths =
            points.theme.iter().chain(&points.template).chain(&points.build).chain(points.tools.values()).chain(points.imports.values());
        if let Some(p) = paths.into_iter().find(|p| !inside(p)) {
            return Err(wrong(format!("[points] : « {p} » sort de l'extension")));
        }
        Ok(about)
    }

    /// Son code peut-il demander cela à l'appareil ?
    pub fn allows(&self, method: &str) -> bool {
        let needed = match method {
            "record" => "microphone",
            "locate" => "location",
            "notify" => "notifications",
            "photo" => "photos",
            _ => return true,
        };
        self.permissions.iter().any(|p| p == needed || (needed == "photos" && p == "camera"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = "format = 1\nid = \"aurore\"\nname = \"Aurore\"\nversion = \"1.0.0\"\nryflow = \"0.1\"\ndescription = \"Un thème.\"\nkinds = [\"theme\"]\n[points]\ntheme = \"theme.toml\"\n";

    #[test]
    fn une_extension_se_lit() {
        assert!(Extension::parse(GOOD).is_ok());
        for (from, to, said) in [
            ("format = 1", "format = 2", "format 2"),
            ("\"aurore\"", "\"Au rore\"", "id"),
            ("\"0.1\"", "\"9.0\"", "demande RYFLOW 9.0.0"),
            ("[\"theme\"]", "[]", "kinds"),
            ("[\"theme\"]", "[\"theme\", \"build\"]", "publication"),
            ("theme.toml", "../theme.toml", "sort de l'extension"),
            ("[points]", "permissions = [\"tout\"]\n[points]", "tout"),
            ("[points]", "secret = 1\n[points]", "secret"),
        ] {
            let error = Extension::parse(&GOOD.replace(from, to)).err().map(|e| e.to_string()).unwrap_or_default();
            assert!(error.contains(said), "{to} : {error}");
        }
    }
}
