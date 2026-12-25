//! Interactive answers (#321, beta, off by default): the model writes a program in OpenUI Lang
//! ([`aiscraft_openui`]) in an ```` ```openui ```` block, the UI draws it with its own components.
//!
//! The program is model output, and so are the words on its buttons. A click sends them as a
//! visible message ([`send`]) marked [`FROM_INTERFACE`]: the trust check never reads it as the
//! owner's words, so no button can grant a permission, and memory, writing style and schedule
//! ideas leave it out. Programs cannot call tools; `Query` and `Mutation` are not taught.

use aiscraft_core::{ActivityStep, Error, FROM_INTERFACE, Message, Result, Role};
use serde_json::{Value, json};

use crate::Ctx;
use crate::commands::{CommandSpec, req_str};

/// The language note is about 2000 tokens: models with less context than this do not get it.
const MIN_WINDOW: u64 = 16_000;
/// Limits of one click's message, in characters.
const MAX_TEXT: usize = 2_000;
const MAX_LABEL: usize = 200;
const MAX_VALUE: usize = 5_000;
const MAX_FIELDS: usize = 50;

/// What goes into the system prompt when the beta is on and the model has room for it.
pub(crate) fn prompt_note(c: &Ctx, backend_id: &str, model_id: &str) -> Option<String> {
    (c.state().settings.openui && crate::room::window(c, backend_id, model_id) >= MIN_WINDOW).then(aiscraft_openui::chat::prompt)
}

/// Whether a text may hold a program (cheap test before parsing).
pub fn has_program(text: &str) -> bool {
    text.contains("```openui")
}

/// An answer as text to read outside the chat (copy, export, document, reading aloud).
pub fn readable(text: &str) -> String {
    if has_program(text) { aiscraft_openui::chat::with_programs_as_markdown(text) } else { text.to_string() }
}

/// Whether a click in an interactive answer wrote this message.
pub fn is_from_interface(m: &Message) -> bool {
    m.role == Role::User && m.activity.iter().any(|s| s.label == FROM_INTERFACE)
}

pub(crate) fn from_interface_step() -> ActivityStep {
    ActivityStep { label: FROM_INTERFACE.into(), done: true, ..Default::default() }
}

pub(crate) static COMMANDS: &[CommandSpec] = &[CommandSpec {
    id: "openui.send",
    label: "Aus einer interaktiven Antwort senden",
    group: "Chat",
    shortcut: None,
    params: "message_id: string (die Antwort mit der Oberfläche), text: string (höchstens 2000 Zeichen), fields?: [{label: string, value: string}] (höchstens 50)",
    palette: false,
    run: |c, p| Box::pin(send(c, p)),
}];

fn capped(v: Option<&Value>, what: &str, max: usize) -> Result<String> {
    let s = v.and_then(Value::as_str).ok_or_else(|| Error::invalid(format!("{what} muss Text sein")))?.trim();
    if s.chars().count() > max {
        return Err(Error::invalid(format!("{what} ist zu lang (höchstens {max} Zeichen)")));
    }
    Ok(s.to_string())
}

/// The message of a click: the button's text, then every filled field on its own line, so the
/// person sees all that was sent.
async fn send(c: Ctx, p: Value) -> Result<Value> {
    let mid = req_str(&p, "message_id")?;
    let text = capped(p.get("text"), "text", MAX_TEXT)?;
    if text.is_empty() {
        return Err(Error::invalid("text fehlt"));
    }
    let fields = match p.get("fields") {
        None | Some(Value::Null) => &[][..],
        Some(Value::Array(a)) if a.len() <= MAX_FIELDS => a.as_slice(),
        Some(_) => return Err(Error::invalid(format!("fields muss eine Liste mit höchstens {MAX_FIELDS} Feldern sein"))),
    };
    let mut lines = Vec::new();
    for f in fields {
        let label = capped(f.get("label"), "label", MAX_LABEL)?;
        let value = capped(f.get("value"), "value", MAX_VALUE)?;
        if !value.is_empty() {
            lines.push(format!("{}: {value}", label.split_whitespace().collect::<Vec<_>>().join(" ")));
        }
    }
    {
        let state = c.state();
        if !state.settings.openui {
            return Err(Error::invalid("Interaktive Antworten sind ausgeschaltet (Einstellungen › Fähigkeiten)."));
        }
        let conv = state.current.as_ref().ok_or_else(|| Error::invalid("Kein Chat offen"))?;
        if state.is_generating(conv) {
            return Err(Error::invalid("Die Antwort läuft noch. Bitte warten, dann klicken."));
        }
        if !state.messages.iter().any(|m| m.id == mid && m.role == Role::Assistant && has_program(&m.content)) {
            return Err(Error::not_found("Keine Antwort mit einer Oberfläche gefunden"));
        }
    }
    let message = if lines.is_empty() { text } else { format!("{text}\n\n{}", lines.join("\n")) };
    let sent = crate::chat::send_from_interface(c, message.clone()).await?;
    Ok(json!({"text": message, "sent": sent}))
}
