//! Le rendu Web de RYFLOW : l'UI IR en HTML sémantique et en CSS.
//!
//! Cette première version dessine un écran. Les événements sont écrits dans
//! la page (`data-press`, `data-change`) ; le runtime de la phase 2 les
//! branchera.

use ryflow_ui_ir::{Document, Kind, Node, Value};
use std::fmt::Write;

const STYLE: &str = include_str!("style.css");

/// Ce qui entoure l'écran.
#[derive(Debug, Clone, Copy)]
pub struct Page<'a> {
    /// Le titre de la page.
    pub title: &'a str,
    /// Le code de sa langue.
    pub language: &'a str,
    /// `light`, `dark`, ou rien pour suivre l'appareil.
    pub theme: Option<&'a str>,
}

/// Une page HTML entière, sans aucun fichier à côté.
pub fn page(document: &Document, page: &Page<'_>) -> String {
    let mut body = String::new();
    let mut writer = Writer { out: &mut body, titled: false, inputs: 0 };
    writer.node(document.root());
    let theme = page.theme.map(|t| format!(" data-theme=\"{}\"", escape(t))).unwrap_or_default();
    format!(
        "<!doctype html>\n<html lang=\"{}\"{theme}>\n<head>\n<meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1, viewport-fit=cover\">\n<title>{}</title>\n<style>\n{STYLE}</style>\n</head>\n<body>\n<main>\n{body}\n</main>\n</body>\n</html>\n",
        escape(page.language),
        escape(page.title),
    )
}

/// Un texte sans danger dans du HTML, entre balises comme entre guillemets.
pub fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

struct Writer<'a> {
    out: &'a mut String,
    titled: bool,
    inputs: usize,
}

impl Writer<'_> {
    fn node(&mut self, n: &Node) {
        let more = attributes(n);
        let text = |name: &str| escape(n.text(name));
        match n.kind {
            Kind::Column => self.container("r-column", n, &more),
            Kind::Row => self.container("r-row", n, &more),
            Kind::GlassCard => self.container("r-glass", n, &more),
            Kind::Heading => {
                // Un seul titre principal par page : le premier.
                let tag = if std::mem::replace(&mut self.titled, true) { "h2" } else { "h1" };
                self.put(&format!("<{tag}{more}>{}</{tag}>", text("text")));
            }
            Kind::Paragraph => self.put(&format!("<p{more}>{}</p>", text("text"))),
            Kind::Button => self.put(&format!("<button type=\"button\"{more}>{}</button>", text("label"))),
            Kind::Link => self.put(&format!("<a href=\"{}\"{more}>{}</a>", text("to"), text("label"))),
            Kind::Image => self.put(&format!("<img src=\"{}\" alt=\"{}\"{more}>", text("source"), text("description"))),
            Kind::Field => {
                self.inputs += 1;
                let name = n.id.clone().unwrap_or_else(|| format!("champ_{}", self.inputs));
                self.put(&format!("<label>{}<input name=\"{}\"{more}></label>", text("label"), escape(&name)));
            }
            Kind::Toggle => {
                let on = if n.props.get("on") == Some(&Value::Bool(true)) { " checked" } else { "" };
                self.put(&format!(
                    "<label class=\"r-toggle\">{}<input type=\"checkbox\" role=\"switch\"{on}{more}></label>",
                    text("label")
                ));
            }
        }
    }

    fn put(&mut self, html: &str) {
        self.out.push_str(html);
    }

    fn container(&mut self, class: &str, n: &Node, more: &str) {
        self.put(&format!("<div class=\"{class}\"{more}>"));
        for child in &n.children {
            self.node(child);
        }
        self.put("</div>");
    }
}

/// Le nom, les événements et les réglages d'un composant.
fn attributes(n: &Node) -> String {
    let mut out = String::new();
    if let Some(id) = &n.id {
        let _ = write!(out, " id=\"{}\"", escape(id));
    }
    for (event, action) in &n.events {
        let _ = write!(out, " data-{}=\"{}\"", escape(event), escape(action));
    }
    for name in ["align", "material"] {
        if n.props.contains_key(name) {
            let _ = write!(out, " data-{name}=\"{}\"", escape(n.text(name)));
        }
    }
    let style: Vec<String> =
        ["gap", "padding", "radius", "blur", "opacity"].iter().filter_map(|name| n.number(name).map(|v| format!("--{name}:{v}"))).collect();
    if !style.is_empty() {
        let _ = write!(out, " style=\"{}\"", style.join(";"));
    }
    out
}
