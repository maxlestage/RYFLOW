//! Le noyau de RYFLOW : les erreurs, les identifiants et le modèle de projet.
//!
//! Cette crate ne connaît ni RYTHME, ni FACILE, ni aucune plateforme : elle
//! dit ce qu'est un projet, et le lit, le vérifie et le crée sur le disque.

mod error;
mod ids;
mod manifest;
mod project;
mod style;
mod tool;
mod version;

pub use error::{Error, Result};
pub use ids::{AppId, folder_name};
pub use manifest::{
    App, Build, Dependency, MANIFEST_FORMAT, Manifest, Network, Orientation, Permissions, Profile, Targets, Theme, Updates, set_line,
};
pub use project::{BUILD_FOLDER, MANIFEST_FILE, Project};
pub use style::{Backdrop, Color, Colors, DARK, Font, LIGHT, Material, Palette, Shadow, Style};
pub use tool::{FACILE, Output, RYTHME, Tool};
pub use version::Version;

/// La version de RYFLOW.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
