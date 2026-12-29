use crate::catalog::COMMON;
use crate::{Node, Value};

/// Le code RYTHME d'un arbre : les fonctions de `ryflow/ui`, une par composant.
pub(crate) fn write(root: &Node, prefix: &str) -> String {
    let mut out = String::new();
    node(&mut out, root, prefix, 0);
    out
}

fn node(out: &mut String, n: &Node, prefix: &str, depth: usize) {
    let spec = n.kind.spec();
    let mut arguments: Vec<String> =
        spec.props.iter().filter(|p| !p.after && (!spec.children || p.required)).filter_map(|p| n.props.get(p.name)).map(value).collect();
    if spec.children && spec.props.iter().any(|p| !p.required && !p.after) {
        let options: Vec<String> = spec
            .props
            .iter()
            .filter(|p| !p.required && !p.after)
            .filter_map(|p| n.props.get(p.name).map(|v| format!("{}: {}", p.name, value(v))))
            .collect();
        arguments.push(format!("{{{}}}", options.join(" ")));
    }
    out.push_str(&format!("{prefix}.{}({}", spec.name, arguments.join(" ")));
    if spec.children {
        out.push_str(if arguments.is_empty() { "[" } else { " [" });
        for child in &n.children {
            out.push('\n');
            out.push_str(&"  ".repeat(depth + 1));
            node(out, child, prefix, depth + 1);
        }
        if !n.children.is_empty() {
            out.push('\n');
            out.push_str(&"  ".repeat(depth));
        }
        out.push(']');
    }
    out.push(')');
    for prop in spec.props.iter().chain(COMMON).filter(|p| p.after) {
        if let Some(v) = n.props.get(prop.name) {
            out.push_str(&format!(" |> {prefix}.{}({})", prop.name, value(v)));
        }
    }
    for (event, action) in &n.events {
        let with = action.value.as_ref().map(|v| format!(" {}", value(v))).unwrap_or_default();
        out.push_str(&format!(" |> {prefix}.on_{event}({}{with})", text(&action.name)));
    }
    if let Some(id) = &n.id {
        out.push_str(&format!(" |> {prefix}.named({})", text(id)));
    }
}

pub(crate) fn value(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Int(i) => i.to_string(),
        Value::Float(f) => f.to_string(),
        Value::Text(t) => text(t),
        Value::List(all) => format!("[{}]", all.iter().map(value).collect::<Vec<_>>().join(" ")),
    }
}

/// Un texte entre guillemets ; `{` ouvrirait une expression.
fn text(t: &str) -> String {
    let mut out = String::from("\"");
    for c in t.chars() {
        match c {
            '"' | '\\' | '{' | '}' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
