//! Pictures in connector results (#144) against the fake MCP server: a model that sees pictures
//! gets them, a text model a note, hostile and oversized pictures a note, and the database never
//! holds the bytes.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use serde_json::{Value, json};

use crate::tool_images::NO_VISION;
use crate::trust_tests::{Seen, calls, fake_server, model, text};
use crate::{Engine, Options};

const PNG: &str = "iVBORw0KGgo=";

/// An engine with the scripted model `model_id` and the fake connector; the model calls
/// `images` and `image_big` once, then answers.
fn setup(model_id: &str) -> Option<(Engine, Seen, String)> {
    let bin = fake_server()?;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    engine.call("connector.add", json!({"name": "Diagramme", "command": bin.display().to_string()})).unwrap();
    let conn = engine.state().connectors[0].clone();
    assert_eq!(conn.status, "connected", "{:?}", conn.error);
    let llm = |n: &str| conn.tools.iter().find(|t| t.name == n).unwrap().llm_name.clone();
    let (images, big) = (llm("images"), llm("image_big"));
    let (url, seen) = model(&engine, move |body| {
        if body.contains("\"role\":\"tool\"") { text("Hier ist das Diagramm.") } else { calls(&[(images.as_str(), json!({})), (big.as_str(), json!({}))]) }
    });
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": model_id})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Zeichne mir das Diagramm"})).unwrap();
    Some((engine, seen, llm("images")))
}

/// The request that carried the tool results.
fn tool_round(seen: &Seen) -> Value {
    let bodies = seen.lock().unwrap().clone();
    let body = bodies.iter().find(|b| b.contains("\"role\":\"tool\"")).expect("a round with tool results");
    serde_json::from_str(body).unwrap()
}

fn tool_texts(req: &Value) -> Vec<String> {
    req["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").map(|m| m["content"].as_str().unwrap().to_string()).collect()
}

#[test]
fn a_vision_model_sees_connector_pictures_and_hostile_ones_become_notes() {
    let Some((engine, seen, images)) = setup("gpt-4o") else { return };
    let req = tool_round(&seen);
    let msgs = req["messages"].as_array().unwrap();
    // The pictures follow the tool messages as one user message, as pictures, never as text.
    let last = msgs.last().unwrap();
    assert_eq!(last["role"], "user");
    let urls: Vec<&str> = last["content"].as_array().unwrap().iter().filter_map(|p| p["image_url"]["url"].as_str()).collect();
    assert_eq!(urls, vec![format!("data:image/png;base64,{PNG}"); 4], "four per result");
    let texts = tool_texts(&req);
    assert!(texts[0].contains("Diagramm erstellt"), "{}", texts[0]);
    assert!(!texts.iter().any(|t| t.contains(PNG)), "no base64 as text");
    for note in ["kein gültiges Base64", "kein PNG-, JPEG-, GIF- oder WebP-Bild", "1 weitere(s) Bild(er)"] {
        assert!(texts[0].contains(note), "{note}: {}", texts[0]);
    }
    assert!(texts[1].contains("größer als 5 MB"), "the 6 MB picture is refused: {}", texts[1]);
    assert!(!texts.iter().any(|t| t.contains(NO_VISION)));

    // The tool message keeps files, the database and the state no bytes (rule 2.6).
    let conv = engine.state().current.clone().unwrap();
    let stored = engine.ctx().store(|st| st.messages(&conv)).unwrap();
    let tool = stored.iter().find(|m| m.role == aiscraft_core::Role::Tool && !m.attachments.is_empty()).unwrap();
    assert_eq!(tool.attachments.len(), 4);
    assert!(tool.attachments.iter().all(|a| a.data_base64.is_none() && a.mime == "image/png" && a.name.starts_with("Konnektor-Bild")));
    assert!(tool.attachments.iter().all(|a| std::path::Path::new(a.local_path.as_deref().unwrap()).exists()));
    assert!(!serde_json::to_string(&engine.state().messages).unwrap().contains(PNG));

    // The tool bridge (Claude CLI) hands the pictures back as MCP pictures.
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": images, "arguments": {}}});
    let reply = engine.block_on(crate::bridge::handle(engine.ctx(), &conv, &call)).unwrap();
    let content = reply["result"]["content"].as_array().unwrap();
    assert_eq!(content.iter().filter(|c| c["type"] == "image" && c["data"] == PNG && c["mimeType"] == "image/png").count(), 4);
    assert!(!content[0]["text"].as_str().unwrap().contains(NO_VISION));
}

#[test]
fn a_text_model_gets_a_note_instead_of_the_picture() {
    let Some((engine, seen, images)) = setup("m") else { return };
    let req = tool_round(&seen);
    let body = req.to_string();
    assert!(!body.contains("image_url") && !body.contains(PNG), "no picture, no base64");
    let texts = tool_texts(&req);
    assert_eq!(texts[0].matches(NO_VISION).count(), 4, "{}", texts[0]);
    assert_eq!(req["messages"].as_array().unwrap().last().unwrap()["role"], "tool");

    let conv = engine.state().current.clone().unwrap();
    let call = json!({"jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": {"name": images, "arguments": {}}});
    let reply = engine.block_on(crate::bridge::handle(engine.ctx(), &conv, &call)).unwrap();
    let content = reply["result"]["content"].as_array().unwrap();
    assert_eq!(content.len(), 1, "text only");
    assert_eq!(content[0]["text"].as_str().unwrap().matches(NO_VISION).count(), 4);
}
