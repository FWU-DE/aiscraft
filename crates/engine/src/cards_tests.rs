//! Answer cards (#150): the model learns the format where the app writes the system prompt, a
//! choice is answered by the owner's pick (`chat.pick`) or an exact own message, and exports show
//! cards as Markdown.

use serde_json::{Value, json};

use crate::cards::choice_states;
use crate::chatux_tests::{engine_with, last_chat_request};

const CARD: &str =
    "{\"type\":\"choice\",\"title\":\"Welche Niveaustufe?\",\"options\":[{\"label\":\"Grundlegend\"},{\"label\":\"Erweitert\",\"detail\":\"mit Transfer\"}]}";

/// The first request gets an answer with a choice card, every later one a plain answer.
fn asks(req: &str) -> Vec<Value> {
    if req.matches("\"role\":\"user\"").count() <= 1 {
        let text = format!("Gern. Wähle bitte:\n\n```aiscraft-card\n{CARD}\n```");
        vec![json!({"choices":[{"delta":{"content": text}}]})]
    } else {
        vec![json!({"choices":[{"delta":{"content":"Gut, dann so."}}]})]
    }
}

fn card_answer(engine: &crate::Engine) -> String {
    engine.state().messages.iter().find(|m| m.content.contains("aiscraft-card")).map(|m| m.id.clone()).unwrap()
}

#[test]
fn the_model_learns_the_card_format_where_the_app_writes_the_prompt() {
    let (engine, seen) = engine_with(asks);
    engine.call("chat.send", json!({"text": "Ein Arbeitsblatt zur Bruchrechnung"})).unwrap();
    let req = last_chat_request(&seen, "Bruchrechnung");
    assert!(req.contains("aiscraft-card") && req.contains("\\\"type\\\":\\\"choice\\\""), "the system prompt names the format: {req}");
}

/// `chat.pick` sends the option's label as the owner's message and answers the card once.
#[test]
fn picking_an_option_sends_it_as_the_owners_message() {
    let (engine, seen) = engine_with(asks);
    engine.call("chat.send", json!({"text": "Ein Arbeitsblatt zur Bruchrechnung"})).unwrap();
    let mid = card_answer(&engine);
    let states = choice_states(&engine.state().messages, &mid);
    assert_eq!(states.len(), 1);
    assert!(states[0].open && states[0].answered.is_empty());

    // Hostile and wrong params are refused without sending anything.
    for bad in [
        json!({}),
        json!({"message_id": mid}),
        json!({"message_id": mid, "option": 9}),
        json!({"message_id": mid, "option": -1}),
        json!({"message_id": mid, "option": 0, "card": 3}),
        json!({"message_id": "gibt-es-nicht", "option": 0}),
        json!({"message_id": mid, "option": "1"}),
        // A single choice takes one option only (#225).
        json!({"message_id": mid, "options": [0, 1]}),
        json!({"message_id": mid, "options": []}),
        json!({"message_id": mid, "options": "0"}),
    ] {
        assert!(engine.call("chat.pick", bad.clone()).is_err(), "{bad}");
    }
    assert_eq!(engine.state().messages.len(), 2, "nothing was sent");

    let r = engine.call("chat.pick", json!({"message_id": mid, "option": 1})).unwrap();
    assert_eq!(r["picked"], "Erweitert");
    let msgs = engine.state().messages.clone();
    let user = msgs.iter().rev().find(|m| m.role == aiscraft_core::Role::User).unwrap();
    assert_eq!(user.content, "Erweitert", "the label is the owner's message, nothing of the card");
    assert!(last_chat_request(&seen, "Erweitert").contains("Gut") || msgs.last().unwrap().content == "Gut, dann so.");
    let states = choice_states(&msgs, &mid);
    assert_eq!(states[0].answered, vec![1]);
    assert!(!states[0].open, "answered cards stay visible, read-only");
    let again = engine.call("chat.pick", json!({"message_id": mid, "option": 0})).unwrap_err();
    assert!(again.to_string().contains("schon beantwortet"), "{again}");
    assert_eq!(engine.state().messages.iter().filter(|m| m.role == aiscraft_core::Role::User).count(), 2, "one pick, one message");
}

/// A card counts as answered only when a later owner message is exactly an option.
#[test]
fn a_card_is_answered_only_by_an_exact_owner_message() {
    let (engine, _) = engine_with(asks);
    engine.call("chat.send", json!({"text": "Ein Arbeitsblatt zur Bruchrechnung"})).unwrap();
    let mid = card_answer(&engine);
    engine.call("chat.send", json!({"text": "Lieber etwas ganz anderes"})).unwrap();
    let states = choice_states(&engine.state().messages, &mid);
    assert!(states[0].answered.is_empty(), "an own answer does not pick an option");
    assert!(!states[0].open, "the chat went on: no pick any more");
    assert!(engine.call("chat.pick", json!({"message_id": mid, "option": 0})).is_err());

    // Typed exactly (spaces around ignored), it counts as the pick.
    let (engine, _) = engine_with(asks);
    engine.call("chat.send", json!({"text": "Ein Arbeitsblatt zur Bruchrechnung"})).unwrap();
    let mid = card_answer(&engine);
    engine.call("chat.send", json!({"text": " Grundlegend "})).unwrap();
    assert_eq!(choice_states(&engine.state().messages, &mid)[0].answered, vec![0]);
}

#[test]
fn exports_show_cards_as_markdown() {
    let (engine, _) = engine_with(asks);
    engine.call("chat.send", json!({"text": "Ein Arbeitsblatt zur Bruchrechnung"})).unwrap();
    let md = engine.call("chat.export", json!({"format": "markdown"})).unwrap()["text"].as_str().unwrap().to_string();
    assert!(md.contains("**Welche Niveaustufe?**") && md.contains("1. Grundlegend\n2. Erweitert – mit Transfer"), "{md}");
    assert!(!md.contains("```aiscraft-card"), "{md}");
    let js = engine.call("chat.export", json!({"format": "json"})).unwrap()["text"].as_str().unwrap().to_string();
    assert!(js.contains("aiscraft-card"), "the JSON export keeps what the model wrote");
}

const MULTI: &str =
    "{\"type\":\"choice\",\"title\":\"Welche Fächer?\",\"multiple\":true,\"options\":[{\"label\":\"Mathe\"},{\"label\":\"Deutsch\"},{\"label\":\"Kunst\"}]}";

fn asks_many(req: &str) -> Vec<Value> {
    if req.matches("\"role\":\"user\"").count() <= 1 {
        let text = format!("Wähle alle, die passen:\n\n```aiscraft-card\n{MULTI}\n```");
        vec![json!({"choices":[{"delta":{"content": text}}]})]
    } else {
        vec![json!({"choices":[{"delta":{"content":"Notiert."}}]})]
    }
}

/// #225 (Nod 0.10.17): on a card with `multiple` the owner picks several options; they go out as
/// one message, one per line in the card's order, and answer the card.
#[test]
fn several_options_are_sent_together() {
    let (engine, _) = engine_with(asks_many);
    engine.call("chat.send", json!({"text": "Für welche Fächer planen wir?"})).unwrap();
    let mid = card_answer(&engine);
    assert!(choice_states(&engine.state().messages, &mid)[0].card.multiple);
    for bad in [json!({"message_id": mid, "options": []}), json!({"message_id": mid, "options": [0, 5]}), json!({"message_id": mid, "options": [0, -1]})] {
        assert!(engine.call("chat.pick", bad.clone()).is_err(), "{bad}");
    }
    let r = engine.call("chat.pick", json!({"message_id": mid, "options": [2, 0]})).unwrap();
    assert_eq!(r["picked"], "Mathe\nKunst");
    let msgs = engine.state().messages.clone();
    assert_eq!(msgs.iter().rev().find(|m| m.role == aiscraft_core::Role::User).unwrap().content, "Mathe\nKunst");
    let states = choice_states(&msgs, &mid);
    assert_eq!(states[0].answered, vec![0, 2]);
    assert!(!states[0].open);
    assert!(engine.call("chat.pick", json!({"message_id": mid, "option": 1})).unwrap_err().to_string().contains("schon beantwortet"));
}
