//! Schedules say why a run did not happen or failed (#194, as n8n Nod v0.10.4, v0.10.7,
//! v0.10.8): missed runs once, in the schedule's chat and the notices with „Jetzt ausführen“;
//! a failed run in one sentence; the monthly limit sends nothing; the hint about a computer that
//! must stay awake comes once. The clock's timing is tested with injected times in
//! `schedules::tests`; nothing here waits for the wall clock.

use serde_json::json;

use crate::schedules::{Clock, load};
use crate::tests::engine_with_recording;
use crate::{Engine, now_ms};

const YEAR_MS: i64 = 366 * 24 * 60 * 60 * 1000;

/// A schedule saved long ago that never ran: started now, its run times were missed.
fn old_schedule(engine: &Engine) -> String {
    // 1 January, 03:00: never due while the test runs (except on that very minute).
    let id =
        engine.call("schedule.create", json!({"title": "Neujahr", "prompt": "Frohes Neues", "cron": "0 3 1 1 *"})).unwrap()["id"].as_str().unwrap().to_string();
    let mut all = load(engine.ctx());
    all.iter_mut().for_each(|s| s.created_at -= 2 * YEAR_MS);
    engine.ctx().store(|st| st.set_setting("schedules", &serde_json::to_value(&all)?)).unwrap();
    engine.ctx().update(|s| s.schedules = all);
    id
}

#[test]
fn a_missed_run_is_told_once_in_its_chat_with_run_now() {
    let (engine, seen) = engine_with_recording("Frohes neues Jahr!");
    let id = old_schedule(&engine);
    let mut clock = Clock::default();
    crate::schedules::tick(engine.ctx(), &mut clock, now_ms());
    let s = load(engine.ctx()).into_iter().find(|s| s.id == id).unwrap();
    let issue = s.issue.clone().expect("the missed run is kept for the settings");
    assert!(issue.text.contains("ist ausgefallen") && issue.text.contains("AIS.ChatCraft lief zu der Zeit nicht"), "{}", issue.text);
    // Looked for within the last 400 days: the last 1 January only.
    assert!(issue.text.starts_with("Der Lauf am 01.01. um 03:00 ist ausgefallen"), "{}", issue.text);
    assert_eq!(s.missed_until, Some(issue.at));
    // In the schedule's chat: an answer with the error and no text, which no backend sends along.
    let conv = s.conversation_id.clone().expect("the chat is created for it");
    let msgs = engine.ctx().store(|st| st.messages(&conv)).unwrap();
    assert_eq!(msgs.len(), 1);
    assert!(msgs[0].content.is_empty() && msgs[0].error.as_deref() == Some(issue.text.as_str()));
    assert_eq!(crate::schedules::for_conversation(&engine.state().schedules, &conv).map(|s| s.id.clone()), Some(id.clone()));
    // A notice with „Jetzt ausführen“.
    let notice = engine.state().inbox.iter().find(|i| i.title == "Neujahr").cloned().expect("a notice");
    let action = notice.action.expect("with an action");
    assert_eq!((action.label.as_str(), action.command.as_str(), &action.params), ("Jetzt ausführen", "schedule.run", &json!({"id": id})));
    // Told once: the next start finds nothing new.
    let mut clock = Clock::default();
    crate::schedules::tick(engine.ctx(), &mut clock, now_ms());
    assert_eq!(engine.state().inbox.iter().filter(|i| i.title == "Neujahr").count(), 1);
    assert_eq!(engine.ctx().store(|st| st.messages(&conv)).unwrap().len(), 1);
    // „Jetzt ausführen“ runs it; a run that went well clears the problem.
    let out = engine.call(&action.command, action.params.clone()).unwrap();
    assert_eq!(out["text"], "Frohes neues Jahr!");
    assert!(seen.lock().unwrap().iter().any(|r| r.contains("Frohes Neues")));
    assert!(load(engine.ctx()).into_iter().find(|s| s.id == id).unwrap().issue.is_none());
}

#[test]
fn a_failed_run_says_why_in_one_sentence() {
    let (engine, _) = engine_with_recording("ok");
    // A service nobody listens on.
    let down = engine.call("backend.add", json!({"kind": "openai", "base_url": "http://127.0.0.1:9/v1"})).unwrap()["id"].as_str().unwrap().to_string();
    let id =
        engine.call("schedule.create", json!({"title": "Wochenplan", "prompt": "Plane", "cron": "0 7 * * 1", "backend": down, "model": "m"})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string();
    let err = engine.call("schedule.run", json!({"id": id})).unwrap_err();
    let s = load(engine.ctx()).into_iter().find(|s| s.id == id).unwrap();
    let issue = s.issue.expect("the failure is kept");
    assert!(issue.text.starts_with("Der Lauf ist fehlgeschlagen:"), "{} ({})", issue.text, err.message);
    assert!(issue.text.contains("„Jetzt ausführen“"), "{}", issue.text);
    let notice = engine.state().inbox.iter().find(|i| i.title == "Wochenplan").cloned().unwrap();
    assert_eq!(notice.text, issue.text);
    assert_eq!(notice.action.map(|a| a.command), Some("schedule.run".to_string()));
    // The chat keeps the service's own words as the answer's error.
    let conv = s.conversation_id.unwrap();
    assert!(engine.ctx().store(|st| st.messages(&conv)).unwrap().iter().any(|m| m.error.is_some()));
}

#[test]
fn past_the_monthly_limit_a_run_sends_nothing_and_says_so() {
    let (engine, seen) = engine_with_recording("ok");
    let m = engine.call("chat.send", json!({"text": "eins"})).unwrap();
    let conv = engine.state().current.clone().unwrap();
    let mut msgs = engine.ctx().store(|st| st.messages(&conv)).unwrap();
    let a = msgs.iter_mut().find(|x| json!(x.id) == m["message_id"]).unwrap();
    a.usage = Some(aiscraft_core::Usage { input_tokens: 900, output_tokens: 200 });
    engine.ctx().store(|st| st.save_message(a)).unwrap();
    engine.call("settings.set", json!({"key": "monthly_token_limit", "value": 1000})).unwrap();
    let id = engine.call("schedule.create", json!({"title": "Briefing", "prompt": "GEHEIMER-AUFTRAG", "cron": "0 7 * * *"})).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let err = engine.call("schedule.run", json!({"id": id})).unwrap_err();
    assert_eq!(err.kind, aiscraft_core::ErrorKind::Refused);
    assert!(!seen.lock().unwrap().iter().any(|r| r.contains("GEHEIMER-AUFTRAG")), "nothing went to the model");
    let s = load(engine.ctx()).into_iter().find(|s| s.id == id).unwrap();
    assert!(s.issue.as_ref().is_some_and(|i| i.text.contains("Monatsgrenze von 1000 Tokens")));
    let conv = s.conversation_id.unwrap();
    let msgs = engine.ctx().store(|st| st.messages(&conv)).unwrap();
    assert!(msgs.len() == 1 && msgs[0].error.as_deref().is_some_and(|e| e.contains("Einstellungen › Nutzung")));
}

#[test]
fn the_hint_about_an_awake_computer_comes_once() {
    let (engine, _) = engine_with_recording("ok");
    // Without the switches on this computer: no hint.
    engine.call("schedule.create", json!({"title": "A", "prompt": "a", "cron": "0 7 * * *"})).unwrap();
    assert!(!engine.state().inbox.iter().any(|i| i.title == "Zeitpläne"));
    // „Rechner wach halten“ exists and is off: offered once.
    engine.set_system(None, true, true);
    engine.call("schedule.create", json!({"title": "B", "prompt": "b", "cron": "0 7 * * *"})).unwrap();
    engine.call("schedule.create", json!({"title": "C", "prompt": "c", "cron": "0 7 * * *"})).unwrap();
    let hints: Vec<_> = engine.state().inbox.iter().filter(|i| i.title == "Zeitpläne").cloned().collect();
    assert_eq!(hints.len(), 1);
    assert!(hints[0].text.contains("Rechner wach ist"));
    let action = hints[0].action.clone().unwrap();
    assert_eq!((action.command.as_str(), &action.params), ("app.keep_awake", &json!({"on": true})));
}
