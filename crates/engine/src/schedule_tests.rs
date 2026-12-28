//! Schedules say why a run did not happen or failed (#194, as n8n Nod v0.10.4, v0.10.7,
//! v0.10.8): missed runs once, in the schedule's chat and the notices with „Jetzt ausführen“;
//! a failed run in one sentence; the monthly limit sends nothing; the hint about a computer that
//! must stay awake comes once. The clock's timing is tested with injected times in
//! `schedules::tests`; nothing here waits for the wall clock.

use serde_json::{Value, json};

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

/// #197 (as Nod v0.10.11): a schedule the model plans asks in plain words, with what one run
/// and the month cost and what the yes allows; the confirmation is a short message.
#[test]
fn a_planned_schedule_asks_in_plain_words_with_its_cost() {
    use std::time::Duration;
    let (engine, _) = engine_with_recording("ok");
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let conv = engine.state().current.clone().unwrap();
    let call = aiscraft_core::ToolCall {
        id: "t".into(),
        name: "schedule_create".into(),
        arguments: json!({"title": "Wochenüberblick", "prompt": "Fasse meine Woche zusammen", "cron": "0 7 * * 1-5"}),
        outcome: None,
    };
    let (tx, rx) = std::sync::mpsc::channel();
    let (e2, c2, conv2) = (engine.clone(), call.clone(), conv.clone());
    std::thread::spawn(move || {
        let _ = tx.send(e2.block_on(crate::tools::run(e2.ctx(), &conv2, &c2, &Default::default(), true)));
    });
    assert!(engine.wait_for(Duration::from_secs(30), |s| !s.approvals.is_empty()));
    let a = engine.state().approvals[0].clone();
    let pairs: Vec<(String, String)> = a.highlights.iter().map(|h| (h.label.clone(), h.value.clone())).collect();
    assert_eq!(pairs[0], ("Titel".to_string(), "Wochenüberblick".to_string()));
    assert_eq!(pairs[1], ("Wann".to_string(), "Werktags um 7:00".to_string()));
    assert_eq!(pairs[2].0, "Kosten");
    assert!(pairs[2].1.starts_with("≈ ") && pairs[2].1.contains("Tokens pro Lauf") && pairs[2].1.contains("Tokens im Monat"), "{}", pairs[2].1);
    assert!(!pairs.iter().any(|(_, v)| v.contains("0 7 * * 1-5")), "no raw rule in the sentence");
    assert_eq!(a.info.as_deref(), Some(crate::schedule_text::APPROVAL_SCOPE));
    // The yes covers exactly the arguments, as before.
    assert_eq!(a.arguments, call.arguments);
    engine.call("tool.answer", json!({"id": a.id, "allow": true})).unwrap();
    let (text, err, _) = rx.recv_timeout(Duration::from_secs(30)).unwrap();
    assert!(!err && text.starts_with("Geplant für") && text.ends_with("(Werktags um 7:00)."), "{text}");
    assert!(engine.state().notices.iter().any(|n| n.text == "Geplant: Wochenüberblick, Werktags um 7:00"), "the short confirmation");

    // A one-time check-in reads as a date.
    let once = crate::schedule_text::once_text(crate::schedules::parse_when("2026-12-14 07:30", now_ms()).unwrap());
    assert_eq!(once, "Einmalig am Mo, 14.12.2026 um 7:30");
}

/// #197: the approval allows reading and drafting only. In a schedule's run (nobody there) a
/// draft is written, but planning more work is refused, and so is every action that needs a yes
/// (`trust_tests::action_log_says_what_ran_and_why`, own rules in `own_rules_allow_forbid_and_prohibitions_win`).
#[test]
fn a_schedule_run_reads_and_drafts_but_plans_nothing() {
    let (engine, _) = engine_with_recording("ok");
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let conv = engine.state().current.clone().unwrap();
    let call = |name: &str, args: serde_json::Value| aiscraft_core::ToolCall { id: "c".into(), name: name.into(), arguments: args, outcome: None };
    let draft = engine.block_on(crate::tools::run(
        engine.ctx(),
        &conv,
        &call("document_create", json!({"title": "Entwurf", "markdown": "# Brief"})),
        &Default::default(),
        false,
    ));
    assert_eq!(draft.2, "ok", "{}", draft.0);
    let plan = engine.block_on(crate::tools::run(
        engine.ctx(),
        &conv,
        &call("schedule_create", json!({"title": "Noch einer", "prompt": "x", "cron": "0 7 * * *"})),
        &Default::default(),
        false,
    ));
    assert_eq!(plan.2, "denied", "{}", plan.0);
    assert!(engine.state().schedules.is_empty());
}

/// #197: the cost shown next to a schedule comes from its runs once there are some.
#[test]
fn a_schedules_cost_is_measured_from_its_runs() {
    let (engine, _) = crate::tests::engine_with_backend();
    let id =
        engine.call("schedule.create", json!({"title": "Morgen", "prompt": "Guten Morgen", "cron": "0 7 * * *"})).unwrap()["id"].as_str().unwrap().to_string();
    let s = load(engine.ctx()).into_iter().find(|s| s.id == id).unwrap();
    let before = crate::schedule_text::estimate(&engine.state(), &s, now_ms());
    assert!(!before.measured && before.tokens_per_run > 1000, "{before:?}");
    assert!(before.runs_per_month.is_some_and(|n| (29..=31).contains(&n)), "{before:?}");
    engine.call("schedule.run", json!({"id": id})).unwrap();
    let s = load(engine.ctx()).into_iter().find(|s| s.id == id).unwrap();
    // The test server reports 5 + 2 tokens.
    assert_eq!(s.run_tokens, Some(7));
    let after = crate::schedule_text::estimate(&engine.state(), &s, now_ms());
    assert!(after.measured && after.tokens_per_run == 7 && after.text().starts_with("≈ 7 Tokens pro Lauf"), "{after:?}");
    assert!(!after.text().contains("geschätzt"));
}

/// #288 (as Nod v0.11.2/v0.11.3): a run whose reads all failed is a failed run and says what
/// was down; one read that worked is enough for a result.
#[test]
fn a_run_that_could_read_nothing_failed_and_names_what_was_down() {
    use crate::trust_tests::{calls, last_role, setup, text};
    use std::sync::{Arc, Mutex};
    // What the model does in the first round, and its answer after the tools.
    type Plan = (Vec<(String, Value)>, String);
    let plan: Arc<Mutex<Plan>> = Arc::default();
    let p2 = plan.clone();
    let Some((engine, _, _, echo)) = setup(move |body| {
        let (steps, answer) = p2.lock().unwrap().clone();
        if last_role(body) == "tool" { text(&answer) } else { calls(&steps.iter().map(|(n, a)| (n.as_str(), a.clone())).collect::<Vec<_>>()) }
    }) else {
        return;
    };
    let down = ("web_fetch".to_string(), json!({"url": "https://gibt-es-nicht.invalid/plan"}));
    let up = (echo, json!({"text": "8:00 Mathe"}));
    let create = |title: &str, watch: bool| {
        engine.call("schedule.create", json!({"title": title, "prompt": "Was steht an?", "cron": "0 7 * * *", "watch": watch})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let get = |id: &str| load(engine.ctx()).into_iter().find(|s| s.id == id).unwrap();

    // Everything it asked was down: failed, with the reason, the notice and „Jetzt ausführen“.
    *plan.lock().unwrap() = (vec![down.clone()], "Heute steht nichts an.".into());
    let brief = create("Morgenbrief", false);
    engine.call("schedule.run", json!({"id": brief})).unwrap();
    let s = get(&brief);
    let issue = s.issue.clone().expect("a failed run");
    assert!(issue.text.starts_with("Der Lauf ist fehlgeschlagen: Nicht lesbar war Webseite"), "{}", issue.text);
    assert!(s.last_result.is_none(), "an answer that rests on nothing is no result");
    let notice = engine.state().inbox.iter().find(|i| i.title == "Morgenbrief").cloned().unwrap();
    assert_eq!((notice.text, notice.action.map(|a| a.command)), (issue.text, Some("schedule.run".to_string())));

    // One app worked: the run delivers what it found and clears the problem.
    *plan.lock().unwrap() = (vec![down.clone(), up.clone()], "Um 8 Uhr Mathe.".into());
    engine.call("schedule.run", json!({"id": brief})).unwrap();
    let s = get(&brief);
    assert!(s.issue.is_none(), "{:?}", s.issue);
    assert_eq!(s.last_result.as_deref(), Some("Um 8 Uhr Mathe."));

    // A watch that would stay quiet while something was down says so, also when the rest worked.
    *plan.lock().unwrap() = (vec![down, up.clone()], crate::schedules::NO_CHANGE.into());
    let watch = create("Vertretungsplan", true);
    engine.call("schedule.run", json!({"id": watch})).unwrap();
    assert!(get(&watch).issue.is_some_and(|i| i.text.contains("Webseite")), "an outage is not „keine Änderung“");
    *plan.lock().unwrap() = (vec![up], crate::schedules::NO_CHANGE.into());
    engine.call("schedule.run", json!({"id": watch})).unwrap();
    assert!(get(&watch).issue.is_none());
}

/// Which reads count (#288): the last one per app, by the connector's name; a refusal says
/// nothing about the app.
#[test]
fn a_later_read_of_the_same_app_counts() {
    use aiscraft_core::{Role, ToolCall, ToolResultInfo};
    let (engine, _) = engine_with_recording("ok");
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let conv = engine.state().current.clone().unwrap();
    // Some services number their calls anew in every round: each result belongs to the call before it.
    let step = |name: &str, outcome: &str, said: &str| {
        let mut a = crate::chat::plain_message(&conv, Role::Assistant, "");
        a.tool_calls = vec![ToolCall { id: "c0".into(), name: name.into(), arguments: json!({}), outcome: Some(outcome.into()) }];
        let mut t = crate::chat::plain_message(&conv, Role::Tool, said);
        t.tool_result = Some(ToolResultInfo { call_id: "c0".into(), name: name.into(), is_error: outcome != "ok", ..Default::default() });
        for m in [a, t] {
            engine.ctx().store(|st| st.save_message(&m)).unwrap();
        }
    };
    let now = || crate::schedules::reads(engine.ctx(), &conv, 0);
    assert!(now().failed.is_empty() && !now().worked, "no reads at all");
    step("kalender__termine", "error", "Fehler: 503 nicht erreichbar");
    step("mail__senden", "denied", "Abgelehnt");
    step("history_search", "ok", "nichts");
    assert_eq!(now().failed, vec![("kalender".to_string(), "503 nicht erreichbar".to_string())]);
    assert!(!now().worked);
    step("mail__liste", "error", "Fehler: Zeitüberschreitung");
    assert_eq!(now().failed.last().map(|f| f.1.clone()).as_deref(), Some("Zeitüberschreitung"));
    step("kalender__termine", "ok", "8:00 Mathe");
    assert_eq!(now().failed.iter().map(|f| f.0.as_str()).collect::<Vec<_>>(), ["mail"]);
    assert!(now().worked);
}

/// A service whose sign-in and model list the test switches: `(signed in, models open, model id)`.
/// Returns its address and how many chat requests it got.
#[allow(clippy::type_complexity)]
fn switchable(engine: &Engine) -> (String, std::sync::Arc<std::sync::Mutex<(bool, bool, &'static str)>>, std::sync::Arc<std::sync::atomic::AtomicUsize>) {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};
    use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
    let state = Arc::new(Mutex::new((true, false, "alt")));
    let chats = Arc::new(AtomicUsize::new(0));
    let (st, n) = (state.clone(), chats.clone());
    let url = engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut sock, _)) = listener.accept().await {
                let (st, n) = (st.clone(), n.clone());
                tokio::spawn(async move {
                    let (mut buf, mut chunk) = (Vec::new(), vec![0u8; 1 << 16]);
                    loop {
                        let k = sock.read(&mut chunk).await.unwrap_or(0);
                        buf.extend_from_slice(&chunk[..k]);
                        let s = String::from_utf8_lossy(&buf).to_lowercase();
                        let len = s.lines().find_map(|l| l.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())).unwrap_or(0);
                        if k == 0 || s.find("\r\n\r\n").is_some_and(|h| buf.len() >= h + 4 + len) {
                            break;
                        }
                    }
                    let (signed_in, open, model) = *st.lock().unwrap();
                    let list = buf.starts_with(b"GET");
                    if !list {
                        n.fetch_add(1, Ordering::SeqCst);
                    }
                    let (code, kind, body) = if !(signed_in || (list && open)) {
                        (401, "application/json", r#"{"error":{"message":"Schlüssel ungültig"}}"#.to_string())
                    } else if list {
                        (200, "application/json", json!({"data": [{"id": model}]}).to_string())
                    } else {
                        (200, "text/event-stream", format!("data: {}\n\ndata: [DONE]\n\n", json!({"choices": [{"delta": {"content": "Guten Morgen"}}]})))
                    };
                    let head = format!("HTTP/1.1 {code} X\r\ncontent-type: {kind}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                    let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                });
            }
        });
        format!("http://{addr}/v1")
    });
    (url, state, chats)
}

/// As Nod v0.11.4 (nod#2507): a missing sign-in is told once; the schedules of that service
/// then skip their runs until it is back, and a new failure after that is told anew.
#[test]
fn a_missing_sign_in_is_told_once_and_the_schedule_waits() {
    use std::sync::atomic::Ordering;
    let (engine, _) = engine_with_recording("ok");
    let (url, service, chats) = switchable(&engine);
    let backend = engine.call("backend.add", json!({"kind": "openai", "base_url": url})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": backend})).unwrap();
    let create = |title: &str| {
        engine.call("schedule.create", json!({"title": title, "prompt": "Was steht an?", "cron": "0 7 * * *", "backend": backend, "model": "alt"})).unwrap()["id"]
            .as_str()
            .unwrap()
            .to_string()
    };
    let (a, b) = (create("Morgenbrief"), create("Mails"));
    let get = |id: &str| load(engine.ctx()).into_iter().find(|s| s.id == id).unwrap();
    let due = |id: &str| engine.block_on(crate::schedules::run_due(engine.ctx(), get(id)));
    let notices = || engine.state().inbox.iter().filter(|i| i.text.contains("Bitte neu anmelden")).count();
    let messages = |id: &str| get(id).conversation_id.map_or(0, |c| engine.ctx().store(|st| st.messages(&c)).unwrap().len());

    service.lock().unwrap().0 = false;
    assert!(due(&a).is_err());
    assert_eq!((notices(), chats.load(Ordering::SeqCst)), (1, 1), "the first run fails and says so");
    assert!(get(&a).issue.is_some_and(|i| i.text.contains("setzt der Zeitplan aus")));
    let told = messages(&a);

    // Its next run and the other schedule's: no model request, no message, the reason in the list.
    assert!(due(&a).is_err() && due(&b).is_err());
    assert_eq!((notices(), chats.load(Ordering::SeqCst)), (1, 1));
    assert_eq!((messages(&a), messages(&b)), (told, 0));
    assert!(get(&b).issue.is_some() && get(&b).last_run.is_some() && get(&b).enabled);

    // The service lists its models without a sign-in: the run is tried, fails, and stays silent.
    service.lock().unwrap().1 = true;
    assert!(due(&a).is_err());
    assert_eq!((notices(), chats.load(Ordering::SeqCst), messages(&a)), (1, 2, told));

    // The person's own click answers aloud.
    assert!(engine.call("schedule.run", json!({"id": a})).is_err());
    assert_eq!(notices(), 2);

    // Signed in again: both run by themselves, and the next time is told anew.
    *service.lock().unwrap() = (true, false, "alt");
    let c = create("Nachzügler");
    due(&c).unwrap();
    assert!(get(&a).signed_out.is_none(), "any schedule's run that worked counts for all");
    due(&a).unwrap();
    assert!(get(&a).issue.is_none() && get(&a).signed_out.is_none() && get(&b).signed_out.is_none());
    due(&b).unwrap();
    assert!(get(&b).issue.is_none());
    service.lock().unwrap().0 = false;
    assert!(due(&b).is_err());
    assert_eq!(notices(), 3);
}

/// As Nod v0.11.4 (nod#2493): the daily look finds new models and leaves everything else alone.
#[test]
fn new_models_appear_without_a_restart() {
    let (engine, _) = engine_with_recording("ok");
    let (url, service, _) = switchable(&engine);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "alt"})).unwrap();
    let models = || engine.state().backend(&id).unwrap().models.iter().map(|m| m.id.clone()).collect::<Vec<_>>();
    assert_eq!(models(), ["alt"]);
    service.lock().unwrap().2 = "neu";
    assert!(engine.block_on(crate::commands::refresh_models(engine.ctx())));
    assert_eq!(models(), ["neu"]);
    assert_eq!(engine.state().selection.model_id, "alt", "the chosen model is the person's");
    // Not reachable: asked again later; list and status stay.
    service.lock().unwrap().0 = false;
    assert!(!engine.block_on(crate::commands::refresh_models(engine.ctx())));
    assert_eq!(models(), ["neu"]);
    assert!(matches!(engine.state().backend(&id).unwrap().status, crate::BackendStatus::Ready { .. }));
}
