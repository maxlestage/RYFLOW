//! Le code RYTHME d'une interface, vu composant par composant. Chaque `ui.button(...)` est
//! trouvé là où il est écrit, avec ses réglages ; le changer ne touche qu'à ses caractères.
//! Ce que l'éditeur ne comprend pas, une condition, une boucle, une fonction, reste tel quel.
//!
//! Rien n'est gardé entre deux changements : chaque opération relit le code.

mod edit;
mod parse;

pub use edit::{Edit, Place, Side, apply};
pub use parse::{Argument, Call, MARK, Rest, calls, mark};

use ryflow_ui_ir::{COMMON, Kind, PropSpec, Shape};
use serde_json::{Value, json};

/// Les paramètres de chaque constructeur, dans l'ordre : le nom de la propriété de chacun.
/// `*` est la liste de ce qu'il contient, `{}` l'enregistrement de ses réglages.
pub(crate) fn parameters(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Column | Kind::Row | Kind::Stack | Kind::Grid | Kind::GlassCard => &["{}", "*"],
        Kind::Scroll | Kind::Popover => &["label", "*"],
        Kind::NavBar | Kind::Dialog => &["title", "*"],
        Kind::TabBar | Kind::List | Kind::RichText => &["*"],
        Kind::Swipe => &["*", "*"],
        Kind::Refresh | Kind::More => &["label", "busy"],
        Kind::Heading | Kind::Paragraph => &["text"],
        Kind::Span => &["text", "style"],
        Kind::Badge | Kind::Toast => &["text", "tone"],
        Kind::Avatar => &["name", "source"],
        Kind::Button => &["label", "look"],
        Kind::Link => &["label", "to", "look"],
        Kind::Image | Kind::Video => &["source", "description"],
        Kind::Audio => &["label", "source"],
        Kind::Drawing => &["description", "width", "height", "shapes"],
        Kind::Field => &["label", "value"],
        Kind::Toggle => &["label", "on"],
        Kind::Choice => &["label", "options", "value"],
        Kind::Slider => &["label", "value", "low", "high"],
        Kind::Progress => &["label", "value"],
        Kind::Chart => &["label", "points"],
        Kind::Table => &["label", "rows"],
        Kind::Collection => &["label", "items"],
        Kind::Menu => &["label", "options", "look"],
    }
}

/// Le composant que construit cette fonction de `ryflow/ui`.
pub(crate) fn constructor(name: &str) -> Option<Kind> {
    Kind::ALL.into_iter().find(|k| k.spec().name == name)
}

/// Le code d'un composant neuf, prêt à être changé.
pub fn starter(kind: Kind) -> &'static str {
    match kind {
        Kind::Column => "ui.column({gap: 12} [ui.paragraph(\"Un texte\")])",
        Kind::Row => "ui.row({gap: 8} [ui.button(\"Un\") ui.button(\"Deux\" \"quiet\")])",
        Kind::Stack => {
            "ui.stack({} [ui.image(\"assets/image.webp\" \"Ce que montre l'image\") ui.badge(\"Nouveau\" \"accent\") |> ui.place(\"top-end\")])"
        }
        Kind::Grid => "ui.grid({min: 140 gap: 12} [ui.paragraph(\"Un\") ui.paragraph(\"Deux\")])",
        Kind::Scroll => {
            "ui.scroll(\"Une rangée\" [ui.glass_card({padding: 16} [ui.paragraph(\"Un\")]) ui.glass_card({padding: 16} [ui.paragraph(\"Deux\")])])"
        }
        Kind::GlassCard => "ui.glass_card({material: \"liquid\" padding: 16} [ui.heading(\"Une carte\") ui.paragraph(\"Son texte\")])",
        Kind::NavBar => "ui.nav_bar(\"Titre\" [])",
        Kind::TabBar => {
            "ui.tab_bar([ui.link(\"Accueil\" \"/\") |> ui.icon(\"home\") ui.link(\"Réglages\" \"/reglages\") |> ui.icon(\"settings\")])"
        }
        Kind::Heading => "ui.heading(\"Un titre\")",
        Kind::Paragraph => "ui.paragraph(\"Un texte\")",
        Kind::RichText => "ui.rich_text([\"Un texte \" ui.bold(\"important\") \".\"])",
        Kind::Span => "ui.span(\"Un morceau\")",
        Kind::Badge => "ui.badge(\"Nouveau\" \"accent\")",
        Kind::Avatar => "ui.avatar(\"Léa Martin\")",
        Kind::Button => "ui.button(\"Continuer\")",
        Kind::Link => "ui.link(\"Un lien\" \"/\")",
        Kind::Image => "ui.image(\"assets/image.webp\" \"Ce que montre l'image\")",
        Kind::Video => "ui.video(\"assets/video.mp4\" \"Ce que montre la vidéo\")",
        Kind::Audio => "ui.audio(\"Un son\" \"assets/son.mp3\")",
        Kind::Drawing => "ui.drawing(\"Un soleil\" 100 100 [ui.disc(50 50 30)])",
        Kind::Field => "ui.field(\"Votre nom\")",
        Kind::Toggle => "ui.toggle(\"Activé\" true)",
        Kind::Choice => "ui.choice(\"Taille\" [\"Petite\" \"Grande\"] \"Petite\")",
        Kind::Slider => "ui.slider(\"Volume\" 50 0 100)",
        Kind::Progress => "ui.progress(\"En cours\" 0.4)",
        Kind::Chart => "ui.chart(\"Cette semaine\" [[\"Lundi\" 3] [\"Mardi\" 5]])",
        Kind::Table => "ui.table(\"Scores\" [[\"Nom\" \"Points\"] [\"Léa\" 12]])",
        Kind::Collection => "ui.collection(\"Recettes\" [\"Tarte\" \"Soupe\"])",
        Kind::Menu => "ui.menu(\"Actions\" [\"Copier\" \"Effacer\"])",
        Kind::Popover => "ui.popover(\"En savoir plus\" [ui.paragraph(\"Une explication\")])",
        Kind::List => "ui.list([ui.paragraph(\"Un\") ui.paragraph(\"Deux\")])",
        Kind::Swipe => "ui.swipe(ui.paragraph(\"Glissez cette ligne\") [ui.button(\"Jeter\") |> ui.icon(\"trash\")])",
        Kind::More => "ui.more(\"Voir la suite\")",
        Kind::Toast => "ui.toast(\"C'est enregistré\")",
        Kind::Refresh => "ui.refresh(\"Actualiser\")",
        Kind::Dialog => "ui.dialog(\"Une question\" [ui.button(\"Oui\")])",
    }
}

/// Le catalogue, pour un éditeur : ce que chaque composant accepte, et son code de départ.
pub fn catalog() -> Value {
    let prop = |p: &PropSpec| {
        let mut out = json!({ "name": p.name, "required": p.required });
        let (shape, more) = match p.shape {
            Shape::Text { max, empty } => ("text", json!({ "max": max, "empty": empty })),
            Shape::Address => ("address", json!({})),
            Shape::Picture => ("picture", json!({})),
            Shape::Sound => ("sound", json!({})),
            Shape::Number(low, high) => ("number", json!({ "low": low, "high": high })),
            Shape::Bool => ("bool", json!({})),
            Shape::Choice(words) => ("choice", json!({ "words": words })),
            _ => ("code", json!({})),
        };
        out["shape"] = json!(shape);
        out["more"] = more;
        out
    };
    let all: Vec<Value> = Kind::ALL
        .iter()
        .map(|kind| {
            let spec = kind.spec();
            json!({
                "kind": spec.name,
                "children": spec.children,
                "events": spec.events,
                "props": spec.props.iter().chain(COMMON).map(prop).collect::<Vec<_>>(),
                "code": starter(*kind),
            })
        })
        .collect();
    json!(all)
}
