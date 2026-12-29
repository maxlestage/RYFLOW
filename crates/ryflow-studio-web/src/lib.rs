//! L'éditeur du Studio, dans un navigateur : le même code que `ryflow studio`, sans serveur.
//!
//! La page écrit une demande en JSON avec [`entree`], la lance avec [`demander`], et lit la
//! réponse avec [`sortie`]. Une réponse est `{"ok": ...}` ou `{"erreur": "..."}`.

use ryflow_core::{Error, MANIFEST_FILE, Manifest, Result, set_line};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::path::Path;

thread_local! {
    static IN: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
    static OUT: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

/// Un octet de la demande.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn entree(octet: u32) {
    IN.with_borrow_mut(|b| b.push(u8::try_from(octet).unwrap_or(b'?')));
}

/// Répond à la demande écrite, et rend la longueur de la réponse, en octets.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn demander() -> u32 {
    let asked = IN.with_borrow_mut(std::mem::take);
    let answer = match serde_json::from_slice(&asked).map_err(|e| Error::Invalid(e.to_string())).and_then(|v| handle(&v)) {
        Ok(value) => json!({ "ok": value }),
        Err(e) => json!({ "erreur": e.to_string() }),
    };
    let bytes = answer.to_string().into_bytes();
    let length = u32::try_from(bytes.len()).unwrap_or(0);
    OUT.with_borrow_mut(|b| *b = bytes);
    length
}

/// Un octet de la réponse.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
pub extern "C" fn sortie(rang: u32) -> u32 {
    OUT.with_borrow(|b| b.get(rang as usize).map_or(0, |o| u32::from(*o)))
}

/// Le projet neuf dont le thème part.
const PROJECT: &str = "format = 1\nryflow = \"0.1\"\n\n[app]\nid = \"app.studio\"\nname = \"Application\"\nversion = \"0.1.0\"\n";

fn handle(asked: &Value) -> Result<Value> {
    let text = |name: &str| asked.get(name).and_then(Value::as_str).unwrap_or_default();
    let manifest = |t: &str| Manifest::parse(if t.is_empty() { PROJECT } else { t }, Path::new(MANIFEST_FILE));
    let wrong = |e: serde_json::Error| Error::Invalid(e.to_string());
    match text("quoi") {
        "catalogue" => Ok(ryflow_editor::catalog()),
        "lire" => Ok(json!(ryflow_editor::calls(text("texte")))),
        "changer" => {
            let edit = serde_json::from_value(asked.get("geste").cloned().unwrap_or_default()).map_err(wrong)?;
            Ok(json!(ryflow_editor::apply(text("texte"), &edit)?))
        }
        // La fonction qui marque vient à la fin : les lignes des erreurs restent celles du code.
        "marquer" => Ok(json!(format!("{}\n\n{}\n", ryflow_editor::mark(text("texte"), text("chemin")), ryflow_editor::MARK))),
        "projet" => {
            let project = manifest(text("projet"))?;
            let css = ryflow_render_web::stylesheet(&project.theme);
            Ok(json!({ "theme": serde_json::to_value(&project.theme).map_err(wrong)?, "css": css }))
        }
        "theme" => {
            let before = text("projet");
            let value = asked.get("valeur").filter(|v| !v.is_null()).map(Value::to_string);
            let after = set_line(if before.is_empty() { PROJECT } else { before }, text("section"), text("cle"), value.as_deref());
            manifest(&after)?;
            Ok(json!(after))
        }
        other => Err(Error::Invalid(format!("« {other} » : demande inconnue"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ask(asked: &Value) -> Value {
        asked.to_string().bytes().for_each(|b| entree(u32::from(b)));
        let bytes: Vec<u8> = (0..demander()).filter_map(|i| u8::try_from(sortie(i)).ok()).collect();
        serde_json::from_slice(&bytes).unwrap_or_default()
    }

    #[test]
    fn une_demande_une_reponse() {
        let code = "use ryflow/ui\nfn view() = ui.column({} [\n  ui.heading(\"Été\")\n])\n";
        assert_eq!(ask(&json!({ "quoi": "lire", "texte": code }))["ok"][1]["kind"], "heading");
        let edit = json!({ "do": "text", "target": 1, "prop": "text", "value": "Hiver" });
        assert!(ask(&json!({ "quoi": "changer", "texte": code, "geste": edit }))["ok"].as_str().is_some_and(|t| t.contains("\"Hiver\"")));
        assert!(
            ask(&json!({ "quoi": "marquer", "texte": code, "chemin": "src/app.ry" }))["ok"]
                .as_str()
                .is_some_and(|t| t.contains("_ici(\"src/app.ry:1\" ui.heading("))
        );
        let themed = ask(&json!({ "quoi": "theme", "projet": "", "section": "theme.light", "cle": "accent", "valeur": "#c2185b" }));
        let css = ask(&json!({ "quoi": "projet", "projet": themed["ok"] }));
        assert!(css["ok"]["css"].as_str().is_some_and(|t| t.contains("#c2185b")) && css["ok"]["theme"]["light"]["accent"] == "#c2185b");
        assert!(ask(&json!({ "quoi": "theme", "projet": "", "section": "theme", "cle": "radius", "valeur": 900 }))["erreur"].is_string());
        assert!(ask(&json!({ "quoi": "rien" }))["erreur"].is_string());
    }
}
