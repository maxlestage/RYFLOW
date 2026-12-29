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
        (r#"{"kind":"dialog","props":{"title":"a"}}"#, "UI012"),
        (r#"{"kind":"column","children":[{"kind":"dialog","props":{"title":"a"}},{"kind":"dialog","props":{"title":"b"}}]}"#, "UI012"),
        (r#"{"kind":"progress","props":{"label":"a","value":2}}"#, "UI004"),
        (r#"{"kind":"slider","props":{"label":"a","value":11,"low":0,"high":10}}"#, "UI013"),
        (r#"{"kind":"chart","props":{"label":"a","points":[["a",-1]]}}"#, "UI004"),
        (r#"{"kind":"chart","props":{"label":"a","points":[]}}"#, "UI004"),
        (r#"{"kind":"drawing","props":{"description":"a","width":9,"height":9,"shapes":[["disc",1,1,-1,"accent"]]}}"#, "UI004"),
        (r#"{"kind":"drawing","props":{"description":"a","width":9,"height":9,"shapes":[["disc",1,1,1,"red;}"]]}}"#, "UI004"),
        (r#"{"kind":"drawing","props":{"description":"a","width":9,"height":9,"shapes":[["polygon",[[1,1],[2]],"text"]]}}"#, "UI004"),
        (
            r#"{"kind":"drawing","props":{"description":"a","width":9,"height":9,"shapes":[["blob",[[1,1],[2,2]],["fade","accent","red","down"]]]}}"#,
            "UI004",
        ),
        (
            r#"{"kind":"drawing","props":{"description":"a","width":9,"height":9,"shapes":[["curve",[[1,1],[2,2]],1,["fade","accent","text","down"]]]}}"#,
            "UI004",
        ),
        (r#"{"kind":"drawing","props":{"description":"a","width":9,"height":0,"shapes":[]}}"#, "UI004"),
        (r#"{"kind":"image","props":{"source":"data:image/svg+xml;base64,AAAA","description":""}}"#, "UI004"),
        (r#"{"kind":"image","props":{"source":"data:image/jpeg;base64,A\"B","description":""}}"#, "UI004"),
        (r#"{"kind":"link","props":{"label":"a","to":"data:image/jpeg;base64,AAAA"}}"#, "UI004"),
        (r#"{"kind":"badge","props":{"text":"a","animate":"danse"}}"#, "UI004"),
        (r#"{"kind":"badge","props":{"text":"a","animate":"rise","delay":60}}"#, "UI004"),
        (r#"{"kind":"avatar","props":{"name":"a","source":"javascript:x"}}"#, "UI004"),
        (r#"{"kind":"nav_bar","props":{"title":"a"}}"#, "UI015"),
        (r#"{"kind":"column","children":[{"kind":"row"},{"kind":"nav_bar","props":{"title":"a"}}]}"#, "UI015"),
        (r#"{"kind":"column","children":[{"kind":"nav_bar","props":{"title":"a"},"children":[{"kind":"row"}]}]}"#, "UI015"),
        (r#"{"kind":"rich_text","children":[{"kind":"row"}]}"#, "UI014"),
        (r#"{"kind":"column","children":[{"kind":"span","props":{"text":"a"}}]}"#, "UI014"),
        (r#"{"kind":"button","props":{"label":"a","icon":"dragon"}}"#, "UI004"),
        (r#"{"kind":"table","props":{"label":"a","rows":[]}}"#, "UI004"),
        (r#"{"kind":"table","props":{"label":"a","rows":[["a","b"],["c"]]}}"#, "UI004"),
        (r#"{"kind":"table","props":{"label":"a","rows":[["a"],[true]]}}"#, "UI004"),
        (r#"{"kind":"collection","props":{"label":"a","items":[["a","A","",""],["a","B","",""]]}}"#, "UI004"),
        (r#"{"kind":"collection","props":{"label":"a","items":[["a"," ","",""]]}}"#, "UI004"),
        (r#"{"kind":"collection","props":{"label":"a","items":[["a","A","","javascript:a"]]}}"#, "UI004"),
        (r#"{"kind":"collection","props":{"label":"a","items":[["a","A"]]}}"#, "UI004"),
        (r#"{"kind":"menu","props":{"label":"a","options":[]}}"#, "UI004"),
        (r#"{"kind":"slider","props":{"label":"a","value":5,"low":5,"high":5}}"#, "UI013"),
        (r#"{"kind":"choice","props":{"label":"a","value":"","options":[]}}"#, "UI004"),
        (r#"{"kind":"choice","props":{"label":"a","value":"","options":["a"]}}"#, "UI004"),
        (r#"{"kind":"choice","props":{"label":"a","value":"","options":[["a",1]]}}"#, "UI004"),
        (r#"{"kind":"choice","props":{"label":"a","value":"","options":[["a"," "]]}}"#, "UI004"),
        (r#"{"kind":"choice","props":{"label":"a","value":"","options":[["a","b"],["a","c"]]}}"#, "UI004"),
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
fn un_contenant_garde_ses_reglages_en_rythme() {
    let json =
        r#"{"kind":"popover","props":{"label":"a","icon":"info","compact":true},"children":[{"kind":"badge","props":{"text":"b"}}]}"#;
    let written = Document::from_json(json).map(|d| d.to_rythme("ui"));
    assert_eq!(written.as_deref(), Ok("ui.popover(\"a\" [\n  ui.badge(\"b\")\n]) |> ui.icon(\"info\") |> ui.compact(true)"));
}

#[test]
fn catalogue_coherent() {
    for kind in Kind::ALL {
        let spec = kind.spec();
        assert_eq!(serde_json::to_value(kind).ok(), Some(spec.name.into()));
        // Un composant qui en contient d'autres a des arguments, ou des options, pas les deux.
        assert!(!spec.children || spec.props.iter().all(|p| p.after || p.required == spec.props[0].required), "{}", spec.name);
        // Des arguments au choix se donnent dans l'ordre : au plus un, le dernier.
        assert!(spec.children || spec.props.iter().filter(|p| !p.after).rev().skip(1).all(|p| p.required), "{}", spec.name);
    }
}

#[test]
fn conseils() {
    let advice = |json: &str| Document::from_json(json).map(|d| d.advice().iter().map(|a| a.code).collect::<Vec<_>>());
    let bad = r#"{"kind":"glass_card","children":[{"kind":"glass_card","children":[{"kind":"glass_card"}]},{"kind":"button","props":{"label":"a"}},
        {"kind":"link","props":{"label":"Lire","to":"/a"}},{"kind":"link","props":{"label":"Lire","to":"/b"}}]}"#;
    assert_eq!(advice(bad), Ok(vec!["UI101", "UI104", "UI102", "UI103"]));
    // Un verre sur un verre se place bien ; c'est le troisième qui gêne.
    let pair = r#"{"kind":"glass_card","children":[{"kind":"heading","props":{"text":"a"}},{"kind":"glass_card"}]}"#;
    assert_eq!(advice(pair), Ok(vec![]));
    let menu = r#"{"kind":"column","children":[{"kind":"heading","props":{"text":"a"}},{"kind":"menu","props":{"label":"a","options":[["b","B"]]}}]}"#;
    assert_eq!(advice(menu), Ok(vec!["UI102"]));
    assert_eq!(advice(r#"{"kind":"column","children":[{"kind":"heading","props":{"text":"a"}}]}"#), Ok(vec![]));
}

#[test]
fn une_action_porte_sa_valeur() {
    let json = r#"{"kind":"button","props":{"label":"a"},"events":{"press":["supprimer",3]}}"#;
    let read = Document::from_json(json);
    assert_eq!(read.as_ref().map(|d| d.to_rythme("ui")), Ok("ui.button(\"a\") |> ui.on_press(\"supprimer\" 3)".to_string()));
    assert_eq!(read.map(|d| Document::from_json(&d.to_json()).as_ref() == Ok(&d)), Ok(true));
    assert_eq!(codes(r#"{"kind":"button","props":{"label":"a"},"events":{"press":["a",{"b":1}]}}"#), ["UI001"]);
}

#[test]
fn un_champ_se_recrit_avec_ses_reglages() {
    let json = r#"{"kind":"field","props":{"label":"a","kind":"date","error":"b","disabled":true},"events":{"change":"c"}}"#;
    let read = Document::from_json(json);
    let code = "ui.field(\"a\") |> ui.kind(\"date\") |> ui.error(\"b\") |> ui.disabled(true) |> ui.on_change(\"c\")";
    assert_eq!(read.as_ref().map(|d| d.to_rythme("ui")), Ok(code.to_string()));
    // Ce qu'on ne peut pas toucher ne lance rien.
    assert_eq!(read.map(|d| d.events().len()), Ok(0));
}

#[test]
fn une_fenetre_et_un_choix_se_recrivent() {
    let json = r#"{"kind":"column","children":[{"kind":"dialog","props":{"title":"a"},"events":{"close":"non"},"children":[
        {"kind":"choice","props":{"label":"b","options":[["x","X"]],"value":"x"}}]}]}"#;
    let read = Document::from_json(json);
    let code = "ui.column({} [\n  ui.dialog(\"a\" [\n    ui.choice(\"b\" [[\"x\" \"X\"]] \"x\")\n  ]) |> ui.on_close(\"non\")\n])";
    assert_eq!(read.as_ref().map(|d| d.to_rythme("ui")), Ok(code.to_string()));
    // Rien ne la ferme : ni bouton, ni on_close.
    let codes = |json: &str| Document::from_json(json).map(|d| d.advice().iter().map(|a| a.code).collect::<Vec<_>>());
    assert_eq!(codes(json), Ok(vec!["UI101", "UI105"]));
}
