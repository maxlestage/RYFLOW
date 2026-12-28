use crate::{Kind, Node, Problem};
use std::collections::HashMap;

/// Les conseils d'une interface, qui n'empêchent rien.
pub(crate) fn advice(root: &Node) -> Vec<Problem> {
    let mut found = Advisor::default();
    found.node(root, root.kind.spec().name.to_string(), false);
    if !found.titled {
        let message = "aucun titre : un lecteur d'écran s'en sert pour se repérer, ajoutez ui.heading ou ui.nav_bar".to_string();
        found.advice.insert(0, Problem { code: "UI101", place: String::new(), message });
    }
    found.advice
}

fn has_button(n: &Node) -> bool {
    n.kind == Kind::Button || n.children.iter().any(has_button)
}

#[derive(Default)]
struct Advisor<'a> {
    advice: Vec<Problem>,
    titled: bool,
    links: HashMap<&'a str, &'a str>,
}

impl<'a> Advisor<'a> {
    fn add(&mut self, code: &'static str, place: &str, message: String) {
        self.advice.push(Problem { code, place: place.to_string(), message });
    }

    fn node(&mut self, n: &'a Node, place: String, in_glass: bool) {
        match n.kind {
            Kind::Heading | Kind::NavBar => self.titled = true,
            Kind::Button if n.events.is_empty() => {
                self.add("UI102", &place, "ce bouton ne lance rien : ajoutez |> ui.on_press(\"action\")".to_string());
            }
            Kind::Menu if n.events.is_empty() => {
                self.add("UI102", &place, "ce menu ne lance rien : ajoutez |> ui.on_change(\"action\")".to_string());
            }
            Kind::Popover if n.children.is_empty() => {
                self.add("UI102", &place, "cette bulle est vide : donnez-lui des composants, comme ui.paragraph(\"…\")".to_string());
            }
            Kind::Link => {
                let (label, to) = (n.text("label"), n.text("to"));
                if *self.links.entry(label).or_insert(to) != to {
                    self.add("UI103", &place, format!("un autre lien « {label} » mène ailleurs : donnez-leur des noms différents"));
                }
            }
            Kind::GlassCard if in_glass => {
                self.add("UI104", &place, "du verre dans du verre coûte cher à dessiner et se lit mal : préférez ui.column".to_string());
            }
            Kind::Dialog if !n.events.contains_key("close") || !has_button(n) => {
                let message = "cette fenêtre peut retenir quelqu'un : ajoutez |> ui.on_close(\"action\"), et un bouton pour la fermer";
                self.add("UI105", &place, message.to_string());
            }
            _ => {}
        }
        let in_glass = in_glass || n.kind == Kind::GlassCard;
        for (i, child) in n.children.iter().enumerate() {
            self.node(child, format!("{place} > {}[{i}]", child.kind.spec().name), in_glass);
        }
    }
}
