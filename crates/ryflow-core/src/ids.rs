use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fmt;

/// L'identité d'une application sur les magasins et les appareils, comme
/// `com.exemple.carnet` : au moins deux parties séparées par des points, en
/// minuscules, chacune commençant par une lettre.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct AppId(String);

impl AppId {
    /// Vérifie et garde un identifiant.
    pub fn new(id: impl Into<String>) -> Result<AppId> {
        let id = id.into();
        let part =
            |p: &str| p.starts_with(|c: char| c.is_ascii_lowercase()) && p.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        if id.len() <= 155 && id.split('.').count() >= 2 && id.split('.').all(part) {
            Ok(AppId(id))
        } else {
            Err(Error::Invalid(format!(
                "« {id} » n'est pas un identifiant d'application : écrivez-le comme com.exemple.carnet, en minuscules et en chiffres"
            )))
        }
    }

    /// L'identifiant en texte.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for AppId {
    type Error = Error;
    fn try_from(id: String) -> Result<AppId> {
        AppId::new(id)
    }
}

impl From<AppId> for String {
    fn from(id: AppId) -> String {
        id.0
    }
}

impl fmt::Display for AppId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Le nom d'un projet neuf, accepté comme nom de dossier partout : des
/// lettres sans accent, des chiffres, `-` et `_`, en commençant par une lettre.
pub fn folder_name(name: &str) -> Result<&str> {
    let ok = name.len() <= 64
        && name.starts_with(|c: char| c.is_ascii_alphabetic())
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    if ok {
        Ok(name)
    } else {
        Err(Error::Invalid(format!(
            "« {name} » ne peut pas nommer un projet : utilisez des lettres sans accent, des chiffres, - et _, comme MonApplication"
        )))
    }
}
