//! #198 (Nod 0.10.11/0.10.12): „Was kannst du?“ answered from the setup, one model for
//! background work.

use serde_json::json;

use crate::tests::engine_with_recording;

fn posts(seen: &std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> usize {
    seen.lock().unwrap().iter().filter(|r| r.starts_with("POST")).count()
}

/// „Was kannst du?“ gets a short list of what is set up here, without a model call; a real
/// question that starts the same way still goes to the model; switched-off tools are named.
#[test]
fn what_can_you_do_lists_what_is_set_up_without_a_model_call() {
    let (engine, seen) = engine_with_recording("Antwort vom Modell");
    let out = engine.call("chat.send", json!({"text": "Was kannst du?"})).unwrap();
    assert_eq!(out["local"], true);
    assert_eq!(posts(&seen), 0, "no model call");
    let s = engine.state();
    assert_eq!(s.messages.len(), 2);
    assert_eq!(s.messages[0].content, "Was kannst du?");
    assert_eq!(s.messages[1].model.as_deref(), Some(crate::abilities::AUTHOR));
    let text = s.messages[1].content.clone();
    for want in ["Arbeitsblätter", "Zeitpläne", "früheren Chats", "Merke dir", "Sag einfach"] {
        assert!(text.contains(want), "{want}: {text}");
    }
    assert!(!text.contains("Klassenlisten") && !text.contains("Bilder erzeugen"), "nothing that is not set up: {text}");
    // Kept like any other message: the chat shows both after reopening.
    let conv = s.current.clone().unwrap();
    engine.call("chat.open", json!({"id": conv})).unwrap();
    assert_eq!(engine.state().messages.len(), 2);

    let out = engine.call("chat.send", json!({"text": "Was kannst du mir über Brüche erklären?"})).unwrap();
    assert_eq!(out["text"], "Antwort vom Modell");
    assert_eq!(posts(&seen), 1);

    engine.call("settings.set", json!({"key": "tools", "value": false})).unwrap();
    engine.call("settings.set", json!({"key": "memory", "value": false})).unwrap();
    let list = engine.call("app.abilities", json!({})).unwrap();
    let text = list["text"].as_str().unwrap();
    let items: Vec<&str> = list["items"].as_array().unwrap().iter().map(|i| i.as_str().unwrap()).collect();
    assert!(text.contains("Werkzeuge sind ausgeschaltet"), "{text}");
    assert!(items.len() >= 3 && !items.iter().any(|i| i.contains("Zeitpläne") || i.contains("Merke dir")), "{items:?}");
}

/// Schedules, ideas and tasks take the model for background work when one is set, the chat's
/// model otherwise; an explicit model wins; the setting is checked and only changed by its
/// command.
#[test]
fn background_model_runs_schedules_and_tasks() {
    let (engine, _seen) = engine_with_recording("Erledigt.");
    let backend = engine.state().selection.backend_id.clone();
    let model_of = |id: &serde_json::Value| engine.state().schedules.iter().find(|s| s.id == id.as_str().unwrap()).unwrap().model_id.clone();

    let before = engine.call("schedule.create", json!({"title": "A", "prompt": "a", "cron": "0 7 * * 1"})).unwrap();
    assert_eq!(model_of(&before["id"]), "m", "without the setting: the chat's model");

    engine.call("background.model", json!({"backend": backend, "model": "klein"})).unwrap();
    assert_eq!(engine.state().background_model(), Some((backend.clone(), "klein".to_string())));
    let after = engine.call("schedule.create", json!({"title": "B", "prompt": "b", "cron": "0 7 * * 2"})).unwrap();
    assert_eq!(model_of(&after["id"]), "klein");
    let own = engine.call("schedule.create", json!({"title": "C", "prompt": "c", "cron": "0 7 * * 3", "model": "gross"})).unwrap();
    assert_eq!(model_of(&own["id"]), "gross", "an explicit model wins");

    let task = engine.call("task.start", json!({"title": "Liste", "instructions": "Schreib eine Liste"})).unwrap();
    let tid = task["id"].as_str().unwrap().to_string();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while engine.state().running.iter().any(|r| r.id == tid) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let conv = engine.state().conversations.iter().find(|c| c.title == "▶ Liste").cloned().unwrap();
    assert_eq!(conv.model_id, "klein", "tasks too");

    // Checked: a service that is not there, or a service without a model.
    assert_eq!(engine.call("background.model", json!({"backend": "weg", "model": "x"})).unwrap_err().kind, aiscraft_core::ErrorKind::NotFound);
    assert_eq!(engine.call("background.model", json!({"backend": backend, "model": ""})).unwrap_err().kind, aiscraft_core::ErrorKind::Invalid);
    assert!(engine.call("settings.set", json!({"key": "background_model", "value": "x"})).is_err());
    assert!(engine.call("settings.set", json!({"key": "background_backend", "value": "x"})).is_err());

    // Cleared: back to the chat's model.
    engine.call("background.model", json!({"backend": "", "model": ""})).unwrap();
    assert_eq!(engine.state().background_model(), None);
    let cleared = engine.call("schedule.create", json!({"title": "D", "prompt": "d", "cron": "0 7 * * 4"})).unwrap();
    assert_eq!(model_of(&cleared["id"]), "m");
}
