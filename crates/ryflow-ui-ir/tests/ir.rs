//! L'UI IR : lecture, vérification, écriture.

use ryflow_ui_ir::{Document, Kind, MAX_DEPTH, Node, Value};

fn codes(json: &str) -> Vec<&'static str> {
    match Document::from_json(json) {
        Ok(_) => Vec::new(),
        Err(problems) => problems.iter().map(|p| p.code).collect(),
    }
}

#[test]
fn chaque_probleme_a_son_code() {
    for (json, code) in [
        ("3", "UI001"),
        (r#"{"kind":"fusee"}"#, "UI001"),
        (r#"{"kind":"column","couleur":1}"#, "UI001"),
        (r#"{"kind":"column","props":{"gpa":1}}"#, "UI002"),
        (r#"{"kind":"heading"}"#, "UI003"),
        (r#"{"kind":"button","props":{"label":" "}}"#, "UI004"),
        (r#"{"kind":"column","props":{"gap":-1}}"#, "UI004"),
        (r#"{"kind":"column","props":{"align":"left"}}"#, "UI004"),
        (r#"{"kind":"toggle","props":{"label":"a","on":1}}"#, "UI004"),
        (r#"{"kind":"heading","props":{"text":"a"},"events":{"press":"x"}}"#, "UI005"),
        (r#"{"kind":"button","props":{"label":"a"},"events":{"press":"alert(1)"}}"#, "UI006"),
        (r#"{"kind":"column","id":"a b"}"#, "UI006"),
        (r#"{"kind":"column","id":"a","children":[{"kind":"row","id":"a"}]}"#, "UI007"),
        (r#"{"kind":"heading","props":{"text":"a"},"children":[{"kind":"row"}]}"#, "UI010"),
        (r#"{"kind":"tab_bar","children":[{"kind":"link","props":{"label":"a","to":"/"}}]}"#, "UI011"),
        (r#"{"kind":"column","children":[{"kind":"tab_bar","children":[{"kind":"row"}]}]}"#, "UI011"),
    ] {
        assert_eq!(codes(json), [code], "{json}");
    }
}

#[test]
fn adresses_dangereuses_refusees() {
    let link = |to: &str| Document::new(Node::new(Kind::Link).with("label", "a").with("to", to)).is_ok();
    for ok in ["/", "/profil?a=b:c", "assets/a.png", "#haut", "https://exemple.fr/a"] {
        assert!(link(ok), "{ok}");
    }
    for wrong in [
        "",
        "javascript:alert(1)",
        "JavaScript:x",
        "data:text/html,x",
        "//ailleurs.fr",
        "/\\ailleurs",
        "http://x.fr",
        "../secret",
        "a b",
        "https://",
    ] {
        assert!(!link(wrong), "{wrong}");
    }
}

#[test]
fn profondeur_limitee() {
    let nest = |n: usize| (1..n).fold(Node::new(Kind::Column), |inner, _| Node { children: vec![inner], ..Node::new(Kind::Column) });
    assert!(Document::new(nest(MAX_DEPTH)).is_ok());
    assert!(Document::new(nest(MAX_DEPTH + 1)).is_err());
    // La limite de la lecture du JSON est plus haute que la nôtre.
    let deepest = Document::new(nest(MAX_DEPTH)).map(|d| d.to_json()).unwrap_or_default();
    assert!(Document::from_json(&deepest).is_ok());
}

#[test]
fn json_aller_retour_et_nombres_ronds() {
    let json = r#"{"kind":"glass_card","props":{"blur":20.0,"opacity":0.5},"children":[{"kind":"paragraph","props":{"text":""}}]}"#;
    let first = Document::from_json(json);
    assert!(first.is_ok());
    if let Ok(first) = first {
        assert_eq!(first.root().props.get("blur"), Some(&Value::Int(20)));
        assert_eq!(Document::from_json(&first.to_json()), Ok(first.clone()));
        assert_eq!(first.to_rythme("ui"), "ui.glass_card({blur: 20 opacity: 0.5} [\n  ui.paragraph(\"\")\n])");
        assert_eq!(first.len(), 2);
    }
}

#[test]
fn catalogue_coherent() {
    for kind in Kind::ALL {
        let spec = kind.spec();
        assert_eq!(serde_json::to_value(kind).ok(), Some(spec.name.into()));
        assert!(!(spec.children && spec.props.iter().any(|p| p.required)), "{}", spec.name);
        // Des arguments au choix se donnent dans l'ordre : au plus un, le dernier.
        assert!(spec.children || spec.props.iter().rev().skip(1).all(|p| p.required), "{}", spec.name);
    }
}

#[test]
fn conseils() {
    let advice = |json: &str| Document::from_json(json).map(|d| d.advice().iter().map(|a| a.code).collect::<Vec<_>>());
    let bad = r#"{"kind":"glass_card","children":[{"kind":"glass_card"},{"kind":"button","props":{"label":"a"}},
        {"kind":"link","props":{"label":"Lire","to":"/a"}},{"kind":"link","props":{"label":"Lire","to":"/b"}}]}"#;
    assert_eq!(advice(bad), Ok(vec!["UI101", "UI104", "UI102", "UI103"]));
    assert_eq!(advice(r#"{"kind":"column","children":[{"kind":"heading","props":{"text":"a"}}]}"#), Ok(vec![]));
}

#[test]
fn une_action_porte_sa_valeur() {
    let json = r#"{"kind":"button","props":{"label":"a"},"events":{"press":["supprimer",3]}}"#;
    let read = Document::from_json(json);
    assert_eq!(read.as_ref().map(|d| d.to_rythme("ui")), Ok("ui.button(\"a\") |> ui.on_press(\"supprimer\" 3)".to_string()));
    assert_eq!(read.map(|d| Document::from_json(&d.to_json()).as_ref() == Ok(&d)), Ok(true));
    assert_eq!(codes(r#"{"kind":"button","props":{"label":"a"},"events":{"press":["a",[1]]}}"#), ["UI001"]);
}
