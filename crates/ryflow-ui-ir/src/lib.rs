//! L'UI IR : la représentation d'une interface que partagent le code RYTHME,
//! l'éditeur visuel et le rendu.
//!
//! Un écran est un arbre de [`Node`]. [`Document::from_json`] le lit et le
//! vérifie contre le catalogue ([`Kind::spec`]) ; [`Document::to_rythme`] en
//! réécrit le code RYTHME, qui redonne le même arbre.

mod advice;
mod catalog;
mod check;
mod node;
mod rythme;

pub use catalog::{ANIMATIONS, COMMON, EventSpec, ICONS, Kind, KindSpec, PropSpec, Shape};
pub use check::{MAX_DEPTH, MAX_NODES, Problem, is_address, is_name, is_picture, is_sound};
pub use node::{Action, Document, Node, Value};
