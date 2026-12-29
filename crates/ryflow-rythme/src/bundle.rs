//! Un projet en un seul fichier : un îlot de FACILE n'en charge qu'un.
//!
//! RYFLOW n'analyse pas RYTHME : il ne regarde que les définitions qui
//! commencent une ligne, celles d'un fichier. Chaque module devient un bloc
//! `do … end` qui rend ses définitions dans un enregistrement ; `ui.button`
//! s'écrit donc de la même façon. Le résultat est vérifié par `facile check`.
//!
//! Le téléphone lit ce fichier en entier avant de réagir : des bibliothèques de
//! RYFLOW et des paquets, seules les fonctions dont l'application se sert y vont.

use crate::{APP_PATH, LIBRARIES, Package};
use ryflow_core::{Error, Result};
use ryflow_ui_ir::Kind;
use std::collections::{BTreeMap, BTreeSet};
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

/// Un projet en un seul fichier.
#[derive(Debug)]
pub struct Bundled {
    /// Le programme ; `_app` y est l'interface.
    pub code: String,
    /// Les seuls composants que l'application peut montrer ; rien si l'on ne peut pas le savoir.
    pub kinds: Option<BTreeSet<&'static str>>,
}

/// Un fichier du projet, devenu un bloc.
struct Block {
    shown: String,
    name: String,
    /// Ses valeurs, avec les blocs qu'il utilise, dans son ordre.
    values: String,
    functions: Vec<(String, String)>,
    /// Les noms donnés aux blocs qu'il utilise.
    imports: Vec<(String, String)>,
    exports: Vec<String>,
}

impl Block {
    /// Une bibliothèque de RYFLOW ?
    fn is_library(&self) -> bool {
        self.shown.starts_with("src/ryflow/")
    }

    /// Ses fonctions inutiles s'en vont-elles ? Celles des bibliothèques et des paquets ; le
    /// code du projet, lui, part tel qu'il est écrit.
    fn is_trimmed(&self) -> bool {
        self.is_library() || !self.shown.starts_with("src/")
    }

    /// Le code du bloc, avec les fonctions gardées ; toutes pour un fichier du projet.
    fn body(&self, kept: &Kept) -> String {
        let functions = self.functions.iter().filter(|(name, _)| self.keeps(kept, name)).map(|(_, text)| text.as_str());
        std::iter::once(self.values.as_str()).chain(functions).collect()
    }

    fn keeps(&self, kept: &Kept, name: &str) -> bool {
        !self.is_trimmed() || kept.contains(&(self.name.clone(), name.to_string()))
    }
}

/// Les fonctions gardées : leur bloc et leur nom.
type Kept = BTreeSet<(String, String)>;

struct Bundle<'a> {
    /// Chaque composant du projet dit-il où il est écrit ?
    marked: bool,
    packages: &'a BTreeMap<String, Package>,
    types: String,
    blocks: Vec<Block>,
    /// Le nom du bloc de chaque fichier ; rien tant qu'il n'est pas fini.
    modules: BTreeMap<PathBuf, Option<String>>,
}

/// Le projet entier : un bloc par fichier, `_app` pour celui de l'interface.
pub(crate) fn write(root: &Path, packages: &BTreeMap<String, Package>, marked: bool) -> Result<Bundled> {
    let root = fs::canonicalize(root).map_err(|e| Error::io(root, e))?;
    let mut bundle = Bundle { marked, packages, types: String::new(), blocks: Vec::new(), modules: BTreeMap::new() };
    let app = bundle.module(&root, &root.join(APP_PATH))?;
    let kept = kept(&bundle.blocks);
    let kinds = kinds(&bundle.blocks, &kept);
    let mut code = if marked { MARK.to_string() } else { String::new() };
    code.push_str(&bundle.types);
    for block in &bundle.blocks {
        let functions = |n: &String| block.functions.iter().all(|(f, _)| f != n) || block.keeps(&kept, n);
        let record: Vec<String> =
            block.exports.iter().filter(|n| !n.starts_with('_') && functions(n)).map(|n| format!("{n}: {n}")).collect();
        code.push_str(&format!("# {}\n{} = do\n{}{{{}}}\nend\n\n", block.shown, block.name, block.body(&kept), record.join(" ")));
    }
    code.push_str(&format!("_app = {app}\n"));
    Ok(Bundled { code, kinds })
}

/// La fonction qui marque un composant.
const MARK: &str = "fn _ici(ou vue) = {..vue source: ou}\n\n";

/// Le même code, où chaque composant dit où il est écrit : son fichier et son rang.
fn marked(source: &str, shown: &str) -> String {
    let mut out = source.to_string();
    let mut cuts: Vec<(usize, String)> = Vec::new();
    for (rank, call) in ryflow_editor::calls(source).iter().enumerate() {
        cuts.push((call.range.start, format!("_ici(\"{shown}:{rank}\" ")));
        cuts.push((call.range.end, ")".to_string()));
    }
    // De la fin au début ; au même endroit, ce qui ferme passe avant ce qui ouvre.
    cuts.sort_by(|a, b| b.0.cmp(&a.0).then((a.1 == ")").cmp(&(b.1 == ")"))));
    for (at, text) in cuts {
        out.insert_str(at, &text);
    }
    out
}

/// Le code seul : ni commentaires ni textes, mais ce qu'un texte calcule entre accolades.
fn bare(code: &str) -> String {
    places(code).map(|(c, place, _)| if place == Place::Code { c } else { ' ' }).collect()
}

/// Les noms d'un code, et le caractère qui précède et qui suit chacun.
fn names(bare: &str) -> impl Iterator<Item = (Option<char>, &str, Option<char>)> {
    let plain = |c: char| c.is_alphanumeric() || c == '_';
    let mut at = 0;
    std::iter::from_fn(move || {
        let from = at + bare[at..].find(plain)?;
        let to = bare[from..].find(|c| !plain(c)).map_or(bare.len(), |n| from + n);
        at = to;
        Some((bare[..from].chars().next_back(), &bare[from..to], bare[to..].chars().next()))
    })
}

/// Ce qu'un code prend à un bloc qu'il nomme `alias` ; rien s'il s'en sert autrement
/// que par `alias.nom` : tout est alors à garder.
fn taken<'a>(bare: &'a str, alias: &str) -> Option<BTreeSet<&'a str>> {
    let all: Vec<_> = names(bare).collect();
    let mut found = BTreeSet::new();
    for (i, (before, name, after)) in all.iter().enumerate() {
        if *name != alias || *before == Some('.') {
            continue;
        }
        match all.get(i + 1) {
            Some((Some('.'), next, _)) if *after == Some('.') => found.insert(*next),
            _ => return None,
        };
    }
    Some(found)
}

/// Les fonctions des bibliothèques et des paquets dont le projet se sert, de proche en proche.
fn kept(blocks: &[Block]) -> Kept {
    let mut kept = Kept::new();
    loop {
        let before = kept.len();
        for block in blocks {
            let mut body = block.body(&kept);
            for (alias, name) in &block.imports {
                body = body.replacen(&format!("{alias} = {name}\n"), "\n", 1);
            }
            let body = bare(&body);
            for (alias, name) in &block.imports {
                let taken = taken(&body, alias);
                for used in blocks.iter().filter(|b| b.name == *name && b.is_trimmed()) {
                    let functions = used.functions.iter().map(|(f, _)| f);
                    kept.extend(
                        functions.filter(|f| taken.as_ref().is_none_or(|t| t.contains(f.as_str()))).map(|f| (name.clone(), f.clone())),
                    );
                }
            }
            if block.is_trimmed() {
                let called: BTreeSet<&str> = names(&body).map(|(_, name, _)| name).collect();
                let functions = block.functions.iter().map(|(f, _)| f);
                // Un nom défini n'est pas un nom appelé, mais le bloc ne contient que ce qui est gardé.
                kept.extend(functions.filter(|f| called.contains(f.as_str())).map(|f| (block.name.clone(), f.clone())));
            }
        }
        if kept.len() == before {
            return kept;
        }
    }
}

/// Les composants que l'application peut montrer. Un écran qui viendrait d'un serveur, d'un
/// programme écrit dans l'application ou d'un enregistrement fait à la main peut tous les demander.
fn kinds(blocks: &[Block], kept: &Kept) -> Option<BTreeSet<&'static str>> {
    let mut code = String::new();
    for block in blocks {
        let body = without_comments(&block.body(kept));
        if block.is_library() {
            let outside = |(name, _): &(String, String)| ["load", "submit", "execute"].contains(&name.as_str()) && block.keeps(kept, name);
            if block.functions.iter().any(outside) {
                return None;
            }
        } else if body.contains("\"kind\"")
            || names(&bare(&body))
                .any(|(_, name, after)| name == "ryflow_ask" || (["kind", "method"].contains(&name) && after == Some(':')))
        {
            return None;
        }
        code.push_str(&body);
    }
    Some(Kind::ALL.iter().map(|k| k.spec().name).filter(|name| code.contains(&format!("\"{name}\""))).collect())
}

/// Le même code sans les définitions dont `roots` ne se sert pas, même de loin.
pub fn reachable(code: &str, roots: &[&str]) -> String {
    let mut items: Vec<(&str, String)> = Vec::new();
    for (line, free) in lines(code) {
        let name = match start(line).filter(|_| free) {
            Some(Start::Function(name) | Start::Value(name)) => Some(name),
            _ => None,
        };
        match (name, items.last_mut()) {
            (None, Some((_, text))) => {
                text.push_str(line);
                text.push('\n');
            }
            _ => items.push((name.unwrap_or_default(), format!("{line}\n"))),
        }
    }
    let bodies: Vec<String> = items.iter().map(|(_, text)| bare(text)).collect();
    let mut kept: BTreeSet<&str> = roots.iter().copied().chain([""]).collect();
    loop {
        let before = kept.len();
        for ((name, _), body) in items.iter().zip(&bodies) {
            if kept.contains(name) {
                kept.extend(names(body).map(|(_, name, _)| name));
            }
        }
        if kept.len() == before {
            break;
        }
    }
    items.into_iter().filter(|(name, _)| kept.contains(name)).map(|(_, text)| text).collect()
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
        // Une extension apporte les bibliothèques de RYFLOW pour ses propres tests : une seule fois ici.
        let same = |(name, text): &&(&str, &str)| path.ends_with(name) && fs::read_to_string(&path).is_ok_and(|t| t == *text);
        let path = match LIBRARIES.iter().find(same).map(|(name, _)| root.join(name)) {
            Some(ours) if fs::read_to_string(&ours).is_ok() => fs::canonicalize(&ours).map_err(|e| Error::io(&ours, e))?,
            _ => path,
        };
        let shown = self.shown(root, &path)?;
        match self.modules.get(&path) {
            Some(Some(name)) => return Ok(name.clone()),
            Some(None) => return Err(Error::Program(format!("{shown} s'utilise lui-même"))),
            None => {}
        }
        self.modules.insert(path.clone(), None);
        let source = fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
        let source =
            if self.marked && shown.starts_with("src/") && !shown.starts_with("src/ryflow/") { marked(&source, &shown) } else { source };
        // Dans un bloc, une valeur se définit avant ce qui s'en sert : les
        // valeurs passent devant les fonctions, chacune dans son ordre.
        let (mut values, mut functions, mut skipped) = (String::new(), Vec::<(String, String)>::new(), String::new());
        let mut imports = Vec::new();
        let mut exports = Vec::new();
        let mut current = &mut values;
        for (i, (line, free)) in lines(&source).enumerate() {
            match start(line).filter(|_| free) {
                Some(Start::Function(name)) => {
                    exports.push(name.to_string());
                    functions.push((name.to_string(), String::new()));
                    current = functions.last_mut().map_or(&mut skipped, |(_, text)| text);
                }
                Some(Start::Value(name)) => {
                    exports.push(name.to_string());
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
                    imports.push((name.to_string(), block));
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
        // Son rang parmi les fichiers finis : un fichier commencé n'a pas encore de nom.
        let name = format!("_module_{}", self.modules.values().flatten().count() + 1);
        self.blocks.push(Block { shown, name: name.clone(), values, functions, imports, exports });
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
    fn seul_ce_qui_sert_reste() {
        let code = "a = 1\nfn b() = c(\"d {e(a)}\")\nfn c(x) = x\n# f\nfn d() = f()\nfn e(x) =\n  x\nfn f() = 2\n";
        assert_eq!(reachable(code, &["b"]), "a = 1\nfn b() = c(\"d {e(a)}\")\nfn c(x) = x\n# f\nfn e(x) =\n  x\n");
        assert_eq!(taken("ui.a(x.ui) |> ui.b", "ui"), Some(BTreeSet::from(["a", "b"])));
        for all in ["ui.a(ui)", "get(ui x)", "ui [x]", "{ui: 1}"] {
            assert_eq!(taken(all, "ui"), None, "{all}");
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
