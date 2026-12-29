//! Changer un composant ne change que lui.

use ryflow_editor::{Edit, Place, Side, apply, calls};
use std::error::Error;

type Outcome = Result<(), Box<dyn Error>>;

const APP: &str = r#"# Un écran.
use ryflow/ui

fn init() = {n: 0}

# ui.button("pas ici")
fn view(etat) = ui.column({gap: 16} [
  ui.heading("Bonjour {ui.badge("non")}")
  # La carte
  ui.glass_card({material: "liquid" ..verre padding: 8 + 8} [
    ui.paragraph("Un \"texte\"") |> ui.animate("rise")
    ui.button("Oui") |> ui.icon("check")
      |> ui.on_press("oui" etat.n)
    ..(if etat.n > 2 then [ui.badge("Plus de deux")] else [])
  ])
  ui.list(etat.tous |> map(fn(x) = ui.paragraph(x)))
  if etat.n == 0 then ui.button("Un") else ui.button("Deux" "quiet")
])
"#;

fn rank(source: &str, kind: &str) -> Result<usize, Box<dyn Error>> {
    calls(source).iter().position(|c| c.kind == kind).ok_or_else(|| kind.into())
}

#[test]
fn chaque_composant_est_trouve() -> Outcome {
    let all = calls(APP);
    let kinds: Vec<&str> = all.iter().map(|c| c.kind.as_str()).collect();
    assert_eq!(kinds, ["column", "heading", "glass_card", "paragraph", "button", "badge", "list", "paragraph", "button", "button"]);
    let movable: Vec<bool> = all.iter().map(|c| c.movable).collect();
    assert_eq!(movable, [false, true, true, true, true, false, true, false, false, false]);
    assert_eq!(all[1].arguments[0].text, None, "un titre calculé n'est pas un texte simple");
    assert_eq!(
        all[2].arguments.iter().map(|a| (a.prop.as_str(), a.code.as_str())).collect::<Vec<_>>(),
        [("material", "\"liquid\""), ("padding", "8 + 8")]
    );
    assert_eq!(all[3].arguments[0].text.as_deref(), Some("Un \"texte\""));
    assert_eq!(all[4].rest.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), ["icon", "on_press"]);
    assert_eq!((all[4].parent, all[4].line, all[6].children.is_none()), (Some(2), 12, true));
    assert!(calls("fn view() = 1").is_empty() && calls("use ryflow/ui as x\nfn view() = x.badge(\"a\")").len() == 1);
    Ok(())
}

fn set(prop: &str, value: Option<&str>, kind: &str, from: &str, to: &str) -> Outcome {
    let edit = Edit::Set { target: rank(APP, kind)?, prop: prop.to_string(), value: value.map(str::to_string) };
    let after = apply(APP, &edit)?;
    assert_eq!(after, APP.replacen(from, to, 1), "{prop}");
    Ok(())
}

#[test]
fn un_reglage_change_seul() -> Outcome {
    set("gap", Some("24"), "column", "{gap: 16}", "{gap: 24}")?;
    set("gap", None, "column", "{gap: 16}", "{}")?;
    set("padding", None, "glass_card", " padding: 8 + 8", "")?;
    set("blur", Some("20"), "glass_card", "8 + 8}", "8 + 8 blur: 20}")?;
    set("look", Some("\"quiet\""), "button", "ui.button(\"Oui\")", "ui.button(\"Oui\" \"quiet\")")?;
    set("icon", Some("\"star\""), "button", "\"check\"", "\"star\"")?;
    set("icon", None, "button", " |> ui.icon(\"check\")", "")?;
    set("compact", Some("true"), "button", "\"oui\" etat.n)", "\"oui\" etat.n) |> ui.compact()")?;
    set("on_press", Some("\"non\""), "button", "\"oui\" etat.n", "\"non\"")?;
    set("animate", None, "paragraph", " |> ui.animate(\"rise\")", "")?;
    let text = Edit::Text { target: rank(APP, "paragraph")?, prop: "text".to_string(), value: "{a}\n\"b\"".to_string() };
    assert!(apply(APP, &text)?.contains(r#"ui.paragraph("\{a\}\n\"b\"")"#));
    for (kind, prop, value) in [
        ("column", "gap", "1} [])"),
        ("column", "gap", "\"a"),
        ("column", "danse", "1"),
        ("button", "label", ""),
        ("heading", "on_press", "\"a\""),
    ] {
        let value = Some(value.to_string()).filter(|v| !v.is_empty());
        assert!(apply(APP, &Edit::Set { target: rank(APP, kind)?, prop: prop.to_string(), value }).is_err(), "{kind} {prop}");
    }
    Ok(())
}

#[test]
fn un_composant_se_deplace_avec_ce_qui_le_suit() -> Outcome {
    let button = rank(APP, "button")?;
    let up = apply(APP, &Edit::Move { target: button, at: Place { target: rank(APP, "heading")?, side: Side::Before } })?;
    let kinds = |s: &str| calls(s).iter().map(|c| c.kind.clone()).collect::<Vec<_>>().join(" ");
    assert!(kinds(&up).starts_with("column button heading glass_card paragraph badge list"), "{up}");
    assert!(up.contains("|> ui.on_press(\"oui\" etat.n)") && up.contains("# La carte\n"));
    let heading = rank(APP, "heading")?;
    let down = apply(APP, &Edit::Move { target: heading, at: Place { target: rank(APP, "glass_card")?, side: Side::Inside } })?;
    assert!(kinds(&down).starts_with("column glass_card paragraph button badge heading list"), "{down}");
    // Aller et revenir ne perd rien.
    let back = apply(
        &down,
        &Edit::Move { target: rank(&down, "heading")?, at: Place { target: rank(&down, "glass_card")?, side: Side::Before } },
    )?;
    assert_eq!(kinds(&back), kinds(APP));
    let card = rank(APP, "glass_card")?;
    assert!(apply(APP, &Edit::Move { target: card, at: Place { target: button, side: Side::After } }).is_err(), "pas dans lui-même");
    assert!(apply(APP, &Edit::Remove { target: rank(APP, "badge")? }).is_err(), "écrit par du code");
    assert!(!apply(APP, &Edit::Remove { target: card })?.contains("Un \\\"texte"));
    let twice = apply(APP, &Edit::Duplicate { target: button })?;
    assert_eq!(twice.matches("ui.icon(\"check\")").count(), 2);
    let added = apply(APP, &Edit::Insert { kind: "slider".to_string(), at: Place { target: 0, side: Side::Inside } })?;
    assert!(added.contains("ui.slider(\"Volume\" 50 0 100)\n])"), "{added}");
    assert!(apply(APP, &Edit::Wrap { target: heading })?.contains("[ui.heading(\"Bonjour {ui.badge(\"non\")}\")])"));
    Ok(())
}
