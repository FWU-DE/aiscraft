//! Answer cards (#150): lists, comparisons, schedules and choices the model writes as
//! ```` ```aiscraft-card ```` blocks ([`aiscraft_core::cards`]). The UI draws them; a choice is
//! answered with `chat.pick`, which sends the picked option as the owner's own message.
//!
//! A card is model output: its options are not the owner's words until the owner picks one
//! (rule 2.7). A choice counts as answered only when a later owner message is exactly one of its
//! options; then it stays visible, read-only.

use aiscraft_core::cards::{ChoiceCard, answered, choices};
use aiscraft_core::{Error, Message, Result, Role};
use serde_json::{Value, json};

use crate::Ctx;
use crate::commands::{CommandSpec, req_str};

/// What the model learns about cards, in the system prompt of backends that take one (not
/// AIS.chat, whose prompt is set on the server). Short on purpose.
pub const CARD_NOTE: &str = "Antwortkarten: Wenn es hilft, zeige eine Liste, einen Vergleich, einen Zeitplan (z. B. Stundenablauf) oder eine kurze Auswahl als Karte, in einem ```aiscraft-card-Codeblock mit genau einem JSON-Objekt, Texte kurz und einzeilig:\n\
{\"type\":\"list\",\"title\":\"…\",\"items\":[{\"title\":\"…\",\"detail\":\"…\",\"link\":\"https://…\"}]} (1–20 Einträge)\n\
{\"type\":\"comparison\",\"title\":\"…\",\"columns\":[\"A\",\"B\"],\"rows\":[{\"label\":\"Merkmal\",\"values\":[\"…\",\"…\"]}]} (2–4 Spalten, 1–12 Zeilen)\n\
{\"type\":\"schedule\",\"title\":\"…\",\"items\":[{\"time\":\"08:00–08:10\",\"title\":\"…\",\"detail\":\"…\"}]}\n\
{\"type\":\"choice\",\"title\":\"Frage?\",\"options\":[{\"label\":\"…\",\"detail\":\"…\"}]} (2–6 Optionen; die gewählte Option kommt als Nachricht der Person zurück)\n\
Links nur https, http oder mailto. Keine Karte, wenn normaler Text genügt.";

/// A choice card of an answer, as the chat shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ChoiceState {
    pub card: ChoiceCard,
    /// The option a later owner message is exactly.
    pub answered: Option<usize>,
    /// Whether it can still be picked: not answered and no owner message after the answer.
    pub open: bool,
}

/// The choice cards of answer `message_id` in `messages` (one branch of a chat, in order).
pub fn choice_states(messages: &[Message], message_id: &str) -> Vec<ChoiceState> {
    let Some(at) = messages.iter().position(|m| m.id == message_id && m.role == Role::Assistant) else { return Vec::new() };
    let Some(answer) = messages.get(at) else { return Vec::new() };
    if !has_cards(&answer.content) {
        return Vec::new();
    }
    // Only the owner's own messages count, never a tool result or another answer.
    let later: Vec<&str> = messages.get(at + 1..).unwrap_or(&[]).iter().filter(|m| m.role == Role::User).map(|m| m.content.as_str()).collect();
    choices(&answer.content)
        .into_iter()
        .map(|card| {
            let picked = answered(&card.options, later.iter().copied());
            ChoiceState { open: picked.is_none() && later.is_empty(), answered: picked, card }
        })
        .collect()
}

/// Whether a text may hold a card (cheap test before parsing).
pub fn has_cards(text: &str) -> bool {
    text.contains(aiscraft_core::cards::CARD_LANGUAGE)
}

pub(crate) static COMMANDS: &[CommandSpec] = &[CommandSpec {
    id: "chat.pick",
    label: "Option einer Auswahlkarte wählen",
    group: "Chat",
    shortcut: None,
    params: "message_id: string (die Antwort mit der Karte), option: number (ab 0), card?: number (welche Auswahlkarte der Antwort, ab 0)",
    palette: false,
    run: |c, p| Box::pin(pick(c, p)),
}];

/// The owner picks an option: its label goes out as their message.
async fn pick(c: Ctx, p: Value) -> Result<Value> {
    let mid = req_str(&p, "message_id")?;
    let option = p.get("option").and_then(Value::as_u64).ok_or_else(|| Error::invalid("option fehlt (Nummer ab 0)"))?;
    let card = p.get("card").map(|v| v.as_u64().ok_or_else(|| Error::invalid("card muss eine Nummer ab 0 sein"))).transpose()?.unwrap_or(0);
    let state = c.state();
    let conv = state.current.clone().ok_or_else(|| Error::invalid("Kein Chat offen"))?;
    if state.is_generating(&conv) {
        return Err(Error::invalid("Die Antwort läuft noch. Bitte warten, dann wählen."));
    }
    // Names as the owner sees them, so the pick reads like a typed answer (#55).
    let shown = crate::privacy::shown_messages(&c, &state);
    drop(state);
    if !shown.iter().any(|m| m.id == mid && m.role == Role::Assistant) {
        return Err(Error::not_found("Antwort nicht gefunden"));
    }
    let states = choice_states(&shown, &mid);
    let s = usize::try_from(card).ok().and_then(|k| states.get(k)).ok_or_else(|| Error::not_found("Diese Antwort hat keine solche Auswahlkarte"))?;
    let label = usize::try_from(option)
        .ok()
        .and_then(|k| s.card.options.get(k))
        .map(|o| o.label.trim().to_string())
        .ok_or_else(|| Error::invalid(format!("Diese Auswahl hat nur {} Optionen", s.card.options.len())))?;
    if let Some(k) = s.answered {
        let was = s.card.options.get(k).map(|o| o.label.as_str()).unwrap_or("");
        return Err(Error::invalid(format!("Diese Auswahl ist schon beantwortet: „{was}“")));
    }
    if !s.open {
        return Err(Error::invalid("Der Chat ist schon weitergegangen. Bitte die Antwort selbst schreiben."));
    }
    let sent = crate::chat::send(c, label.clone(), Vec::new()).await?;
    Ok(json!({"picked": label, "option": option, "card": card, "sent": sent}))
}
