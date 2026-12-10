//! Changing the values on an approval card before the yes (#145), as AnythingLLM's e-mail cards:
//! recipient, subject, text, a file name, a date. The yes then covers exactly the changed
//! arguments, once (#24); the model's original arguments never run. The change is the owner's own
//! words for this one action and goes into the action log as „Freigabe mit Änderung“ (#23).
//!
//! Only top-level text, numbers and yes/no can be changed; nested values stay as the model wrote
//! them. Changed values are checked against the tool's input schema (type, required, enum). Vault
//! placeholders stay placeholders: a changed value may keep the placeholders it had, never gain
//! one, so an edit cannot carry a vault value to another target.

use aiscraft_core::{Error, Result};
use serde_json::{Map, Value};

use crate::{Approval, Ctx, EditField};

/// At most this many values can be changed on one card.
const MAX_FIELDS: usize = 20;
/// A changed text is at most this long.
const MAX_CHARS: usize = 100_000;
/// Old and new values in the log and the note for the model are cut to this.
const SHORT: usize = 60;

/// The changed arguments, and what changed: for the action log (with the names) and for the
/// model (as the model wrote them, with the placeholders of „Namen schützen“).
#[derive(Debug, Clone)]
pub(crate) struct Edited {
    pub arguments: Value,
    pub changes: String,
    pub note: String,
}

/// Whether a connector's calls may be changed on the card. Computer use works on a window that
/// was checked as it was, the own computer's commands are checked before they are asked for,
/// and schedules and tasks plan work: these stay as asked.
fn offered(conn_id: &str) -> bool {
    ![crate::computer::ID, crate::sandbox::ID, crate::sandbox::browser::ID, crate::tools::APP_ID].contains(&conn_id)
}

/// The values the card offers to change: top-level text, numbers and yes/no.
pub(crate) fn editable(conn_id: &str, args: &Value, schema: &Value) -> Vec<EditField> {
    if !offered(conn_id) {
        return Vec::new();
    }
    let Some(o) = args.as_object() else { return Vec::new() };
    let mut out: Vec<EditField> = Vec::new();
    for (key, _) in o.iter().filter(|(_, v)| v.is_string() || v.is_number() || v.is_boolean()).take(MAX_FIELDS) {
        let mut label = crate::highlights::field_label(key, schema);
        if out.iter().any(|f| f.label == label) {
            label = format!("{label} ({})", crate::highlights::clean(key));
        }
        out.push(EditField { key: key.clone(), label });
    }
    out
}

/// The `{{vault:…}}` placeholders in a value.
fn placeholders(v: &Value) -> Vec<String> {
    let Some(s) = v.as_str() else { return Vec::new() };
    let mut out = Vec::new();
    let mut rest = s;
    while let Some(start) = rest.find("{{vault:") {
        let after = rest.get(start..).unwrap_or("");
        let end = after.find("}}").map(|e| e + 2).unwrap_or(after.len());
        out.push(after.get(..end).unwrap_or("").to_string());
        rest = after.get(end..).unwrap_or("");
    }
    out
}

fn short(v: &Value) -> String {
    let s = match v {
        Value::String(s) => s.clone(),
        Value::Bool(b) => (if *b { "ja" } else { "nein" }).to_string(),
        other => other.to_string(),
    };
    let s = crate::highlights::clean(&s);
    if s.chars().count() > SHORT { format!("{}…", s.chars().take(SHORT - 1).collect::<String>()) } else { s }
}

/// The JSON types the schema allows for a value, else the type of the model's value.
fn types(prop: Option<&Value>, original: &Value) -> Vec<String> {
    match prop.and_then(|p| p.get("type")) {
        Some(Value::String(t)) => vec![t.clone()],
        Some(Value::Array(a)) => a.iter().filter_map(Value::as_str).map(str::to_string).collect(),
        _ => vec![
            match original {
                Value::Bool(_) => "boolean",
                Value::Number(n) if n.is_f64() => "number",
                Value::Number(_) => "integer",
                _ => "string",
            }
            .to_string(),
        ],
    }
}

fn fits(t: &str, v: &Value) -> bool {
    match t {
        "string" => v.is_string(),
        "integer" => v.is_i64() || v.is_u64(),
        "number" => v.is_number(),
        "boolean" => v.is_boolean(),
        "null" => v.is_null(),
        _ => true,
    }
}

fn type_words(t: &str) -> &'static str {
    match t {
        "integer" => "eine ganze Zahl",
        "number" => "eine Zahl",
        "boolean" => "ja oder nein",
        "null" => "leer",
        _ => "ein Text",
    }
}

/// Check the owner's changes against the card and the tool's schema. `Ok(None)`: nothing
/// actually changed, the yes covers the original arguments.
pub(crate) fn apply(c: &Ctx, a: &Approval, schema: &Value, edits: &Map<String, Value>) -> Result<Option<Edited>> {
    if edits.len() > MAX_FIELDS {
        return Err(Error::invalid(format!("Höchstens {MAX_FIELDS} Werte lassen sich auf einmal ändern.")));
    }
    let Some(original) = a.arguments.as_object() else {
        return Err(Error::invalid("Bei dieser Aktion lassen sich die Werte nicht ändern."));
    };
    let required: Vec<&str> = schema.get("required").and_then(Value::as_array).map(|r| r.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
    let mut new = original.clone();
    for (key, v) in edits {
        let Some(field) = a.editable.iter().find(|f| &f.key == key) else {
            return Err(Error::invalid(if a.editable.is_empty() {
                "Bei dieser Aktion lassen sich die Werte nicht ändern; erlaube sie, wie sie ist, oder lehne ab.".to_string()
            } else {
                format!("„{}“ lässt sich hier nicht ändern.", crate::highlights::clean(key))
            }));
        };
        let label = &field.label;
        let old = original.get(key).unwrap_or(&Value::Null);
        let prop = schema.get("properties").and_then(|p| p.get(key));
        let allowed = types(prop, old);
        if !allowed.iter().any(|t| fits(t, v)) {
            let want = allowed.iter().map(|t| type_words(t)).collect::<Vec<_>>().join(" oder ");
            return Err(Error::invalid(format!("„{label}“ muss {want} sein.")));
        }
        if let Some(s) = v.as_str() {
            if s.chars().count() > MAX_CHARS {
                return Err(Error::invalid(format!("„{label}“ ist länger als {MAX_CHARS} Zeichen.")));
            }
            if s.trim().is_empty() && required.contains(&key.as_str()) {
                return Err(Error::invalid(format!("„{label}“ darf nicht leer sein.")));
            }
        }
        if let Some(choices) = prop.and_then(|p| p.get("enum")).and_then(Value::as_array)
            && !choices.contains(v)
        {
            let list = choices.iter().take(10).map(short).collect::<Vec<_>>().join(", ");
            return Err(Error::invalid(format!("„{label}“ muss einer dieser Werte sein: {list}.")));
        }
        // Vault values stay where they were: a changed value keeps its placeholders or drops
        // them, it never gains one (that would send a secret to a target nobody checked).
        let had = placeholders(old);
        if placeholders(v).iter().any(|p| !had.contains(p)) {
            return Err(Error::invalid(format!(
                "„{label}“: Tresor-Platzhalter lassen sich beim Ändern nicht hinzufügen. Nur die Platzhalter, die schon darin standen, bleiben erlaubt."
            )));
        }
        new.insert(key.clone(), v.clone());
    }
    let new = Value::Object(new);
    if new == a.arguments {
        return Ok(None);
    }
    // Local files (#25): the changed path is checked again, as the original was.
    if crate::local_files::is_tool(&a.tool) {
        let shown = crate::privacy::reveal_value(c, &a.conversation_id, &new);
        crate::local_files::prepare(c, &a.tool, &shown, true).map_err(Error::invalid)?;
    }
    let (old_shown, new_shown) = (crate::privacy::reveal_value(c, &a.conversation_id, &a.arguments), crate::privacy::reveal_value(c, &a.conversation_id, &new));
    let (mut changes, mut note) = (Vec::new(), Vec::new());
    for f in &a.editable {
        let (before, after) = (a.arguments.get(&f.key), new.get(&f.key));
        if before == after {
            continue;
        }
        let pair = |o: &Value, k: &str| o.get(k).map(short).unwrap_or_default();
        changes.push(format!("{}: „{}“ → „{}“", f.label, pair(&old_shown, &f.key), pair(&new_shown, &f.key)));
        note.push(format!("{}: „{}“ → „{}“", f.label, before.map(short).unwrap_or_default(), after.map(short).unwrap_or_default()));
    }
    // The note stands before the marked tool result: its values must not open or close it (#165).
    let note = format!(
        "Die Person hat vor ihrer Freigabe Werte geändert; ausgeführt wurde ihre Fassung, nicht deine: {}. Das ist so gewollt; nicht mit den alten Werten wiederholen.",
        crate::tools::defang(&note.join(" · "))
    );
    Ok(Some(Edited { arguments: new, changes: changes.join(" · "), note }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use serde_json::json;

    #[test]
    fn placeholders_are_found_and_short_values_cut() {
        assert_eq!(super::placeholders(&json!("a {{vault:x.password}} b {{vault:y}}")), ["{{vault:x.password}}", "{{vault:y}}"]);
        assert_eq!(super::placeholders(&json!("{{vault:offen")), ["{{vault:offen"]);
        assert!(super::short(&json!("x".repeat(500))).ends_with('…'));
        assert_eq!(super::short(&json!(true)), "ja");
    }

    #[test]
    fn only_scalar_top_level_values_of_ordinary_connectors_are_editable() {
        let args = json!({"to": "a@b.de", "cc": "c@d.de", "count": 2, "urgent": true, "meta": {"x": 1}, "list": [1]});
        let f = super::editable("k1", &args, &json!({}));
        let mut keys: Vec<&str> = f.iter().map(|f| f.key.as_str()).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["cc", "count", "to", "urgent"]);
        let mut labels: Vec<&str> = f.iter().filter(|f| f.key == "to" || f.key == "cc").map(|f| f.label.as_str()).collect();
        labels.sort_unstable();
        assert!(labels == ["An", "An (to)"] || labels == ["An", "An (cc)"], "two fields never share a label: {labels:?}");
        assert!(super::editable(crate::computer::ID, &args, &json!({})).is_empty());
        assert!(super::editable(crate::sandbox::ID, &args, &json!({})).is_empty());
        assert!(super::editable(crate::tools::APP_ID, &args, &json!({})).is_empty());
    }
}
