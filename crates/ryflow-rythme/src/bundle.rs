//! Un projet en un seul fichier : un îlot de FACILE n'en charge qu'un.
//!
//! RYFLOW n'analyse pas RYTHME : il ne regarde que les définitions qui
//! commencent une ligne, celles d'un fichier. Chaque module devient un bloc
//! `do … end` qui rend ses définitions dans un enregistrement ; `ui.button`
//! s'écrit donc de la même façon. Le résultat est vérifié par `facile check`.

use crate::APP_PATH;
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
    source.lines().any(|l| start(l) == Some(Start::Function(name)))
}

#[derive(Default)]
struct Bundle {
    types: String,
    blocks: String,
    /// Le nom du bloc de chaque fichier ; rien tant qu'il n'est pas fini.
    modules: BTreeMap<PathBuf, Option<String>>,
}

/// Le projet entier : un bloc par fichier, `_app` pour celui de l'interface.
pub(crate) fn write(root: &Path) -> Result<String> {
    let root = fs::canonicalize(root).map_err(|e| Error::io(root, e))?;
    let mut bundle = Bundle::default();
    let app = bundle.module(&root, &root.join(APP_PATH))?;
    Ok(format!("{}{}_app = {app}\n", bundle.types, bundle.blocks))
}

impl Bundle {
    fn module(&mut self, root: &Path, path: &Path) -> Result<String> {
        let path = fs::canonicalize(path).map_err(|e| Error::io(path, e))?;
        let shown =
            path.strip_prefix(root).map_err(|_| Error::Program(format!("{} est hors du projet", path.display())))?.display().to_string();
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
        for (i, line) in source.lines().enumerate() {
            match start(line) {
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
                    let file = path.parent().unwrap_or(root).join(format!("{from}.ry"));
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
        let name = format!("_module_{}", self.modules.len());
        self.blocks.push_str(&format!("# {shown}\n{name} = do\n{values}{functions}{{{}}}\nend\n\n", record.join(" ")));
        self.modules.insert(path, Some(name.clone()));
        Ok(name)
    }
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
    fn ce_qui_suit_use() {
        assert_eq!(parse_use("ryflow/ui"), Some(("ryflow/ui", "ui")));
        assert_eq!(parse_use("../a as b"), Some(("../a", "b")));
        for wrong in ["", "\"a.ry\"", "a (b c)", "a as", "a as b c"] {
            assert_eq!(parse_use(wrong), None, "{wrong}");
        }
    }
}
