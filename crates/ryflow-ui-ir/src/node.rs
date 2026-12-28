use crate::check::{self, Problem};
use crate::{Kind, advice, rythme};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Une interface entière, vérifiée : elle ne s'obtient qu'en la lisant ou en
/// la vérifiant, et ce qui la reçoit peut s'y fier.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
pub struct Document {
    root: Node,
}

/// Un composant et ce qu'il contient.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node {
    /// Son genre.
    pub kind: Kind,
    /// Son nom, unique dans l'écran, pour les tests et l'éditeur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Ses propriétés.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub props: BTreeMap<String, Value>,
    /// Ses événements, et l'action que chacun lance.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub events: BTreeMap<String, Action>,
    /// Ce qu'il contient, dans l'ordre.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub children: Vec<Node>,
}

/// Ce qu'un événement demande à l'application : `"ajouter"`, ou
/// `["supprimer", 3]` avec la valeur qui va avec.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "RawAction", into = "RawAction")]
pub struct Action {
    /// Son nom.
    pub name: String,
    /// Ce qu'elle concerne, s'il y a lieu.
    pub value: Option<Value>,
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum RawAction {
    Name(String),
    With(String, Value),
}

impl From<RawAction> for Action {
    fn from(raw: RawAction) -> Action {
        match raw {
            RawAction::Name(name) => Action { name, value: None },
            RawAction::With(name, value) => Action { name, value: Some(value) },
        }
    }
}

impl From<Action> for RawAction {
    fn from(action: Action) -> RawAction {
        match action.value {
            None => RawAction::Name(action.name),
            Some(value) => RawAction::With(action.name, value),
        }
    }
}

/// La valeur d'une propriété.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(from = "Raw", untagged)]
pub enum Value {
    /// Vrai ou faux.
    Bool(bool),
    /// Un nombre entier.
    Int(i64),
    /// Un nombre à virgule. Un nombre rond est toujours un [`Value::Int`].
    Float(f64),
    /// Un texte.
    Text(String),
    /// Plusieurs valeurs.
    List(Vec<Value>),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Raw {
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    List(Vec<Value>),
}

impl From<Raw> for Value {
    fn from(raw: Raw) -> Value {
        match raw {
            Raw::Bool(b) => Value::Bool(b),
            Raw::Int(i) => Value::Int(i),
            Raw::Float(f) => Value::from(f),
            Raw::Text(t) => Value::Text(t),
            Raw::List(l) => Value::List(l),
        }
    }
}

impl From<f64> for Value {
    fn from(f: f64) -> Value {
        // Au-delà de 2^53, un f64 ne distingue plus deux entiers voisins.
        if f.fract() == 0.0 && f.abs() <= 9_007_199_254_740_992.0 { Value::Int(f as i64) } else { Value::Float(f) }
    }
}

impl From<&str> for Value {
    fn from(text: &str) -> Value {
        Value::Text(text.to_string())
    }
}

impl Value {
    /// Le nombre, entier ou non.
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Value::Int(i) => Some(*i as f64),
            Value::Float(f) => Some(*f),
            _ => None,
        }
    }

    /// La valeur, écrite en RYTHME.
    pub fn to_rythme(&self) -> String {
        rythme::value(self)
    }

    /// La valeur et le texte d'une réponse.
    pub(crate) fn as_answer(&self) -> Option<(&str, &str)> {
        match self {
            Value::List(pair) => match pair.as_slice() {
                [Value::Text(value), Value::Text(label)] => Some((value, label)),
                _ => None,
            },
            _ => None,
        }
    }

    /// Le texte.
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Value::Text(t) => Some(t),
            _ => None,
        }
    }
}

impl Node {
    /// Un composant sans propriété.
    pub fn new(kind: Kind) -> Node {
        Node { kind, id: None, props: BTreeMap::new(), events: BTreeMap::new(), children: Vec::new() }
    }

    /// Le même, avec une propriété.
    #[must_use]
    pub fn with(mut self, name: &str, value: impl Into<Value>) -> Node {
        self.props.insert(name.to_string(), value.into());
        self
    }

    /// Une propriété en texte, vide si elle manque.
    pub fn text(&self, name: &str) -> &str {
        self.props.get(name).and_then(Value::as_text).unwrap_or_default()
    }

    /// Les réponses d'un choix : la valeur, puis ce qu'on lit.
    pub fn answers(&self) -> Vec<(&str, &str)> {
        let Some(Value::List(all)) = self.props.get("options") else { return Vec::new() };
        all.iter().filter_map(Value::as_answer).collect()
    }

    /// Les éléments d'une collection : la clé, le titre, le texte et l'image.
    pub fn items(&self) -> Vec<[&str; 4]> {
        let Some(Value::List(all)) = self.props.get("items") else { return Vec::new() };
        all.iter().filter_map(Value::as_item).collect()
    }

    /// Les nombres d'un graphique : leur nom, puis leur valeur.
    pub fn points(&self) -> Vec<(&str, f64)> {
        let Some(Value::List(all)) = self.props.get("points") else { return Vec::new() };
        all.iter().filter_map(Value::as_point).collect()
    }

    /// Les lignes d'un tableau, celle des colonnes d'abord.
    pub fn rows(&self) -> Vec<&[Value]> {
        let Some(Value::List(all)) = self.props.get("rows") else { return Vec::new() };
        all.iter().filter_map(|row| if let Value::List(cells) = row { Some(&cells[..]) } else { None }).collect()
    }

    /// La fenêtre ouverte par-dessus cet écran, si ce composant en est le premier.
    pub fn dialog(&self) -> Option<&Node> {
        self.children.iter().find(|c| c.kind == Kind::Dialog)
    }

    /// Une propriété en nombre.
    pub fn number(&self, name: &str) -> Option<f64> {
        self.props.get(name).and_then(Value::as_number)
    }
}

impl Value {
    /// Un élément d'une collection : quatre textes.
    pub(crate) fn as_item(&self) -> Option<[&str; 4]> {
        match self {
            Value::List(parts) => match &parts[..] {
                [Value::Text(key), Value::Text(title), Value::Text(text), Value::Text(image)] => Some([key, title, text, image]),
                _ => None,
            },
            _ => None,
        }
    }

    /// Un nombre et son nom : `["Lundi", 12]`.
    pub(crate) fn as_point(&self) -> Option<(&str, f64)> {
        match self {
            Value::List(pair) => match &pair[..] {
                [Value::Text(name), number] => Some((name, number.as_number()?)),
                _ => None,
            },
            _ => None,
        }
    }

    /// Cette valeur en JSON, sur une ligne.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }
}

impl Document {
    /// Les événements de l'écran, dans l'ordre, et le composant de chacun ;
    /// ceux qu'on ne peut pas toucher n'y sont pas.
    pub fn events(&self) -> Vec<(&Node, &str, &Action)> {
        fn walk<'a>(n: &'a Node, found: &mut Vec<(&'a Node, &'a str, &'a Action)>) {
            if n.props.get("disabled") != Some(&Value::Bool(true)) {
                found.extend(n.events.iter().map(|(event, action)| (n, event.as_str(), action)));
            }
            n.children.iter().for_each(|c| walk(c, found));
        }
        let mut found = Vec::new();
        walk(&self.root, &mut found);
        found
    }

    /// Les adresses de ses liens, dans l'ordre.
    pub fn links(&self) -> Vec<&str> {
        fn walk<'a>(n: &'a Node, found: &mut Vec<&'a str>) {
            if n.kind == Kind::Link {
                found.push(n.text("to"));
            }
            n.children.iter().for_each(|c| walk(c, found));
        }
        let mut found = Vec::new();
        walk(&self.root, &mut found);
        found
    }

    /// Vérifie un arbre : le document, ou tous ses problèmes.
    pub fn new(root: Node) -> Result<Document, Vec<Problem>> {
        let problems = check::check(&root);
        if problems.is_empty() { Ok(Document { root }) } else { Err(problems) }
    }

    /// Lit et vérifie un arbre écrit en JSON.
    pub fn from_json(json: &str) -> Result<Document, Vec<Problem>> {
        let root = serde_json::from_str(json).map_err(|e| vec![Problem::unreadable(&e)])?;
        Document::new(root)
    }

    /// Le document en JSON, toujours écrit de la même façon.
    pub fn to_json(&self) -> String {
        // Des clés en texte et des nombres finis : cette écriture n'échoue pas.
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Le code RYTHME de cette interface : une expression qui redonne le
    /// même document. `prefix` est le nom du module, comme `ui`.
    pub fn to_rythme(&self, prefix: &str) -> String {
        rythme::write(&self.root, prefix)
    }

    /// Des conseils : l'interface marche, mais pourrait mieux servir.
    pub fn advice(&self) -> Vec<Problem> {
        advice::advice(&self.root)
    }

    /// Le premier composant.
    pub fn root(&self) -> &Node {
        &self.root
    }

    /// Le nombre de composants.
    pub fn len(&self) -> usize {
        fn count(n: &Node) -> usize {
            1 + n.children.iter().map(count).sum::<usize>()
        }
        count(&self.root)
    }

    /// Un document a toujours au moins un composant.
    pub fn is_empty(&self) -> bool {
        false
    }
}
