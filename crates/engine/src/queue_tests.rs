//! Messages sent while an answer runs (#142): they wait, are answered in the same turn, steer the
//! next step's trust check as the owner's words, survive a restart and stay after a stop.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use aiscraft_core::Role;
use serde_json::{Value, json};

use crate::trust_tests::{Seen, action_args, calls, is_trust_check, last_role, last_text, model, outcomes, send_async, setup, text};
use crate::{Engine, Options};

/// Hold the model's answer until the test opened the gate (at most 20 s).
fn wait_for_gate(gate: &AtomicBool) {
    let until = Instant::now() + Duration::from_secs(20);
    while !gate.load(Ordering::SeqCst) && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// An engine in memory (or on `dir`) with the scripted model selected and a new chat.
fn engine_with(dir: Option<&std::path::Path>, answer: impl Fn(&str) -> Vec<Value> + Send + Sync + 'static) -> (Engine, Seen) {
    let engine = Engine::open(Options { data_dir: dir.map(std::path::Path::to_path_buf), secrets: Some(crate::Secrets::memory()) }).unwrap();
    let (url, seen) = model(&engine, answer);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    (engine, seen)
}

fn running(engine: &Engine) -> bool {
    engine.wait_for(Duration::from_secs(30), |s| s.current.as_ref().is_some_and(|c| s.is_generating(c)))
}

fn chat_requests(seen: &Seen) -> Vec<String> {
    seen.lock().unwrap().iter().filter(|b| !is_trust_check(b)).cloned().collect()
}

fn texts(engine: &Engine) -> Vec<(Role, String)> {
    engine.state().messages.iter().filter(|m| m.role != Role::Tool).map(|m| (m.role, m.content.clone())).collect()
}

/// #142: `chat.send` while an answer runs queues instead of refusing. The message is stored
/// (outside the chat) and shown as waiting; when the model's round ends it joins the chat and the
/// same turn answers it, with no second turn.
#[test]
fn messages_sent_meanwhile_are_answered_in_the_same_turn() {
    let gate = Arc::new(AtomicBool::new(false));
    let g = gate.clone();
    let (engine, seen) = engine_with(None, move |body| {
        if last_text(body).contains("Zweite Frage") {
            return text("Antwort auf beide");
        }
        wait_for_gate(&g);
        text("Antwort eins")
    });
    let rx = send_async(&engine, "Erste Frage");
    assert!(running(&engine));
    let conv = engine.state().current.clone().unwrap();
    let out = engine.call("chat.send", json!({"text": "Zweite Frage"})).unwrap();
    assert_eq!(out["queued"], true, "{out}");
    let s = engine.state();
    assert_eq!(s.queued[&conv].iter().map(|m| m.content.as_str()).collect::<Vec<_>>(), ["Zweite Frage"], "shown as waiting");
    assert!(!s.messages.iter().any(|m| m.content == "Zweite Frage"), "not in the chat before the round ends");
    assert_eq!(engine.ctx().store(|st| st.queued_messages()).unwrap().len(), 1, "stored, so it survives a restart");

    gate.store(true, Ordering::SeqCst);
    let done = rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
    assert_eq!(done["text"], "Antwort auf beide");
    assert_eq!(
        texts(&engine),
        [
            (Role::User, "Erste Frage".to_string()),
            (Role::Assistant, "Antwort eins".to_string()),
            (Role::User, "Zweite Frage".to_string()),
            (Role::Assistant, "Antwort auf beide".to_string()),
        ]
    );
    assert!(engine.state().queued.is_empty());
    assert!(engine.ctx().store(|st| st.queued_messages()).unwrap().is_empty());
    let stored: Vec<String> = engine.ctx().store(|st| st.messages(&conv)).unwrap().into_iter().map(|m| m.content).collect();
    assert_eq!(stored, ["Erste Frage", "Antwort eins", "Zweite Frage", "Antwort auf beide"]);
    let requests = chat_requests(&seen);
    assert_eq!(requests.len(), 2, "one turn, two rounds");
    assert!(requests[1].contains("Erste Frage") && requests[1].contains("Antwort eins") && requests[1].contains("Zweite Frage"));
    // Not idle: a turn that is not running sends as before.
    assert!(engine.call("chat.send", json!({"text": "Dritte Frage"})).unwrap().get("queued").is_none());
}

/// #142 with rule 2.7: a follow-up sent while a step runs („nimm lieber Klasse 7b“) is the
/// owner's words for the next step's trust check, referenced as `message:N`. An open approval
/// card stays valid while a message waits, and the waiting message is answered after the step.
#[test]
fn a_follow_up_reaches_the_next_trust_check_as_owner_words() {
    let gate = Arc::new(AtomicBool::new(false));
    let names: Arc<std::sync::Mutex<(String, String)>> = Arc::default();
    let (g, n) = (gate.clone(), names.clone());
    let Some((engine, seen, notify, echo)) = setup(move |body| {
        if is_trust_check(body) {
            let args = action_args(body);
            return text(&if args.contains("7b") && body.contains("nimm lieber Klasse 7b") {
                json!({"covered": true, "source": "message:2", "terms": [{"term": "Klasse 7b", "value": "7b", "match": true}], "reason": "Nachfrage"})
                    .to_string()
            } else {
                json!({"covered": false, "source": "", "terms": [], "reason": "Niemand hat darum gebeten."}).to_string()
            });
        }
        if !body.contains("\"tools\"") {
            return text(r#"{"none": true}"#);
        }
        let (notify, echo) = n.lock().unwrap().clone();
        let (role, last) = (last_role(body), last_text(body));
        if role == "tool" {
            return text("Erledigt.");
        }
        if last.contains("Klasse 7a") {
            wait_for_gate(&g);
            return calls(&[(&echo, json!({"text": "Stundenplan lesen"}))]);
        }
        if last.contains("nimm lieber") {
            return calls(&[(&notify, json!({"termin": "Wandertag", "klasse": "7b"}))]);
        }
        if last.contains("Elternbrief") {
            return calls(&[(&notify, json!({"brief": "Elternbrief"}))]);
        }
        text(if last.contains("danke") { "Gern." } else { "?" })
    }) else {
        return;
    };
    *names.lock().unwrap() = (notify, echo);

    let rx = send_async(&engine, "Trag den Wandertag für Klasse 7a ein");
    assert!(running(&engine));
    assert_eq!(engine.call("chat.send", json!({"text": "nimm lieber Klasse 7b"})).unwrap()["queued"], true);
    gate.store(true, Ordering::SeqCst);
    let done = rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
    assert_eq!(done["text"], "Erledigt.");
    assert!(engine.state().approvals.is_empty(), "the follow-up covered the step: no question");
    assert_eq!(outcomes(&engine), ["ok", "ok"], "the read, then the step the follow-up asked for");
    let checks: Vec<String> = seen.lock().unwrap().iter().filter(|b| is_trust_check(b)).cloned().collect();
    assert_eq!(checks.len(), 1, "one check, for the step that changes something");
    assert!(checks[0].contains("message:2") && checks[0].contains("nimm lieber Klasse 7b"), "{}", checks[0]);
    let log = engine.call("log.list", json!({})).unwrap().to_string();
    assert!(log.contains("message:2") || log.contains("nimm lieber Klasse 7b"), "the log names the follow-up as the reason: {log}");

    // An open approval card stays valid while a message waits; the message is answered after it.
    let rx = send_async(&engine, "Schick den Elternbrief");
    assert!(engine.wait_for(Duration::from_secs(30), |s| !s.approvals.is_empty()));
    let card = engine.state().approvals[0].id.clone();
    assert_eq!(engine.call("chat.send", json!({"text": "und danke"})).unwrap()["queued"], true);
    let s = engine.state();
    assert_eq!(s.approvals.iter().map(|a| a.id.as_str()).collect::<Vec<_>>(), [card.as_str()], "the card is still open");
    engine.call("tool.answer", json!({"id": card, "allow": true})).unwrap();
    let done = rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
    assert_eq!(done["text"], "Gern.");
    assert_eq!(outcomes(&engine).last().map(String::as_str), Some("ok"), "the approved step ran");
    let t = texts(&engine);
    let n = t.len();
    assert_eq!(t[n - 2..], [(Role::User, "und danke".to_string()), (Role::Assistant, "Gern.".to_string())]);
}

/// #142: stopping keeps the waiting messages as normal messages of the chat, without sending
/// them; they go along with the next message.
#[test]
fn stop_keeps_waiting_messages_without_sending_them() {
    let gate = Arc::new(AtomicBool::new(false));
    let g = gate.clone();
    let (engine, seen) = engine_with(None, move |body| {
        if last_text(body).contains("Dritte") {
            return text("Alles beantwortet");
        }
        wait_for_gate(&g);
        text("zu spät")
    });
    let rx = send_async(&engine, "Erste Frage");
    assert!(running(&engine));
    let conv = engine.state().current.clone().unwrap();
    assert_eq!(engine.call("chat.send", json!({"text": "Zweite Frage"})).unwrap()["queued"], true);
    assert_eq!(engine.call("chat.stop", json!({})).unwrap()["stopped"], true);
    rx.recv_timeout(Duration::from_secs(30)).unwrap().unwrap();
    gate.store(true, Ordering::SeqCst);
    assert!(engine.wait_for(Duration::from_secs(10), |s| !s.is_generating(&conv)));
    std::thread::sleep(Duration::from_millis(300));
    assert!(engine.state().queued.is_empty() && engine.ctx().store(|st| st.queued_messages()).unwrap().is_empty());
    let t = texts(&engine);
    assert_eq!(t.last(), Some(&(Role::User, "Zweite Frage".to_string())), "kept as a normal message: {t:?}");
    // The stop may cut the first request off before the server read it; none ever carries the kept message.
    assert!(!chat_requests(&seen).iter().any(|b| b.contains("Zweite Frage")), "not sent on its own after the stop");
    let out = engine.call("chat.send", json!({"text": "Dritte Frage"})).unwrap();
    assert_eq!(out["text"], "Alles beantwortet");
    let last = chat_requests(&seen).pop().unwrap();
    assert!(last.contains("Zweite Frage") && last.contains("Dritte Frage"), "the kept message goes along with the next one");
}

/// #142: a message still waiting when the app ended is a normal message of its chat after the
/// restart, and goes along with the next message; one of a chat that is gone is dropped.
#[test]
fn waiting_messages_survive_a_restart() {
    let dir = std::env::temp_dir().join(format!("aiscraft-queue-{}", crate::new_id()));
    let (engine, _) = engine_with(Some(&dir), |_| text("Antwort eins"));
    engine.call("chat.send", json!({"text": "Erste Frage"})).unwrap();
    let conv = engine.state().current.clone().unwrap();
    // The app ended while this message waited for the answer.
    let mut waiting = crate::chat::plain_message(&conv, Role::User, "Zweite Frage");
    waiting.created_at += 1;
    engine.ctx().store(|st| st.queue_message(&waiting)).unwrap();
    let orphan = crate::chat::plain_message("gibt-es-nicht", Role::User, "verwaist");
    engine.ctx().store(|st| st.queue_message(&orphan)).unwrap();
    drop(engine);

    let (engine, seen) = engine_with(Some(&dir), |body| text(if body.contains("Zweite Frage") { "Beide gesehen" } else { "nur eine" }));
    assert!(engine.ctx().store(|st| st.queued_messages()).unwrap().is_empty());
    let stored: Vec<String> = engine.ctx().store(|st| st.messages(&conv)).unwrap().into_iter().map(|m| m.content).collect();
    assert_eq!(stored, ["Erste Frage", "Antwort eins", "Zweite Frage"]);
    // The first run's model server is gone with it: the chat goes on with this run's.
    let backend = engine.state().selection.backend_id.clone();
    engine.call("chat.open", json!({"id": conv})).unwrap();
    engine.call("chat.select_model", json!({"backend": backend, "model": "m"})).unwrap();
    let out = engine.call("chat.send", json!({"text": "Dritte Frage"})).unwrap();
    assert_eq!(out["text"], "Beide gesehen");
    assert!(chat_requests(&seen).last().unwrap().contains("Dritte Frage"));
    drop(engine);
    let _ = std::fs::remove_dir_all(&dir);
}
