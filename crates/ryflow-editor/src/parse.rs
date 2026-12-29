use crate::{constructor, parameters};
use ryflow_ui_ir::Kind;
use serde::Serialize;
use std::ops::Range;

/// Une valeur écrite dans le code.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Argument {
    /// La propriété qu'elle règle.
    pub prop: String,
    /// Où elle est écrite, en octets.
    pub range: Range<usize>,
    /// Son code.
    pub code: String,
    /// Son texte, si ce n'est qu'un texte sans calcul.
    pub text: Option<String>,
}

/// Ce qui suit un composant : `|> ui.icon("home")`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Rest {
    /// Le nom de la fonction, sans `ui.`.
    pub name: String,
    /// Où elle est écrite, avec son `|>`.
    pub range: Range<usize>,
    /// Le code de ce qu'elle reçoit.
    pub code: String,
    /// Son texte, si ce n'est qu'un texte sans calcul.
    pub text: Option<String>,
    /// Où est ce qu'elle reçoit.
    pub inside: Range<usize>,
}

/// Un composant, là où il est écrit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Call {
    /// Son genre.
    pub kind: String,
    /// `ui.button(...)`, en octets.
    pub range: Range<usize>,
    /// Le même, avec ce qui le suit : ce qui se déplace ensemble.
    pub whole: Range<usize>,
    /// La ligne où il commence, à partir de 1.
    pub line: usize,
    /// Le composant qui le contient, par son rang, s'il est écrit directement dedans.
    pub parent: Option<usize>,
    /// Ses réglages.
    pub arguments: Vec<Argument>,
    /// Ce qui le suit.
    pub rest: Vec<Rest>,
    /// La liste de ce qu'il contient, crochets compris, si elle est écrite sur place.
    pub children: Option<Range<usize>>,
    /// L'enregistrement de ses réglages, accolades comprises.
    pub options: Option<Range<usize>>,
    /// Peut-il se déplacer ? Oui s'il est écrit seul dans la liste de son parent.
    pub movable: bool,
}

/// Le code, octet par octet, avec ce qui n'en est pas : textes et commentaires.
struct Code<'a> {
    text: &'a str,
    /// Cet octet est-il du code, hors de tout texte et de tout commentaire ?
    plain: Vec<bool>,
}

impl<'a> Code<'a> {
    fn new(text: &'a str) -> Code<'a> {
        let mut plain = vec![false; text.len()];
        // Ce qui est ouvert : `true` pour un texte, `false` pour une accolade.
        let mut open: Vec<bool> = Vec::new();
        let (mut comment, mut escaped) = (false, false);
        for (i, c) in text.char_indices() {
            if open.last() == Some(&true) {
                match c {
                    _ if escaped => escaped = false,
                    '\\' => escaped = true,
                    '"' => drop(open.pop()),
                    '{' => open.push(false),
                    _ => {}
                }
                continue;
            }
            if comment && c != '\n' {
                continue;
            }
            comment = c == '#';
            if comment {
                continue;
            }
            // Le code calculé dans un texte n'est pas une liste de composants : il reste fermé.
            let inside = open.contains(&true);
            match c {
                '"' => open.push(true),
                '{' => open.push(false),
                '}' => drop(open.pop()),
                _ => {}
            }
            if !inside && c != '"' {
                plain[i] = true;
            }
        }
        Code { text, plain }
    }

    fn at(&self, i: usize) -> Option<u8> {
        self.text.as_bytes().get(i).copied()
    }

    fn is_plain(&self, i: usize) -> bool {
        self.plain.get(i).copied().unwrap_or(false)
    }

    /// Où ferme ce qui s'ouvre ici, après lui.
    fn close(&self, open: usize) -> Option<usize> {
        let mut depth = 0usize;
        for i in open..self.text.len() {
            if !self.is_plain(i) {
                continue;
            }
            match self.at(i)? {
                b'(' | b'[' | b'{' => depth += 1,
                b')' | b']' | b'}' => {
                    depth = depth.checked_sub(1)?;
                    if depth == 0 {
                        return Some(i + 1);
                    }
                }
                _ => {}
            }
        }
        None
    }

    /// Le prochain octet qui n'est ni une espace ni un commentaire.
    fn skip(&self, mut i: usize) -> usize {
        while let Some(c) = self.at(i) {
            if c == b'#' && !self.is_plain(i) {
                while self.at(i).is_some_and(|c| c != b'\n') {
                    i += 1;
                }
            } else if c.is_ascii_whitespace() {
                i += 1;
            } else {
                break;
            }
        }
        i
    }

    fn word(&self, from: usize) -> &'a str {
        let rest = &self.text[from..];
        &rest[..rest.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(rest.len())]
    }

    /// Une valeur, à partir d'ici : jusqu'à une espace hors de toute parenthèse, sauf si
    /// un opérateur la continue.
    fn value(&self, from: usize, end: usize) -> usize {
        let mut i = from;
        loop {
            // Un morceau : un texte, une parenthèse, un mot…
            while i < end {
                let c = self.at(i).unwrap_or(b' ');
                if c == b'"' {
                    i = self.quoted(i);
                } else if matches!(c, b'(' | b'[' | b'{') && self.is_plain(i) {
                    i = self.close(i).unwrap_or(end);
                } else if c.is_ascii_whitespace() || (c == b'#' && !self.is_plain(i)) {
                    break;
                } else {
                    i += 1;
                }
            }
            let next = self.skip(i);
            if next >= end {
                return i.min(end);
            }
            // `a + b`, `a |> b`, `if a then b else c`, `fn(x) = y` : la même valeur continue.
            let sign = &self.text[next..end];
            let binary = ["|>", "+ ", "- ", "* ", "/ ", "% ", "==", "!=", "<", ">", "= "].iter().any(|s| sign.starts_with(s));
            let word = self.word(next);
            let before = self.text[from..i].split_whitespace().next_back().unwrap_or_default();
            let open = [
                "if", "then", "else", "and", "or", "not", "match", "do", "|>", "+", "-", "*", "/", "%", "==", "!=", "<", ">", "<=", ">=",
                "=", "->",
            ]
            .contains(&before);
            if ["then", "else", "and", "or", "end"].contains(&word) || binary || open || self.opened(from, i) {
                i = next;
                if binary {
                    // L'opérateur lui-même.
                    i += sign.find(char::is_whitespace).unwrap_or(1).max(1);
                    i = self.skip(i);
                }
                continue;
            }
            return i;
        }
    }

    /// Un bloc `do` ou `match` est-il encore ouvert dans ce morceau ?
    fn opened(&self, from: usize, to: usize) -> bool {
        let mut depth = 0i32;
        let mut i = from;
        while i < to {
            if self.is_plain(i) && self.at(i).is_some_and(|c| c.is_ascii_alphabetic()) {
                let word = self.word(i);
                match word {
                    "do" | "match" => depth += 1,
                    "end" => depth -= 1,
                    _ => {}
                }
                i += word.len();
            } else {
                i += 1;
            }
        }
        depth > 0
    }

    /// La fin d'un texte qui commence ici.
    fn quoted(&self, from: usize) -> usize {
        let mut i = from + 1;
        let mut depth = 0usize;
        while let Some(c) = self.at(i) {
            match c {
                b'\\' => i += 1,
                b'"' if depth == 0 => return i + 1,
                b'{' => depth += 1,
                b'}' => depth = depth.saturating_sub(1),
                _ => {}
            }
            i += 1;
        }
        self.text.len()
    }

    /// Les valeurs écrites entre deux octets.
    fn values(&self, from: usize, to: usize) -> Vec<Range<usize>> {
        let mut found = Vec::new();
        let mut i = self.skip(from);
        while i < to {
            let end = self.value(i, to);
            if end <= i {
                break;
            }
            found.push(i..end);
            i = self.skip(end);
        }
        found
    }
}

/// Le texte d'une valeur qui n'est qu'un texte, sans calcul dedans.
fn literal(code: &str) -> Option<String> {
    let inside = code.strip_prefix('"')?.strip_suffix('"')?;
    let mut out = String::new();
    let mut chars = inside.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                c @ ('"' | '\\' | '{' | '}') => out.push(c),
                _ => return None,
            },
            '"' | '{' | '}' => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

/// Le nom sous lequel ce fichier connaît `ryflow/ui`.
fn alias(source: &str) -> Option<&str> {
    source.lines().find_map(|line| {
        let mut words = line.strip_prefix("use ")?.split('#').next()?.split_whitespace();
        let path = words.next()?;
        if path != "ryflow/ui" && !path.ends_with("/ryflow/ui") {
            return None;
        }
        match (words.next(), words.next()) {
            (None, _) => Some("ui"),
            (Some("as"), Some(name)) => Some(name),
            _ => None,
        }
    })
}

/// Tous les composants d'un fichier, dans l'ordre où ils sont écrits. Le rang de chacun est
/// aussi la marque que porte son image dans l'aperçu.
pub fn calls(source: &str) -> Vec<Call> {
    let Some(alias) = alias(source) else { return Vec::new() };
    let code = Code::new(source);
    let start = format!("{alias}.");
    let mut found: Vec<Call> = Vec::new();
    for (at, _) in source.match_indices(&start) {
        let free = at.checked_sub(1).and_then(|p| code.at(p)).is_none_or(|b| !(b.is_ascii_alphanumeric() || b"_.".contains(&b)));
        let name = code.word(at + start.len());
        let open = at + start.len() + name.len();
        let Some(kind) = constructor(name).filter(|_| free && code.is_plain(at) && code.at(open) == Some(b'(')) else { continue };
        let Some(end) = code.close(open) else { continue };
        found.push(read(&code, kind, at..end, open));
    }
    // Le parent : le plus petit qui contient celui-ci dans sa liste, sans fonction ni condition entre les deux.
    for i in 0..found.len() {
        let here = found[i].whole.clone();
        let parent = found
            .iter()
            .enumerate()
            .filter(|(j, c)| *j != i && c.children.as_ref().is_some_and(|l| l.start < here.start && here.end < l.end))
            .min_by_key(|(_, c)| c.range.len())
            .map(|(j, c)| (j, c.children.clone().unwrap_or_default()));
        if let Some((j, list)) = parent {
            found[i].parent = Some(j);
            found[i].movable = code.values(list.start + 1, list.end - 1).contains(&here);
        }
    }
    found
}

fn read(code: &Code<'_>, kind: Kind, range: Range<usize>, open: usize) -> Call {
    let source = code.text;
    let piece = |r: &Range<usize>| source[r.clone()].to_string();
    let argument =
        |prop: &str, r: Range<usize>| Argument { prop: prop.to_string(), code: piece(&r), text: literal(&source[r.clone()]), range: r };
    let mut call = Call {
        kind: kind.spec().name.to_string(),
        whole: range.clone(),
        line: source[..range.start].matches('\n').count() + 1,
        parent: None,
        arguments: Vec::new(),
        rest: Vec::new(),
        children: None,
        options: None,
        movable: false,
        range: range.clone(),
    };
    for (value, name) in code.values(open + 1, range.end - 1).into_iter().zip(parameters(kind)) {
        let first = code.at(value.start);
        match *name {
            "*" => {
                if first == Some(b'[') && code.close(value.start) == Some(value.end) {
                    call.children = Some(value);
                }
            }
            "{}" => {
                if first == Some(b'{') && code.close(value.start) == Some(value.end) {
                    call.arguments.extend(fields(code, &value).into_iter().map(|(name, r)| argument(&name, r)));
                    call.options = Some(value);
                }
            }
            prop => call.arguments.push(argument(prop, value)),
        }
    }
    // `|> ui.icon("home") |> ui.on_press("aller")`.
    let mut at = range.end;
    loop {
        let pipe = code.skip(at);
        if !source[pipe..].starts_with("|>") {
            break;
        }
        let name = code.skip(pipe + 2);
        let prefix = code.word(name);
        let dot = name + prefix.len();
        if prefix.is_empty() || code.at(dot) != Some(b'.') || alias(source) != Some(prefix) {
            break;
        }
        let function = code.word(dot + 1);
        let paren = dot + 1 + function.len();
        let Some(end) = (code.at(paren) == Some(b'(')).then(|| code.close(paren)).flatten() else { break };
        let inside = paren + 1..end - 1;
        let text = source[inside.clone()].trim().to_string();
        call.rest.push(Rest { name: function.to_string(), range: at..end, text: literal(&text), code: text, inside });
        at = end;
    }
    call.whole.end = at;
    call
}

/// Les champs d'un enregistrement écrit sur place, `{gap: 16 padding: 8}` : le nom et la valeur.
fn fields(code: &Code<'_>, record: &Range<usize>) -> Vec<(String, Range<usize>)> {
    let mut found = Vec::new();
    let (mut i, end) = (code.skip(record.start + 1), record.end - 1);
    while i < end {
        let name = code.word(i);
        let colon = i + name.len();
        if name.is_empty() || code.at(colon) != Some(b':') {
            // `..autres` : ce qui vient d'ailleurs n'est pas à nous.
            i = code.skip(code.value(i, end).max(i + 1));
            continue;
        }
        let from = code.skip(colon + 1);
        let to = code.value(from, end);
        found.push((name.to_string(), from..to));
        i = code.skip(to.max(from + 1));
    }
    found
}

/// La fonction qui marque un composant ; à mettre une fois dans le programme.
pub const MARK: &str = "fn _ici(ou vue) = {..vue source: ou}";

/// Le même code, où chaque composant dit où il est écrit : `file`, puis son rang.
pub fn mark(source: &str, file: &str) -> String {
    let mut out = source.to_string();
    let mut cuts: Vec<(usize, String)> = Vec::new();
    for (rank, call) in calls(source).iter().enumerate() {
        cuts.push((call.range.start, format!("_ici(\"{file}:{rank}\" ")));
        cuts.push((call.range.end, ")".to_string()));
    }
    // De la fin au début ; au même endroit, ce qui ferme passe avant ce qui ouvre.
    cuts.sort_by(|a, b| b.0.cmp(&a.0).then((a.1 == ")").cmp(&(b.1 == ")"))));
    for (at, text) in cuts {
        out.insert_str(at, &text);
    }
    out
}
