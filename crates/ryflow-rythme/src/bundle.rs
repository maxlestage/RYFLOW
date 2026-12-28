//! Un projet en un seul fichier : un îlot de FACILE n'en charge qu'un.
//!
//! RYFLOW n'analyse pas RYTHME : il ne regarde que les définitions qui
//! commencent une ligne, celles d'un fichier. Chaque module devient un bloc
//! `do … end` qui rend ses définitions dans un enregistrement ; `ui.button`
//! s'écrit donc de la même façon. Le résultat est vérifié par `facile check`.

use crate::{APP_PATH, Package};
use ryflow_core::{Error, Result};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// Ce qu'une ligne commence.
#[derive(Debug, PartialEq)]
enum Start<'a> {
    Function(&'a str),
    Value(&'a str),
    Type,
    Test,
    Use(&'a str),
}

fn start(line: &str) -> Option<Start<'_>> {
    let word = |text: &'_ str| text.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(text.len());
    if let Some(rest) = line.strip_prefix("async fn ").or_else(|| line.strip_prefix("fn ")) {
        return Some(Start::Function(&rest[..word(rest)]));
    }
    if line.starts_with("type ") {
        return Some(Start::Type);
    }
    if line.starts_with("test ") {
        return Some(Start::Test);
    }
    if let Some(rest) = line.strip_prefix("use ") {
        return Some(Start::Use(rest.split('#').next().unwrap_or_default().trim()));
    }
    let end = word(line);
    let rest = line[end..].trim_start();
    (end > 0 && rest.starts_with('=') && !rest.starts_with("==")).then(|| Start::Value(&line[..end]))
}

/// Le fichier définit-il cette fonction ?
pub(crate) fn defines(source: &str, name: &str) -> bool {
    lines(source).any(|(line, free)| free && start(line) == Some(Start::Function(name)))
}

struct Bundle<'a> {
    packages: &'a BTreeMap<String, Package>,
    types: String,
    blocks: String,
    /// Le nom du bloc de chaque fichier ; rien tant qu'il n'est pas fini.
    modules: BTreeMap<PathBuf, Option<String>>,
}

/// Le projet entier : un bloc par fichier, `_app` pour celui de l'interface.
pub(crate) fn write(root: &Path, packages: &BTreeMap<String, Package>) -> Result<String> {
    let root = fs::canonicalize(root).map_err(|e| Error::io(root, e))?;
    let mut bundle = Bundle { packages, types: String::new(), blocks: String::new(), modules: BTreeMap::new() };
    let app = bundle.module(&root, &root.join(APP_PATH))?;
    Ok(format!("{}{}_app = {app}\n", bundle.types, bundle.blocks))
}

impl Bundle<'_> {
    /// Le fichier que `use` nomme : à côté de celui qui l'écrit, ou dans un paquet.
    fn find(&self, near: &Path, from: &str) -> PathBuf {
        let beside = near.join(format!("{from}.ry"));
        if beside.is_file() {
            return beside;
        }
        let (name, rest) = from.split_once('/').map_or((from, None), |(n, r)| (n, Some(r)));
        match (self.packages.get(name), rest) {
            (Some(package), None) => package.entry.clone(),
            (Some(package), Some(rest)) => package.folder.join("src").join(format!("{rest}.ry")),
            (None, _) => beside,
        }
    }

    /// Le nom d'un fichier dans les messages ; une erreur hors du projet et de ses paquets.
    fn shown(&self, root: &Path, path: &Path) -> Result<String> {
        if let Ok(inside) = path.strip_prefix(root) {
            return Ok(inside.display().to_string());
        }
        for (name, package) in self.packages {
            if let Some(inside) = fs::canonicalize(&package.folder).ok().and_then(|f| path.strip_prefix(f).ok().map(Path::to_path_buf)) {
                return Ok(format!("{name}/{}", inside.display()));
            }
        }
        Err(Error::Program(format!("{} est hors du projet", path.display())))
    }

    fn module(&mut self, root: &Path, path: &Path) -> Result<String> {
        let path = fs::canonicalize(path).map_err(|e| Error::io(path, e))?;
        let shown = self.shown(root, &path)?;
        match self.modules.get(&path) {
            Some(Some(name)) => return Ok(name.clone()),
            Some(None) => return Err(Error::Program(format!("{shown} s'utilise lui-même"))),
            None => {}
        }
        self.modules.insert(path.clone(), None);
        let source = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
        // Dans un bloc, une valeur se définit avant ce qui s'en sert : les
        // valeurs passent devant les fonctions, chacune dans son ordre.
        let (mut values, mut functions, mut skipped) = (String::new(), String::new(), String::new());
        let mut exports = Vec::new();
        let mut current = &mut values;
        for (i, (line, free)) in lines(&source).enumerate() {
            match start(line).filter(|_| free) {
                Some(Start::Function(name)) => {
                    exports.push(name);
                    current = &mut functions;
                }
                Some(Start::Value(name)) => {
                    exports.push(name);
                    current = &mut values;
                }
                Some(Start::Type) => current = &mut self.types,
                Some(Start::Test) => current = &mut skipped,
                Some(Start::Use(what)) => {
                    let (from, name) = parse_use(what).ok_or_else(|| {
                        Error::Program(format!(
                            "{shown}:{} : `use {what}` : écrivez `use dossier/fichier` ou `use dossier/fichier as nom`",
                            i + 1
                        ))
                    })?;
                    let file = self.find(path.parent().unwrap_or(root), from);
                    if !file.is_file() {
                        return Err(Error::Program(format!(
                            "{shown}:{} : `use {what}` : ce fichier n'existe pas ; si c'est un paquet, ajoutez-le à [dependencies] dans project.ryflow",
                            i + 1
                        )));
                    }
                    let block = self.module(root, &file)?;
                    values.push_str(&format!("{name} = {block}\n"));
                    current = &mut values;
                    continue;
                }
                None => {}
            }
            current.push_str(line);
            current.push('\n');
        }
        exports.sort_unstable();
        exports.dedup();
        let record: Vec<String> = exports.iter().filter(|n| !n.starts_with('_')).map(|n| format!("{n}: {n}")).collect();
        // Son rang parmi les fichiers finis : un fichier commencé n'a pas encore de nom.
        let name = format!("_module_{}", self.modules.values().flatten().count() + 1);
        self.blocks.push_str(&format!("# {shown}\n{name} = do\n{values}{functions}{{{}}}\nend\n\n", record.join(" ")));
        self.modules.insert(path, Some(name.clone()));
        Ok(name)
    }
}

/// Où se trouve un caractère.
#[derive(Clone, Copy, PartialEq)]
enum Place {
    Code,
    Text,
    Comment,
}

/// Chaque caractère, où il se trouve, et si tout texte et toute accolade sont
/// fermés après lui. Un texte peut contenir du code, entre accolades, et ce
/// code d'autres textes.
fn places(code: &str) -> impl Iterator<Item = (char, Place, bool)> + '_ {
    // Ce qui est ouvert : `true` pour un texte, `false` pour une accolade.
    let mut open: Vec<bool> = Vec::new();
    let (mut comment, mut escaped) = (false, false);
    code.chars().map(move |c| {
        let place = if open.last() == Some(&true) {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => drop(open.pop()),
                '{' => open.push(false),
                _ => {}
            }
            Place::Text
        } else if comment && c != '\n' {
            Place::Comment
        } else {
            comment = c == '#';
            match c {
                '"' => open.push(true),
                '{' => open.push(false),
                '}' => drop(open.pop()),
                _ => {}
            }
            if comment { Place::Comment } else { Place::Code }
        };
        (c, place, open.is_empty())
    })
}

/// Les lignes, et si chacune commence hors de tout texte et de toute accolade :
/// seules celles-là peuvent définir quelque chose.
fn lines(source: &str) -> impl Iterator<Item = (&str, bool)> {
    let after = places(source).filter(|(c, ..)| *c == '\n').map(|(.., closed)| closed);
    source.lines().zip(std::iter::once(true).chain(after))
}

/// Le même code sans ses commentaires ni ses lignes vides : ce qu'on écrit
/// pour soi ne part pas chez tout le monde.
pub fn without_comments(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    for (c, place, _) in places(code) {
        if place == Place::Comment {
            continue;
        }
        if place == Place::Code && c == '\n' {
            out.truncate(out.trim_end_matches([' ', '\t']).len());
            if out.is_empty() || out.ends_with('\n') {
                continue;
            }
        }
        out.push(c);
    }
    out
}

/// `dossier/fichier as nom` : le chemin et le nom.
fn parse_use(what: &str) -> Option<(&str, &str)> {
    let mut words = what.split_whitespace();
    let from = words.next()?;
    let name = match (words.next(), words.next(), words.next()) {
        (None, ..) => from.rsplit('/').next()?,
        (Some("as"), Some(name), None) => name,
        _ => return None,
    };
    let plain = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || "_/.".contains(c));
    (plain(from) && plain(name)).then_some((from, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ce_qui_commence_une_ligne() {
        assert_eq!(start("fn view(etat) = 1"), Some(Start::Function("view")));
        assert_eq!(start("async fn lire() = 1"), Some(Start::Function("lire")));
        assert_eq!(start("prix = 3"), Some(Start::Value("prix")));
        assert_eq!(start("type A = B"), Some(Start::Type));
        assert_eq!(start("use a/b  # note"), Some(Start::Use("a/b")));
        for other in ["  fn x() = 1", "])", "a == b", "|> f", "end", "", "# x = 1", "types.f(1)"] {
            assert_eq!(start(other), None, "{other}");
        }
    }

    #[test]
    fn un_texte_ne_definit_rien() {
        let code = "fn a() = \"\nfn b() = 1\n\\\"{f(\"\nx = 1\n\")}\n\"  # \"\nfn c() = {\nd = 1}\ne = 2\n";
        let found: Vec<&str> = lines(code).filter(|(l, free)| *free && start(l).is_some()).map(|(l, _)| l).collect();
        assert_eq!(found, ["fn a() = \"", "fn c() = {", "e = 2"]);
        assert!(defines(code, "c") && !defines(code, "b"));
    }

    #[test]
    fn les_commentaires_s_en_vont() {
        for (code, expected) in [
            ("# a\n\nx = 1  # b\n\n  # c\ny = 2\n", "x = 1\ny = 2\n"),
            ("x = \"# non\"  # oui \"\n", "x = \"# non\"\n"),
            ("x = \"a\\\"# {f(\"#\" \"}\")} #\"#fin\n", "x = \"a\\\"# {f(\"#\" \"}\")} #\"\n"),
            ("x = \"\\{# a\"\ny = {a: 1} # b\n", "x = \"\\{# a\"\ny = {a: 1}\n"),
            ("x = \"deux\n\n  # lignes\"\n", "x = \"deux\n\n  # lignes\"\n"),
        ] {
            assert_eq!(without_comments(code), expected, "{code}");
        }
    }

    #[test]
    fn ce_qui_suit_use() {
        assert_eq!(parse_use("ryflow/ui"), Some(("ryflow/ui", "ui")));
        assert_eq!(parse_use("../a as b"), Some(("../a", "b")));
        for wrong in ["", "\"a.ry\"", "a (b c)", "a as", "a as b c"] {
            assert_eq!(parse_use(wrong), None, "{wrong}");
        }
    }
}
