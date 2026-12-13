//! Bots (#199): commands, instructions in the request, „Senden an“ as owner words through
//! „Namen schützen“, schedules planned in a bot's chat. In the list
//! `every_command_has_a_functional_test` reads.

use std::time::{Duration, Instant};

use serde_json::json;

use crate::Engine;
use crate::tests::engine_with_recording;

fn posts(seen: &std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> Vec<String> {
    seen.lock().unwrap().iter().filter(|r| r.starts_with("POST")).cloned().collect()
}

/// Waits until `cond` holds (answers in a bot's chat run in the background).
fn wait(what: &str, cond: impl Fn() -> bool) {
    let start = Instant::now();
    while !cond() {
        assert!(start.elapsed() < Duration::from_secs(20), "timed out: {what}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn messages(engine: &Engine, conv: &str) -> Vec<aiscraft_core::Message> {
    engine.ctx().store(|st| st.messages(conv)).unwrap()
}

/// Create, list, update, open, delete; the bot's chat follows its name and model, its
/// instructions go into every request of its chat and no other; deleting keeps the chat.
#[test]
fn bot_commands_create_list_update_open_and_delete() {
    let (engine, seen) = engine_with_recording("Gern.");
    assert!(engine.call("bot.create", json!({"name": "  "})).is_err(), "no empty name");
    assert!(engine.call("bot.create", json!({"name": "Zu lang", "instructions": "x".repeat(20_001)})).is_err(), "instructions have a limit");
    assert!(engine.call("bot.create", json!({"name": "Bunt", "color": "#ffffff"})).is_err(), "only the bot colours");
    assert!(engine.call("bot.create", json!({"name": "Fremd", "backend": "weg"})).is_err(), "only known services");

    let out = engine.call("bot.create", json!({"name": "Elternbriefe", "instructions": "Schreibe Elternbriefe freundlich und kurz, Sie-Form."})).unwrap();
    let (id, conv) = (out["id"].as_str().unwrap().to_string(), out["conversation"].as_str().unwrap().to_string());
    let second = engine.call("bot.create", json!({"name": "Klassenfahrt", "color": crate::bots::COLORS[5]})).unwrap();
    let s = engine.state();
    assert_eq!(s.bots.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["Elternbriefe", "Klassenfahrt"], "sorted by name");
    assert_eq!(s.bots[0].color, crate::bots::COLORS[0], "colours in turn when none is chosen");
    assert_eq!(s.bots[1].color, crate::bots::COLORS[5]);
    assert_eq!(s.conversation(&conv).unwrap().title, "Elternbriefe", "the bot's chat exists right away");
    drop(s);

    let listed = engine.call("bot.list", json!({})).unwrap();
    let first = listed.as_array().unwrap().iter().find(|b| b["id"] == id.as_str()).unwrap().clone();
    assert_eq!(first["status"], "bereit");
    assert_eq!(first["conversation"], conv.as_str());
    assert!(!first["account"].as_str().unwrap().is_empty(), "the list names the account");

    // Its chat: the instructions go along; in another chat they do not.
    engine.call("bot.open", json!({"id": id})).unwrap();
    assert_eq!(engine.state().current.as_deref(), Some(conv.as_str()));
    engine.call("chat.send", json!({"text": "Brief zum Wandertag"})).unwrap();
    assert!(posts(&seen).last().unwrap().contains("Schreibe Elternbriefe freundlich und kurz"), "instructions in the bot's chat");
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Etwas anderes"})).unwrap();
    assert!(!posts(&seen).last().unwrap().contains("Schreibe Elternbriefe"), "not in other chats");

    // Changes reach the chat: name, model, instructions.
    engine.call("bot.update", json!({"id": id, "name": "Briefe an Eltern", "instructions": "Nur Du-Form."})).unwrap();
    assert_eq!(engine.state().conversation(&conv).unwrap().title, "Briefe an Eltern");
    assert!(engine.call("bot.update", json!({"id": id, "model": "gibt-es-nicht"})).is_err(), "only models the service offers");
    assert!(engine.call("bot.update", json!({"id": "weg", "name": "x"})).is_err());
    engine.call("bot.open", json!({"id": id})).unwrap();
    engine.call("chat.send", json!({"text": "Noch einer"})).unwrap();
    let last = posts(&seen).pop().unwrap();
    assert!(last.contains("Nur Du-Form.") && !last.contains("Sie-Form"), "{last}");

    // Deleting keeps the chat as a normal one; its chat deleted for good, opening makes a new one.
    engine.call("bot.delete", json!({"id": id})).unwrap();
    assert!(engine.state().bots.iter().all(|b| b.id != id));
    assert!(engine.state().conversation(&conv).is_some(), "the chat stays");
    assert!(engine.call("bot.delete", json!({"id": id})).is_err());
    let other = second["id"].as_str().unwrap().to_string();
    let old = second["conversation"].as_str().unwrap().to_string();
    engine.call("chat.delete", json!({"id": old})).unwrap();
    assert!(engine.call("bot.open", json!({"id": other})).is_err(), "a chat in the trash is restored first");
    engine.call("chat.purge", json!({"id": old})).unwrap();
    engine.call("bot.open", json!({"id": other})).unwrap();
    let fresh = engine.state().bots.iter().find(|b| b.id == other).unwrap().conversation_id.clone();
    assert_ne!(fresh, old);
    assert_eq!(engine.state().current.as_deref(), Some(fresh.as_str()));
}

/// „Senden an“: the text goes to the bot's chat as the owner's own words, the bot answers there
/// while the owner stays where they are; a pupil's name never reaches the service; the bot is
/// „arbeitet“ meanwhile. A schedule planned in the bot's chat answers there.
#[test]
fn send_to_a_bot_is_owner_words_and_keeps_names_on_the_device() {
    let (engine, seen) = engine_with_recording("Erledigt.");
    engine.call("privacy.list_add", json!({"name": "7b", "text": "Lea Müller"})).unwrap();
    let out = engine.call("bot.create", json!({"name": "Elternbriefe"})).unwrap();
    let (id, conv) = (out["id"].as_str().unwrap().to_string(), out["conversation"].as_str().unwrap().to_string());

    // In another chat: an answer to pass on.
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Notiz zu Lea Müller"})).unwrap();
    let here = engine.state().current.clone().unwrap();
    let before = posts(&seen).len();
    assert!(engine.call("bot.send_to", json!({"bot": id, "text": "   "})).is_err(), "nothing to send");
    assert!(engine.call("bot.send_to", json!({"bot": "weg", "text": "x"})).is_err());
    let sent = engine.call("bot.send_to", json!({"bot": id, "text": "Entwurf: Lea Müller fehlt am Montag.", "from": here})).unwrap();
    assert_eq!(sent["conversation"], conv.as_str());
    assert_eq!(engine.state().current.as_deref(), Some(here.as_str()), "the owner stays in their chat");
    wait("the bot answers", || messages(&engine, &conv).len() == 2 && !engine.state().is_generating(&conv));

    let msgs = messages(&engine, &conv);
    assert_eq!(msgs[0].role, aiscraft_core::Role::User);
    assert_eq!(msgs[0].model, None, "owner words, not the app's");
    assert!(crate::trust::owner_wrote(&msgs[0]), "owner words for the trust check");
    assert_eq!(msgs[1].content, "Erledigt.");
    let body = posts(&seen).get(before).cloned().unwrap();
    assert!(body.contains("fehlt am Montag") && !body.contains("Müller"), "the name stays on the device: {body}");
    assert_eq!(engine.call("bot.list", json!({})).unwrap()[0]["status"], "bereit");

    // A schedule planned in the bot's chat answers there.
    engine.call("bot.open", json!({"id": id})).unwrap();
    let sid =
        engine.call("schedule.create", json!({"title": "Wochenbrief", "prompt": "Entwurf", "cron": "0 7 * * 1"})).unwrap()["id"].as_str().unwrap().to_string();
    let sched = engine.state().schedules.iter().find(|s| s.id == sid).cloned().unwrap();
    assert_eq!(sched.conversation_id.as_deref(), Some(conv.as_str()));
}

/// A new bot suggests up to three starting points from the owner's recent chats, only with the
/// memory on; list markers go.
#[test]
fn a_new_bot_suggests_where_to_start_with_memory_on() {
    assert_eq!(
        crate::bots::idea_lines("1. Elternbrief zum Wandertag\n- Erinnerung Klassenfahrt\n\n2) 2026 planen\n• Vierte\n"),
        ["Elternbrief zum Wandertag", "Erinnerung Klassenfahrt", "2026 planen"]
    );
    let (engine, _) = engine_with_recording("1. Elternbrief zum Wandertag\n2. Packliste Klassenfahrt");
    engine.call("chat.send", json!({"text": "Wandertag der 7b planen"})).unwrap();
    engine.call("settings.set", json!({"key": "memory", "value": false})).unwrap();
    let off = engine.call("bot.create", json!({"name": "Ohne Gedächtnis"})).unwrap()["id"].as_str().unwrap().to_string();
    assert!(engine.call("bot.ideas", json!({"id": off})).is_err(), "only with the memory on");
    engine.call("settings.set", json!({"key": "memory", "value": true})).unwrap();
    let id = engine.call("bot.create", json!({"name": "Elternbriefe"})).unwrap()["id"].as_str().unwrap().to_string();
    let out = engine.call("bot.ideas", json!({"id": id})).unwrap();
    assert_eq!(out["ideas"], json!(["Elternbrief zum Wandertag", "Packliste Klassenfahrt"]));
    let bot = engine.state().bots.iter().find(|b| b.id == id).cloned().unwrap();
    assert_eq!(bot.ideas.len(), 2, "shown in the empty chat");
}
