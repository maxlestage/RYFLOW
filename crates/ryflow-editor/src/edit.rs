use crate::parse::{Call, calls};
use crate::{constructor, parameters, starter};
use ryflow_core::{Error, Result};
use ryflow_ui_ir::{COMMON, Shape, Value};
use serde::Deserialize;
use std::ops::Range;

/// De quel côté d'un composant.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    /// Devant lui.
    Before,
    /// Derrière lui.
    After,
    /// Dans lui, à la fin.
    Inside,
}

/// Un endroit de l'écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Place {
    /// Le composant, par son rang.
    pub target: usize,
    /// De quel côté.
    pub side: Side,
}

/// Un changement. Un composant se désigne par son rang dans le fichier.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(tag = "do", rename_all = "kebab-case")]
pub enum Edit {
    /// Règle une propriété ; `value` est du code RYTHME, ou rien pour l'enlever.
    Set {
        /// Le composant.
        target: usize,
        /// La propriété.
        prop: String,
        /// Sa valeur, en RYTHME.
        value: Option<String>,
    },
    /// Règle une propriété qui est un texte.
    Text {
        /// Le composant.
        target: usize,
        /// La propriété.
        prop: String,
        /// Le texte lui-même.
        value: String,
    },
    /// Ajoute un composant neuf.
    Insert {
        /// Son genre.
        kind: String,
        /// Où.
        at: Place,
    },
    /// Déplace un composant.
    Move {
        /// Le composant.
        target: usize,
        /// Où.
        at: Place,
    },
    /// Retire un composant.
    Remove {
        /// Le composant.
        target: usize,
    },
    /// Le copie, juste derrière lui.
    Duplicate {
        /// Le composant.
        target: usize,
    },
    /// Le met dans une carte de verre.
    Wrap {
        /// Le composant.
        target: usize,
    },
}

fn wrong(text: &str) -> Error {
    Error::Invalid(text.to_string())
}

/// Remplace une partie du code.
fn splice(source: &str, range: Range<usize>, with: &str) -> String {
    format!("{}{with}{}", &source[..range.start], &source[range.end..])
}

/// Le code changé.
pub fn apply(source: &str, edit: &Edit) -> Result<String> {
    let all = calls(source);
    let find = |i: usize| all.get(i).ok_or_else(|| wrong("ce composant n'est plus là : l'aperçu est en retard d'un changement"));
    match edit {
        Edit::Set { target, prop, value } => set(source, find(*target)?, prop, value.as_deref()),
        Edit::Text { target, prop, value } => set(source, find(*target)?, prop, Some(&Value::from(value.as_str()).to_rythme())),
        Edit::Insert { kind, at } => {
            let kind = constructor(kind).ok_or_else(|| wrong("ce composant n'existe pas"))?;
            insert(source, &all, *at, starter(kind))
        }
        Edit::Move { target, at } => shift(source, &all, *target, *at),
        Edit::Remove { target } => {
            let call = find(*target)?;
            if !call.movable {
                return Err(wrong("ce composant est écrit par du code : retirez-le dans le code"));
            }
            Ok(splice(source, around(source, &call.whole), ""))
        }
        Edit::Duplicate { target } => {
            let call = find(*target)?;
            insert(source, &all, Place { target: *target, side: Side::After }, &source[call.whole.clone()])
        }
        Edit::Wrap { target } => {
            let whole = find(*target)?.whole.clone();
            let inside = format!("ui.glass_card({{material: \"liquid\" padding: 16}} [{}])", &source[whole.clone()]);
            Ok(splice(source, whole, &inside))
        }
    }
}

/// Le composant, avec l'espace qui le sépare du précédent.
fn around(source: &str, whole: &Range<usize>) -> Range<usize> {
    let before = source[..whole.start].trim_end_matches([' ', '\t', '\n']);
    // Une ligne de commentaire au-dessus finit par un retour à la ligne, à garder.
    let comment = before.rsplit('\n').next().is_some_and(|l| l.contains('#'));
    if comment { whole.clone() } else { before.len()..whole.end }
}

/// Les espaces qui commencent la ligne de cet octet.
fn indent(source: &str, at: usize) -> &str {
    let line = &source[source[..at].rfind('\n').map_or(0, |n| n + 1)..];
    &line[..line.len() - line.trim_start_matches(' ').len()]
}

fn insert(source: &str, all: &[Call], at: Place, code: &str) -> Result<String> {
    let target = all.get(at.target).ok_or_else(|| wrong("cet endroit n'est plus là"))?;
    match at.side {
        Side::Inside => {
            let list =
                target.children.as_ref().ok_or_else(|| wrong("ce composant ne contient rien, ou son contenu est écrit par du code"))?;
            let end = list.end - 1;
            let trimmed = source[..end].trim_end().len();
            let gap = if source[..trimmed].ends_with('[') { String::new() } else { format!("\n{}  ", indent(source, list.end - 1)) };
            Ok(splice(source, trimmed..trimmed, &format!("{gap}{code}")))
        }
        _ if !target.movable => Err(wrong("cet endroit est écrit par du code : ajoutez-y le composant dans le code")),
        Side::Before => {
            Ok(splice(source, target.whole.start..target.whole.start, &format!("{code}\n{}", indent(source, target.whole.start))))
        }
        Side::After => Ok(splice(source, target.whole.end..target.whole.end, &format!("\n{}{code}", indent(source, target.whole.start)))),
    }
}

fn shift(source: &str, all: &[Call], target: usize, at: Place) -> Result<String> {
    let call = all.get(target).ok_or_else(|| wrong("ce composant n'est plus là"))?;
    let place = all.get(at.target).ok_or_else(|| wrong("cet endroit n'est plus là"))?;
    if !call.movable {
        return Err(wrong("ce composant est écrit par du code : déplacez-le dans le code"));
    }
    if at.target == target {
        return Ok(source.to_string());
    }
    if call.whole.start <= place.whole.start && place.whole.end <= call.whole.end {
        return Err(wrong("un composant ne va pas dans lui-même"));
    }
    let code = source[call.whole.clone()].to_string();
    // D'abord ajouter, puis retirer : ce qui vient après l'ajout a glissé d'autant.
    let added = insert(source, all, at, &code)?;
    let grown = added.len() - source.len();
    let after = match at.side {
        Side::Before => place.whole.start <= call.whole.start,
        Side::After => place.whole.end <= call.whole.start,
        Side::Inside => place.children.as_ref().is_some_and(|l| l.end <= call.whole.start),
    };
    let old = if after { call.whole.start + grown..call.whole.end + grown } else { call.whole.clone() };
    Ok(splice(&added, around(&added, &old), ""))
}

fn set(source: &str, call: &Call, prop: &str, value: Option<&str>) -> Result<String> {
    if let Some(value) = value {
        whole(value)?;
    }
    if let Some(event) = prop.strip_prefix("on_") {
        let known = constructor(&call.kind).is_some_and(|k| k.spec().events.contains(&event));
        return if known { pipe(source, call, prop, value) } else { Err(wrong("ce composant n'a pas cet événement")) };
    }
    if prop == "named" {
        return pipe(source, call, prop, value);
    }
    let kind = constructor(&call.kind).ok_or_else(|| wrong("composant inconnu"))?;
    let spec = kind.spec();
    let known = spec.props.iter().chain(COMMON).find(|p| p.name == prop).ok_or_else(|| wrong("ce composant n'a pas cette propriété"))?;
    if known.after {
        // `|> ui.compact()` : vrai sans rien dire.
        let value =
            if known.shape == Shape::Bool { value.filter(|v| *v != "false").map(|v| if v == "true" { "" } else { v }) } else { value };
        return pipe(source, call, prop, value);
    }
    if value.is_none() && known.required {
        return Err(wrong("cette propriété ne peut pas manquer"));
    }
    if let Some(argument) = call.arguments.iter().find(|a| a.prop == prop) {
        return Ok(match value {
            Some(value) => splice(source, argument.range.clone(), value),
            // Dans l'enregistrement, le nom s'en va avec sa valeur.
            None if call.options.as_ref().is_some_and(|o| o.contains(&argument.range.start)) => {
                let before = &source[..argument.range.start];
                let name = before.rfind(prop).unwrap_or(argument.range.start);
                let from = source[..name].trim_end().len();
                let from = if source[..from].ends_with('{') { from } else { name.min(from) };
                splice(source, from..argument.range.end, "")
            }
            None => splice(source, source[..argument.range.start].trim_end().len()..argument.range.end, ""),
        });
    }
    let Some(value) = value else { return Ok(source.to_string()) };
    if let Some(options) = &call.options {
        let end = options.end - 1;
        let gap = if source[options.start + 1..end].trim().is_empty() { "" } else { " " };
        return Ok(splice(source, end..end, &format!("{gap}{prop}: {value}")));
    }
    // Un argument de plus, si ceux d'avant sont là.
    let names = parameters(kind);
    let rank = names.iter().position(|n| *n == prop);
    if rank.is_some_and(|r| r == call.arguments.len() && !names[..r].contains(&"*")) {
        let end = call.range.end - 1;
        return Ok(splice(source, end..end, &format!(" {value}")));
    }
    Err(wrong("ce réglage est écrit par du code : changez-le dans le code"))
}

/// Règle `|> ui.nom(valeur)`, l'ajoute ou l'enlève.
fn pipe(source: &str, call: &Call, name: &str, value: Option<&str>) -> Result<String> {
    match (call.rest.iter().find(|r| r.name == name), value) {
        (Some(rest), Some(value)) => Ok(splice(source, rest.inside.clone(), value)),
        (Some(rest), None) => Ok(splice(source, rest.range.clone(), "")),
        (None, Some(value)) => Ok(splice(source, call.whole.end..call.whole.end, &format!(" |> ui.{name}({value})"))),
        (None, None) => Ok(source.to_string()),
    }
}

/// Un morceau de code qui se tient : tout ce qu'il ouvre, il le ferme.
fn whole(code: &str) -> Result<()> {
    let mut open = Vec::new();
    let (mut text, mut escaped) = (false, false);
    for c in code.chars() {
        if text {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => text = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => text = true,
            '(' => open.push(')'),
            '[' => open.push(']'),
            '{' => open.push('}'),
            ')' | ']' | '}' if open.pop() != Some(c) => return Err(wrong("cette valeur ferme ce qu'elle n'a pas ouvert")),
            '#' | '\n' => return Err(wrong("une valeur tient sur une ligne, sans commentaire")),
            _ => {}
        }
    }
    if text || !open.is_empty() || code.len() > 20_000 { Err(wrong("cette valeur n'est pas finie")) } else { Ok(()) }
}
