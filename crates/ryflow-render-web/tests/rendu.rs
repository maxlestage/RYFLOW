//! Le rendu Web : du HTML sémantique, et rien qui s'échappe d'un texte.

use ryflow_core::Style;
use ryflow_render_web::{Page, page};
use ryflow_ui_ir::{Document, Kind, Node, Problem};

fn html(root: Node) -> Result<String, Vec<Problem>> {
    Ok(page(
        &Document::new(root)?,
        &Page {
            title: "A & <b>",
            description: "Une \"phrase\"",
            site: "https://a.fr/b/",
            language: "fr",
            theme: Some("dark"),
            mode: None,
            accent: None,
            glass: None,
            style: Style::default(),
            servers: &[],
            live: None,
            kept: None,
        },
    ))
}

#[test]
fn semantique() -> Result<(), Vec<Problem>> {
    let mut root = Node::new(Kind::Column).with("gap", 8.0);
    root.children = vec![
        Node::new(Kind::Heading).with("text", "Un"),
        Node::new(Kind::Heading).with("text", "Deux"),
        Node { id: Some("envoyer".into()), ..Node::new(Kind::Button).with("label", "Envoyer") },
        Node::new(Kind::Field).with("label", "Nom"),
    ];
    let html = html(root)?;
    for part in [
        "<html lang=\"fr\" data-theme=\"dark\">",
        "<title>A &amp; &lt;b&gt;</title>",
        "<div class=\"r-column\" style=\"--gap:8\"><h1 tabindex=\"-1\">Un</h1><h2>Deux</h2>",
        "<button type=\"button\" id=\"envoyer\">Envoyer</button>",
        "<div class=\"r-field\"><label>Nom<input name=\"champ_1\"></label></div>",
    ] {
        assert!(html.contains(part), "{part}\n{html}");
    }
    Ok(())
}

#[test]
fn textes_echappes() -> Result<(), Vec<Problem>> {
    let mut root = Node::new(Kind::Column);
    root.children = vec![
        Node::new(Kind::Paragraph).with("text", "</p><script>alert(1)</script>"),
        Node::new(Kind::Image).with("source", "a.png?\"onerror=\"x").with("description", "\" onload=\"x"),
    ];
    let html = html(root)?;
    assert!(!html.contains("<script") && !html.contains("\" onload") && !html.contains("\"onerror"), "{html}");
    Ok(())
}

#[test]
fn chaque_icone_a_son_dessin() {
    let style = include_str!("../src/style.css");
    for name in ryflow_ui_ir::ICONS {
        assert!(style.contains(&format!("[data-icon={name}]{{--icone:url(")), "{name}");
    }
}
