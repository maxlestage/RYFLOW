use crate::catalog::COMMON;
use crate::{Kind, Node, PropSpec, Shape, Value};
use std::collections::HashSet;
use std::fmt;

/// La plus grande profondeur d'une interface.
pub const MAX_DEPTH: usize = 48;
/// Le plus grand nombre de composants d'un écran.
pub const MAX_NODES: usize = 10_000;

/// Un problème d'une interface, et où il est.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// Un code qui ne change pas d'une version à l'autre.
    pub code: &'static str,
    /// Le chemin du composant, comme `column > glass_card[1] > button[0]`.
    pub place: String,
    /// Ce qui ne va pas, et quoi écrire à la place.
    pub message: String,
}

impl Problem {
    pub(crate) fn unreadable(error: &serde_json::Error) -> Problem {
        Problem {
            code: "UI001",
            place: String::new(),
            message: format!("cette valeur n'est pas une interface : construisez-la avec les fonctions de ryflow/ui ({error})"),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}] ", self.code)?;
        if !self.place.is_empty() {
            write!(f, "{} : ", self.place)?;
        }
        f.write_str(&self.message)
    }
}

#[derive(Default)]
struct Checker {
    problems: Vec<Problem>,
    ids: HashSet<String>,
    nodes: usize,
    tabs: bool,
    dialogs: bool,
}

pub(crate) fn check(root: &Node) -> Vec<Problem> {
    let mut checker = Checker::default();
    checker.node(root, root.kind.spec().name.to_string(), 1);
    if checker.nodes > MAX_NODES {
        checker.add("UI009", "", format!("trop de composants : {} pour {MAX_NODES} au plus", checker.nodes));
    }
    checker.problems
}

fn list(words: impl IntoIterator<Item = &'static str>) -> String {
    let words: Vec<&str> = words.into_iter().collect();
    if words.is_empty() { "aucune".to_string() } else { words.join(", ") }
}

/// Un nom d'action ou de composant : `ouvrir_profil`.
pub fn is_name(text: &str) -> bool {
    text.len() <= 64
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && text.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Une adresse sans danger : ni `javascript:`, ni un autre serveur caché
/// derrière `//`, ni un fichier hors du projet.
pub fn is_address(text: &str) -> bool {
    let plain = !text.is_empty() && text.len() <= 2048 && !text.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\');
    if !plain {
        return false;
    }
    if let Some(rest) = text.strip_prefix("https://") {
        return rest.starts_with(|c: char| c.is_alphanumeric());
    }
    !text.starts_with("//") && !text.split(['/', '?', '#']).next().unwrap_or_default().contains(':') && !text.split('/').any(|p| p == "..")
}

/// L'image d'un composant : une adresse, ou une photo que l'application a reçue.
pub fn is_picture(text: &str) -> bool {
    let photo = text.strip_prefix("data:image/jpeg;base64,");
    photo.map_or_else(
        || is_address(text),
        |p| !p.is_empty() && p.len() <= 2_000_000 && p.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b)),
    )
}

/// Le son d'un composant : une adresse, ou un son que l'application a reçu.
pub fn is_sound(text: &str) -> bool {
    let sound = text.strip_prefix("data:audio/").and_then(|t| t.split_once(";base64,"));
    sound.map_or_else(
        || is_address(text),
        |(kind, s)| {
            ["mp4", "webm"].contains(&kind.split(';').next().unwrap_or_default())
                && kind.bytes().all(|b| b.is_ascii_alphanumeric() || b";=.".contains(&b))
                && !s.is_empty()
                && s.len() <= 2_000_000
                && s.bytes().all(|b| b.is_ascii_alphanumeric() || b"+/=".contains(&b))
        },
    )
}

/// Des réponses toutes lisibles et toutes différentes ?
fn answers(all: &[Value]) -> Result<(), String> {
    if all.is_empty() || all.len() > 500 {
        return Err("de 1 à 500 réponses".to_string());
    }
    let mut seen = HashSet::new();
    for answer in all {
        let Some((value, label)) = answer.as_answer() else {
            return Err(format!("des réponses en texte, `\"fr\"` ou `[\"fr\" \"Français\"]`, et non {}", answer.to_rythme()));
        };
        if label.trim().is_empty() || value.is_empty() {
            return Err("des réponses qui ne sont pas vides".to_string());
        }
        if value.chars().count() > 200 || label.chars().count() > 200 {
            return Err("des réponses d'au plus 200 caractères".to_string());
        }
        if !seen.insert(value) {
            return Err(format!("des réponses toutes différentes, et « {value} » y est deux fois"));
        }
    }
    Ok(())
}

/// Les éléments d'une collection : des clés différentes, des titres lisibles.
fn items(all: &[Value]) -> Result<(), String> {
    if all.len() > 500 {
        return Err("au plus 500 éléments".to_string());
    }
    let mut seen = HashSet::new();
    for item in all {
        let Some([key, title, text, image]) = item.as_item() else {
            return Err(format!("une clé, un titre, un texte et une image, comme [\"tarte\" \"Tarte\"], et non {}", item.to_rythme()));
        };
        if key.is_empty() || title.trim().is_empty() {
            return Err("des éléments qui ont une clé et un titre".to_string());
        }
        if [key, title, text].iter().any(|t| t.chars().count() > 200) {
            return Err("des éléments dont chaque texte a au plus 200 caractères".to_string());
        }
        if !image.is_empty() && !is_picture(image) {
            return Err(format!("« {title} » avec un fichier du projet, une adresse https:// ou une photo de device.photo"));
        }
        if !seen.insert(key) {
            return Err(format!("des clés toutes différentes, et « {key} » y est deux fois"));
        }
    }
    Ok(())
}

/// Des nombres à comparer : chacun a un nom, et aucun n'est négatif.
fn points(all: &[Value]) -> Result<(), String> {
    if all.is_empty() || all.len() > 100 {
        return Err("de 1 à 100 nombres".to_string());
    }
    for point in all {
        match point.as_point() {
            Some((name, number)) if (0.0..=1e12).contains(&number) && !name.trim().is_empty() && name.chars().count() <= 200 => {}
            _ => return Err(format!("un nom et un nombre positif, comme [\"Lundi\" 12], et non {}", point.to_rythme())),
        }
    }
    Ok(())
}

/// Les couleurs d'un dessin qui suivent le thème.
const INKS: &[&str] = &["text", "soft", "accent", "success", "warning", "danger"];

/// Des formes, dans l'ordre où elles se recouvrent.
fn shapes(all: &[Value]) -> Result<(), String> {
    if all.len() > 2000 {
        return Err("au plus 2000 formes".to_string());
    }
    let place = |v: &Value| v.as_number().is_some_and(|n| n.abs() <= 1e6);
    let size = |v: &Value| v.as_number().is_some_and(|n| (0.0..=1e6).contains(&n));
    let ink = |v: &Value| {
        let hex = |t: &str| t.len() == 7 && t.starts_with('#') && t[1..].chars().all(|c| c.is_ascii_hexdigit());
        v.as_text().is_some_and(|t| INKS.contains(&t) || hex(t))
    };
    // Un dégradé remplit une forme ; un trait garde une seule couleur.
    let fill = |v: &Value| match v {
        Value::List(parts) => match &parts[..] {
            [Value::Text(kind), from, to, Value::Text(way)] => kind == "fade" && ink(from) && ink(to) && (way == "down" || way == "right"),
            _ => false,
        },
        _ => ink(v),
    };
    let points = |v: &Value| {
        let two = |p: &Value| matches!(p, Value::List(xy) if xy.len() == 2 && xy.iter().all(place));
        matches!(v, Value::List(all) if (2..=5000).contains(&all.len()) && all.iter().all(two))
    };
    for shape in all {
        let good = match shape {
            Value::List(parts) => match &parts[..] {
                [Value::Text(kind), x, y, radius, color] if kind == "disc" => place(x) && place(y) && size(radius) && fill(color),
                [Value::Text(kind), x, y, width, height, color] if kind == "box" => {
                    place(x) && place(y) && size(width) && size(height) && fill(color)
                }
                [Value::Text(kind), all, width, color] if kind == "stroke" || kind == "curve" => points(all) && size(width) && ink(color),
                [Value::Text(kind), all, color] if kind == "polygon" || kind == "blob" => points(all) && fill(color),
                _ => false,
            },
            _ => false,
        };
        if !good {
            let said: String = shape.to_rythme().chars().take(80).collect();
            return Err(format!("des formes faites avec ui.disc, ui.box, ui.stroke, ui.curve, ui.polygon ou ui.blob, et non {said}"));
        }
    }
    Ok(())
}

/// Un tableau : des lignes de même longueur, sous des colonnes qui ont un nom.
fn rows(all: &[Value]) -> Result<(), String> {
    let Some(Value::List(names)) = all.first().filter(|_| all.len() <= 501) else {
        return Err("une première ligne qui nomme les colonnes, puis au plus 500 lignes".to_string());
    };
    if names.is_empty() || names.len() > 20 || !names.iter().all(|n| n.as_text().is_some_and(|t| !t.trim().is_empty())) {
        return Err("de 1 à 20 colonnes, chacune avec un nom".to_string());
    }
    for row in all {
        let Value::List(cells) = row else {
            return Err(format!("des lignes, comme [\"Rouge\" 12], et non {}", row.to_rythme()));
        };
        if cells.len() != names.len() {
            return Err(format!("autant de cases que de colonnes, {}, et non {}", names.len(), row.to_rythme()));
        }
        for cell in cells {
            let good = match cell.as_text() {
                Some(text) => text.chars().count() <= 1000,
                None => cell.as_number().is_some_and(|n| n.abs() <= 1e12),
            };
            if !good {
                return Err(format!("des textes et des nombres, et non {}", cell.to_rythme()));
            }
        }
    }
    Ok(())
}

impl Checker {
    fn add(&mut self, code: &'static str, place: &str, message: String) {
        self.problems.push(Problem { code, place: place.to_string(), message });
    }

    fn node(&mut self, node: &Node, place: String, depth: usize) {
        self.nodes += 1;
        if depth > MAX_DEPTH {
            self.add("UI008", &place, format!("trop de composants l'un dans l'autre : {MAX_DEPTH} au plus"));
            return;
        }
        let spec = node.kind.spec();
        for (name, value) in &node.props {
            match spec.props.iter().chain(COMMON).find(|p| p.name == name) {
                Some(prop) => self.value(prop, value, &place),
                None => {
                    let known = list(spec.props.iter().map(|p| p.name));
                    self.add("UI002", &place, format!("pas de propriété `{name}` ici ; celles de {} : {known}", spec.name));
                }
            }
        }
        for prop in spec.props.iter().filter(|p| p.required && !node.props.contains_key(p.name)) {
            self.add("UI003", &place, format!("il manque la propriété `{}`", prop.name));
        }
        for (event, action) in &node.events {
            if !spec.events.contains(&event.as_str()) {
                let known = list(spec.events.iter().copied());
                self.add("UI005", &place, format!("pas d'événement `{event}` ici ; ceux de {} : {known}", spec.name));
            }
            if !is_name(&action.name) {
                self.add("UI006", &place, format!("« {} » ne peut pas nommer une action : écrivez-la comme ouvrir_profil", action.name));
            }
        }
        if let Some(id) = &node.id {
            if !is_name(id) {
                self.add("UI006", &place, format!("« {id} » ne peut pas nommer un composant : écrivez-le comme bouton_envoyer"));
            } else if !self.ids.insert(id.clone()) {
                self.add("UI007", &place, format!("le nom `{id}` sert déjà à un autre composant"));
            }
        }
        if !spec.children && !node.children.is_empty() {
            self.add("UI010", &place, format!("{} ne peut pas contenir d'autres composants", spec.name));
        }
        if node.kind == Kind::TabBar {
            if depth != 2 || std::mem::replace(&mut self.tabs, true) {
                self.add("UI011", &place, "une seule tab_bar par écran, directement dans son premier composant".to_string());
            }
            if node.children.is_empty() || node.children.iter().any(|c| c.kind != Kind::Link) {
                self.add("UI011", &place, "une tab_bar ne contient que des liens : ui.link(\"Accueil\" \"/\")".to_string());
            }
        }
        if node.kind == Kind::RichText && node.children.iter().any(|c| !matches!(c.kind, Kind::Span | Kind::Link)) {
            self.add("UI014", &place, "un rich_text ne contient que des textes, des ui.span et des ui.link".to_string());
        }
        if node.kind != Kind::RichText && node.children.iter().any(|c| c.kind == Kind::Span) {
            self.add("UI014", &place, "un ui.span, comme ui.bold, va dans ui.rich_text([..])".to_string());
        }
        let bar = |n: &Node| n.kind == Kind::NavBar;
        if (depth == 1 && bar(node)) || node.children.iter().skip(usize::from(depth == 1)).any(bar) {
            self.add("UI015", &place, "une nav_bar est le premier composant de l'écran, dans son ui.column".to_string());
        }
        if bar(node)
            && (node.children.len() > 4
                || node.children.iter().any(|c| !matches!(c.kind, Kind::Button | Kind::Link | Kind::Menu | Kind::Popover)))
        {
            self.add("UI015", &place, "une nav_bar contient au plus 4 boutons, liens, menus ou bulles".to_string());
        }
        if node.kind == Kind::Swipe && !(2..=4).contains(&node.children.len()) {
            self.add(
                "UI016",
                &place,
                "un swipe contient une ligne, puis un à trois boutons : ui.swipe(ligne [ui.button(\"Jeter\")])".to_string(),
            );
        }
        if node.kind == Kind::Swipe && node.children.iter().skip(1).any(|c| c.kind != Kind::Button) {
            self.add("UI016", &place, "derrière la ligne d'un swipe, il n'y a que des boutons".to_string());
        }
        let pull = |n: &Node| n.kind == Kind::Refresh;
        if (depth == 1 && pull(node)) || node.children.iter().skip(if depth == 1 { 2 } else { 0 }).any(pull) {
            self.add(
                "UI017",
                &place,
                "un refresh va en haut de l'écran : le premier de son ui.column, ou juste après la nav_bar".to_string(),
            );
        }
        if node.kind == Kind::Toast && depth != 2 {
            self.add("UI018", &place, "un toast va directement dans le premier composant de l'écran".to_string());
        }
        if node.kind == Kind::Dialog && (depth != 2 || std::mem::replace(&mut self.dialogs, true)) {
            self.add("UI012", &place, "une seule fenêtre dialog à la fois, directement dans le premier composant de l'écran".to_string());
        }
        if let (Kind::Slider, Some(low), Some(value), Some(high)) =
            (node.kind, node.number("low"), node.number("value"), node.number("high"))
            && !(low < high && (low..=high).contains(&value))
        {
            self.add("UI013", &place, format!("{value} n'est pas entre {low} et {high}, les bornes de ce slider"));
        }
        for (i, child) in node.children.iter().enumerate() {
            self.node(child, format!("{place} > {}[{i}]", child.kind.spec().name), depth + 1);
        }
    }

    fn value(&mut self, prop: &PropSpec, value: &Value, place: &str) {
        let wanted = match (prop.shape, value) {
            (Shape::Text { max, empty }, Value::Text(t)) => {
                let blank = t.trim().is_empty() && !empty;
                if blank {
                    Some("un texte qui n'est pas vide : c'est aussi ce que lit un lecteur d'écran".to_string())
                } else if t.chars().count() > max {
                    Some(format!("un texte d'au plus {max} caractères"))
                } else {
                    None
                }
            }
            (Shape::Text { .. }, _) => Some("un texte".to_string()),
            (Shape::Address, Value::Text(t)) if is_address(t) => None,
            (Shape::Address, _) => Some("une page comme /profil, un fichier du projet ou une adresse https://".to_string()),
            (Shape::Picture, Value::Text(t)) if is_picture(t) => None,
            (Shape::Picture, _) => Some("un fichier du projet, une adresse https:// ou une photo de device.photo".to_string()),
            (Shape::Sound, Value::Text(t)) if is_sound(t) => None,
            (Shape::Sound, _) => Some("un fichier du projet, une adresse https:// ou un son de device.record".to_string()),
            (Shape::Number(low, high), v) => match v.as_number() {
                Some(n) if (low..=high).contains(&n) => None,
                _ => Some(format!("un nombre de {low} à {high}")),
            },
            (Shape::Bool, Value::Bool(_)) => None,
            (Shape::Bool, _) => Some("true ou false".to_string()),
            (Shape::Answers, Value::List(all)) => answers(all).err(),
            (Shape::Answers, _) => Some("une liste de réponses, comme [[\"fr\" \"Français\"] [\"en\" \"English\"]]".to_string()),
            (Shape::Points, Value::List(all)) => points(all).err(),
            (Shape::Points, _) => Some("une liste de nombres, comme [[\"Lundi\" 12] [\"Mardi\" 8]]".to_string()),
            (Shape::Shapes, Value::List(all)) => shapes(all).err(),
            (Shape::Shapes, _) => Some("une liste de formes, comme [ui.disc(50 50 20)]".to_string()),
            (Shape::Items, Value::List(all)) => items(all).err(),
            (Shape::Items, _) => Some("une liste d'éléments, comme [[\"tarte\" \"Tarte aux pommes\"]]".to_string()),
            (Shape::Rows, Value::List(all)) => rows(all).err(),
            (Shape::Rows, _) => Some("une liste de lignes, comme [[\"Équipe\" \"Points\"] [\"Rouge\" 12]]".to_string()),
            (Shape::Choice(words), Value::Text(t)) if words.contains(&t.as_str()) => None,
            (Shape::Choice(words), _) => Some(format!("un de ces mots : {}", list(words.iter().copied()))),
        };
        if let Some(wanted) = wanted {
            self.add("UI004", place, format!("`{}` attend {wanted}", prop.name));
        }
    }
}
