use crate::{Error, Result};
use serde::{Deserialize, Serialize};
use std::fmt;

/// Une version `1.2.3` ; `1.2` et `1` valent `1.2.0` et `1.0.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct Version {
    /// Le premier nombre.
    pub major: u32,
    /// Le deuxième.
    pub minor: u32,
    /// Le troisième.
    pub patch: u32,
}

impl Version {
    /// Lit une version.
    pub fn parse(text: &str) -> Result<Version> {
        let wrong = || Error::Invalid(format!("« {text} » n'est pas une version : écrivez-la comme 1.0.0"));
        let digits = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
        let mut numbers = [0u32; 3];
        let parts: Vec<&str> = text.split('.').collect();
        if parts.len() > 3 {
            return Err(wrong());
        }
        for (slot, part) in numbers.iter_mut().zip(parts) {
            *slot = part.parse().ok().filter(|_| digits(part)).ok_or_else(wrong)?;
        }
        let [major, minor, patch] = numbers;
        Ok(Version { major, minor, patch })
    }

    /// Cette version de RYFLOW peut-elle ouvrir un projet qui demande
    /// `required` ? Avant la 1.0, chaque deuxième nombre peut tout changer.
    pub fn satisfies(self, required: Version) -> bool {
        let same =
            if self.major == 0 { (self.major, self.minor) == (required.major, required.minor) } else { self.major == required.major };
        same && self >= required
    }
}

impl TryFrom<String> for Version {
    type Error = Error;
    fn try_from(text: String) -> Result<Version> {
        Version::parse(&text)
    }
}

impl From<Version> for String {
    fn from(v: Version) -> String {
        v.to_string()
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}
