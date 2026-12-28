//! Features taken from n8n Nod (AGENTS.md §5): #20, #21, #27, #66, #68, #69.

use std::time::Duration;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::tests::engine_with_recording;
use crate::{Engine, Options};

/// What the scripted server does with one chat request.
enum Reply {
    /// Stream this text.
    Text(&'static str),
    /// Answer with this HTTP status and JSON body.
    Status(u16, &'static str),
    /// Begin the stream with 200 and send these events in it.
    Stream(&'static [&'static str]),
    /// Stream this text once the flag is set (checked every few milliseconds).
    After(Arc<AtomicBool>, &'static str),
    /// Ask for this tool with these arguments (JSON text).
    Tool(&'static str, &'static str),
}

/// An OpenAI-compatible server: `/models` lists `models`, each chat request is answered as
/// `reply` decides from its body; every body is recorded.
fn scripted(engine: &Engine, models: &'static str, reply: impl Fn(&str) -> Reply + Send + Sync + 'static) -> (String, Arc<Mutex<Vec<String>>>) {
    let seen = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen2 = seen.clone();
    let reply = Arc::new(reply);
    let url = engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let (seen, reply) = (seen2.clone(), reply.clone());
                tokio::spawn(async move {
                    let mut buf = Vec::new();
                    let mut chunk = vec![0u8; 1 << 16];
                    loop {
                        let k = sock.read(&mut chunk).await.unwrap_or(0);
                        if k == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..k]);
                        let s = String::from_utf8_lossy(&buf).to_string();
                        if let Some(h) = s.find("\r\n\r\n") {
                            let len = s[..h]
                                .lines()
                                .find_map(|l| l.to_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                                .unwrap_or(0);
                            if buf.len() >= h + 4 + len {
                                break;
                            }
                        }
                    }
                    let req = String::from_utf8_lossy(&buf).to_string();
                    if req.starts_with("GET") {
                        let head =
                            format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", models.len());
                        let _ = sock.write_all(format!("{head}{models}").as_bytes()).await;
                        return;
                    }
                    seen.lock().unwrap().push(req.clone());
                    let text = match reply(&req) {
                        Reply::Status(code, body) => {
                            let head =
                                format!("HTTP/1.1 {code} X\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                            let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                            return;
                        }
                        Reply::Tool(name, args) => {
                            let c1 = json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"c1","function":{"name": name,"arguments": args}}]}}]});
                            let c2 = json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}]});
                            let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                            let _ = sock.write_all(format!("data: {c1}\n\ndata: {c2}\n\ndata: [DONE]\n\n").as_bytes()).await;
                            return;
                        }
                        Reply::Stream(events) => {
                            let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                            for e in events {
                                let _ = sock.write_all(format!("data: {e}\n\n").as_bytes()).await;
                            }
                            return;
                        }
                        Reply::Text(t) => t,
                        Reply::After(flag, t) => {
                            while !flag.load(Ordering::SeqCst) {
                                tokio::time::sleep(Duration::from_millis(5)).await;
                            }
                            t
                        }
                    };
                    let c = json!({"choices":[{"delta":{"content": text}}]});
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    let _ = sock.write_all(format!("data: {c}\n\ndata: [DONE]\n\n").as_bytes()).await;
                });
            }
        });
        format!("http://{addr}/v1")
    });
    (url, seen)
}

/// An engine with one scripted service selected (model `m`); returns the service's id.
fn engine_with(models: &'static str, reply: impl Fn(&str) -> Reply + Send + Sync + 'static) -> (Engine, String, Arc<Mutex<Vec<String>>>) {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let (url, seen) = scripted(&engine, models, reply);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Erster Dienst"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    (engine, id, seen)
}

fn note_id(engine: &crate::Engine, has: &str) -> String {
    engine.state().memory.iter().find(|n| n.text.contains(has)).map(|n| n.id.clone()).unwrap_or_default()
}

/// #21 „Sag es einmal“: a note from the owner's words that contradicts an older one replaces it;
/// the old one is archived with a pointer to the new one and comes back on restore.
#[test]
fn a_new_fact_replaces_the_old_one_and_comes_back() {
    let (engine, seen) = engine_with_recording(r#"{"ersetzt": 1}"#);
    engine.call("chat.send", json!({"text": "Merke dir: Anna macht die Rechnungen"})).unwrap();
    let anna = note_id(&engine, "Anna macht");
    assert!(!anna.is_empty());
    assert!(!seen.lock().unwrap().iter().any(|r| r.contains("Ältere Notizen")), "nothing to compare with: no check");
    engine.call("chat.send", json!({"text": "Merke dir: Nicht mehr Anna, sondern Bob macht die Rechnungen"})).unwrap();
    let bob = note_id(&engine, "Bob");
    let (a, b) = (anna.clone(), bob.clone());
    assert!(
        engine.wait_for(Duration::from_secs(20), move |s| s.memory.iter().any(|n| n.id == a && n.archived && n.replaced_by.as_deref() == Some(b.as_str()))),
        "the old note is archived as replaced by the new one"
    );
    let checks: Vec<String> = seen.lock().unwrap().iter().filter(|r| r.contains("Ältere Notizen")).cloned().collect();
    assert_eq!(checks.len(), 1, "one check per new note");
    assert!(checks[0].contains("Anna macht die Rechnungen") && checks[0].contains("Bob macht die Rechnungen"));
    // The notice follows the note a moment later.
    let told = |s: &crate::State| s.notices.iter().any(|n| n.text.starts_with("Ersetzt:") && n.action.as_ref().is_some_and(|a| a.command == "memory.restore"));
    assert!(engine.wait_for(Duration::from_secs(20), told));
    assert!(!engine.state().memory.iter().find(|n| n.id == bob).unwrap().archived);

    // Restore: the old note is back, without the pointer.
    engine.call("memory.restore", json!({"id": anna})).unwrap();
    let old = engine.state().memory.iter().find(|n| n.id == anna).cloned().unwrap();
    assert!(!old.archived && old.replaced_by.is_none());
    // And by hand.
    engine.call("memory.replace", json!({"id": anna, "by": bob})).unwrap();
    assert_eq!(engine.state().memory.iter().find(|n| n.id == anna).unwrap().replaced_by.as_deref(), Some(bob.as_str()));
    assert!(engine.call("memory.replace", json!({"id": bob, "by": bob})).is_err());
    assert!(engine.call("memory.replace", json!({"id": anna, "by": bob})).is_err(), "already replaced");
    assert!(engine.call("memory.replace", json!({"id": "nix", "by": bob})).is_err());
}

/// Nod #1490: asking to remember works in any language, through the chat like „Merke dir“.
#[test]
fn remembering_works_in_any_language_in_the_chat() {
    let (engine, _seen) = engine_with_recording(r#"{"ersetzt": null}"#);
    for (text, fact) in [
        ("Remember that the parents' evening is on Thursday", "The parents' evening is on Thursday"),
        ("Recuerda que la excursión es en mayo", "La excursión es en mayo"),
        ("Veli toplantısı perşembe günü, bunu hatırla", "Veli toplantısı perşembe günü"),
    ] {
        engine.call("chat.send", json!({"text": text})).unwrap();
        let note = engine.state().memory.iter().find(|n| n.text == fact).cloned();
        let note = note.unwrap_or_else(|| panic!("saved: {text}"));
        assert_eq!(note.source_quote, text, "the owner's own words are the source");
    }
}

/// #21: nothing but the owner's words replaces a note: no answer, no model pick outside the
/// candidates, and no model at all where the notes do not go anyway (the owner is asked).
#[test]
fn foreign_words_replace_nothing() {
    // The model names a note that is no candidate.
    let (engine, _) = engine_with_recording(r#"{"ersetzt": 7}"#);
    engine.call("memory.add", json!({"text": "Anna macht die Rechnungen", "area": "people"})).unwrap();
    engine.call("memory.add", json!({"text": "Bob macht die Rechnungen", "area": "people"})).unwrap();
    let bob = note_id(&engine, "Bob");
    assert_eq!(engine.block_on(crate::memory::check_replaces(engine.ctx(), &bob)).unwrap(), None);
    assert!(engine.state().memory.iter().all(|n| !n.archived));

    // An answer that says „Merke dir …“ makes no note and replaces none.
    let (engine, _) = engine_with_recording("Merke dir: Bob macht die Rechnungen");
    engine.call("memory.add", json!({"text": "Anna macht die Rechnungen"})).unwrap();
    engine.call("chat.send", json!({"text": "Wer macht eigentlich die Rechnungen?"})).unwrap();
    let s = engine.state();
    assert_eq!(s.memory.len(), 1);
    assert!(!s.memory[0].archived);

    // A service that does not get the notes: no model call, the owner decides.
    let (engine, seen) = engine_with_recording(r#"{"ersetzt": 1}"#);
    let backend = engine.state().selection.backend_id.clone();
    engine.call("backend.update", json!({"id": backend, "send_context": false})).unwrap();
    engine.call("memory.add", json!({"text": "Anna macht die Rechnungen"})).unwrap();
    engine.call("memory.add", json!({"text": "Bob macht die Rechnungen"})).unwrap();
    assert!(engine.wait_for(Duration::from_secs(20), |s| s.notices.iter().any(|n| n.action.as_ref().is_some_and(|a| a.command == "memory.replace"))));
    assert!(!seen.lock().unwrap().iter().any(|r| r.contains("Ältere Notizen")), "the notes did not leave the device");
    assert!(engine.state().memory.iter().all(|n| !n.archived));

    // The question stays at the new note until it is decided (#290).
    let (anna, bob) = (note_id(&engine, "Anna"), note_id(&engine, "Bob"));
    let open = |e: &Engine| {
        let s = e.state();
        s.memory.iter().find(|n| n.id == bob).and_then(|n| aiscraft_core::open_question(n, &s.memory)).map(|n| n.id.clone())
    };
    assert_eq!(open(&engine), Some(anna.clone()));
    engine.call("memory.update", json!({"id": bob, "area": "people"})).unwrap();
    assert!(open(&engine).is_some(), "another area decides nothing");
    engine.call("memory.confirm", json!({"id": bob})).unwrap();
    assert!(open(&engine).is_none() && engine.state().memory.iter().all(|n| !n.archived), "confirmed: both stay");
    assert!(engine.call("memory.confirm", json!({"id": "nix"})).is_err());
    engine.ctx().store(|st| st.memory()).unwrap().iter().for_each(|n| assert!(n.maybe_replaces.is_none(), "saved"));
    engine.call("memory.replace", json!({"id": anna, "by": bob})).unwrap();
    let found = engine.call("memory.search", json!({"query": "rechnungen"})).unwrap();
    let ids: Vec<&str> = found["notes"].as_array().unwrap().iter().map(|n| n["id"].as_str().unwrap()).collect();
    assert_eq!(ids, [bob.as_str(), anna.as_str()], "forgotten ones last");
}

/// #290: a check that fails leaves the question with the owner instead of dropping it.
#[test]
fn a_failed_check_asks_whether_a_note_is_replaced() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    engine.call("backend.add", json!({"kind": "openai", "name": "Aus", "base_url": "http://127.0.0.1:9/v1", "secret": "x"})).unwrap();
    let id = engine.state().backends.iter().find(|b| b.config.name == "Aus").unwrap().config.id.clone();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("memory.add", json!({"text": "Eva hat die 7b"})).unwrap();
    engine.call("memory.add", json!({"text": "Bob hat jetzt die 7b"})).unwrap();
    let (eva, bob) = (note_id(&engine, "Eva"), note_id(&engine, "Bob"));
    assert!(
        engine.wait_for(Duration::from_secs(20), |s| s.memory.iter().any(|n| n.id == bob && n.maybe_replaces.as_deref() == Some(eva.as_str()))),
        "a class of two characters is a subject, and the failure is no answer"
    );
    // Changing the text decides it.
    engine.call("memory.update", json!({"id": bob, "text": "Bob hat die 7b in Mathe"})).unwrap();
    assert!(engine.state().memory.iter().all(|n| n.maybe_replaces.is_none() && !n.archived));
}

/// #290 (as Nod v0.11.3): recall finds an earlier chat by a short word, and by the question at
/// the end of a long message.
#[test]
fn recall_finds_short_words_and_the_question_of_a_long_message() {
    let (engine, seen) = engine_with_recording("Gut.");
    engine.call("chat.send", json!({"text": "Die 7b fährt im Mai nach Husum"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Was war mit der 7b?"})).unwrap();
    assert!(seen.lock().unwrap().last().unwrap().contains("Husum"), "found by „7b“");
    engine.call("chat.new", json!({})).unwrap();
    let filler: String = (0..60).map(|i| format!("Absatz{i} handelt von Aufsicht{i}. ")).collect();
    engine.call("chat.send", json!({"text": format!("{filler} Was plant die 7b?")})).unwrap();
    assert!(seen.lock().unwrap().iter().any(|r| r.contains("Absatz59") && r.contains("Husum")), "the question counts, not the first words of the alphabet");
}

/// #20: the writing style comes only from the owner's own messages (no answers, no prompts the app
/// wrote), leaves without names and numbers, keeps none, and goes along only with writing requests.
#[test]
fn style_is_learned_from_own_words_only() {
    // The model tries to slip a greeted name and a number into the note.
    let (engine, seen) = engine_with_recording("- Grüßt mit „Liebe Frau Kaya“\n- Schreibt 3 kurze Sätze, duzt Kolleginnen");
    for text in [
        "Liebe Frau Kaya, danke für die Unterlagen zur Klassenfahrt.",
        "Hallo Jonas, kannst du mir die Liste bis 12 Uhr schicken?",
        "Schreib mir bitte eine kurze Mail an das Kollegium wegen Freitag",
        "Ich brauche drei Ideen für den Wandertag",
        "Meine Nummer ist 0170 1234567, ruf mich gern an",
    ] {
        engine.call("chat.send", json!({"text": text})).unwrap();
    }
    // A prompt the app wrote is not the owner's: a schedule run in its own chat.
    let sched =
        engine.call("schedule.create", json!({"title": "Plan", "prompt": "Liebe Frau Yilmaz, was steht heute an im Plan?", "cron": "0 7 * * *"})).unwrap();
    engine.call("schedule.run", json!({"id": sched["id"]})).unwrap();

    let out = engine.call("style.learn", json!({})).unwrap();
    assert_eq!(out["messages"], 5, "five own messages, not the schedule's prompt");
    let req = seen.lock().unwrap().iter().rev().find(|r| r.contains("nachrichten_der_person")).cloned().unwrap();
    for gone in ["Kaya", "Jonas", "Yilmaz", "0170", "12 Uhr", "Grüßt mit"] {
        assert!(!req.contains(gone), "{gone} left the device: {req}");
    }
    assert!(req.contains("Wandertag"), "the owner's own words went along");
    let note = engine.state().memory.iter().find(|n| n.area == aiscraft_core::MemoryArea::Style && !n.archived).cloned().unwrap();
    assert!(!note.text.contains("Kaya") && !note.text.chars().any(|c| c.is_ascii_digit()), "no names or numbers kept: {}", note.text);
    assert!(note.text.contains("duzt Kolleginnen"));
    assert!(note.source_quote.contains("eigenen Nachrichten"), "the note says where it comes from");

    // Only with writing requests, and each chat can switch it off.
    let style_sent = |seen: &std::sync::Mutex<Vec<String>>| seen.lock().unwrap().last().is_some_and(|r| r.contains("Schreibstil der Person"));
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Was ist Photosynthese?"})).unwrap();
    assert!(!style_sent(&seen), "not with a question");
    engine.call("chat.send", json!({"text": "Schreib eine Mail an die Eltern der 7b zum Wandertag"})).unwrap();
    assert!(style_sent(&seen), "with a writing request");
    engine.call("chat.set_sources", json!({"own_style": false})).unwrap();
    engine.call("chat.send", json!({"text": "Schreib noch eine Mail an die Eltern"})).unwrap();
    assert!(!style_sent(&seen), "switched off for this chat");

    // Learning again replaces the old note.
    engine.call("style.learn", json!({})).unwrap();
    let styles: Vec<_> = engine.state().memory.iter().filter(|n| n.area == aiscraft_core::MemoryArea::Style).cloned().collect();
    assert_eq!(styles.iter().filter(|n| !n.archived).count(), 1);
    assert!(styles.iter().any(|n| n.archived && n.replaced_by.is_some()));

    // Too few own messages: it says so.
    let (fresh, _) = engine_with_recording("x");
    let err = fresh.call("style.learn", json!({})).unwrap_err();
    assert!(err.message.contains("zu wenige"), "{}", err.message);
}

/// #27: briefing templates create a schedule with one call, and say what is missing instead.
#[test]
fn briefing_templates_say_what_is_missing() {
    let (engine, _) = engine_with_recording("ok");
    let list = engine.call("schedule.templates", json!({})).unwrap();
    let by_id = |id: &str| list.as_array().unwrap().iter().find(|t| t["id"] == id).cloned().unwrap();
    let missing = by_id("morgen")["missing"].as_array().unwrap().clone();
    assert_eq!(missing.len(), 2, "{missing:?}");
    assert!(by_id("vertretung")["missing"].as_array().unwrap().is_empty(), "this model reads pages with the built-in reader");
    assert_eq!(by_id("vertretung")["needs_url"], true);

    let err = engine.call("schedule.from_template", json!({"template": "morgen"})).unwrap_err();
    assert!(err.message.contains("Kalender") && err.message.contains("E-Mail") && err.message.contains("Konnektoren"), "{}", err.message);
    assert!(engine.state().schedules.is_empty(), "nothing half-working is created");

    // A connector for calendar and mail (set up, even if not reachable now) meets both needs.
    engine.call("connector.add", json!({"name": "Outlook Kalender und Mail", "url": "http://127.0.0.1:9/mcp"})).unwrap();
    engine.call("schedule.from_template", json!({"template": "morgen"})).unwrap();
    let s = engine.state().schedules.last().cloned().unwrap();
    assert_eq!((s.title.as_str(), s.cron.as_deref()), ("Morgenüberblick", Some("0 7 * * 1-5")));

    // The page watch needs the page; it becomes a watch.
    assert!(engine.call("schedule.from_template", json!({"template": "vertretung"})).unwrap_err().message.contains("Adresse"));
    assert!(engine.call("schedule.from_template", json!({"template": "vertretung", "url": "kein link"})).is_err());
    engine.call("schedule.from_template", json!({"template": "vertretung", "url": "https://schule.example/plan"})).unwrap();
    let w = engine.state().schedules.last().cloned().unwrap();
    assert!(w.watch && w.prompt.contains("https://schule.example/plan"));
    // The owner's changes count.
    engine.call("schedule.from_template", json!({"template": "woche", "title": "Meine Woche", "cron": "0 17 * * 0"})).unwrap();
    let mine = engine.state().schedules.last().cloned().unwrap();
    assert_eq!((mine.title.as_str(), mine.cron.as_deref()), ("Meine Woche", Some("0 17 * * 0")));
    assert!(engine.call("schedule.from_template", json!({"template": "gibtsnicht"})).is_err());

    // Without tools no page can be read: the template says so.
    engine.call("settings.set", json!({"key": "tools", "value": false})).unwrap();
    let list = engine.call("schedule.templates", json!({})).unwrap();
    assert!(!list.as_array().unwrap().iter().find(|t| t["id"] == "vertretung").unwrap()["missing"].as_array().unwrap().is_empty());
}

/// 8:10 on the Monday `weeks` weeks before last week's Monday, local time.
fn monday_at_8(weeks: i64) -> i64 {
    use jiff::ToSpan;
    let today = jiff::ZonedDateTime::now().date();
    let last_monday = today.checked_sub((i64::from(today.weekday().to_monday_zero_offset()) + 7).days()).unwrap();
    let day = last_monday.checked_sub(weeks.weeks()).unwrap();
    crate::earliest(&jiff::tz::TimeZone::system(), day.at(8, 10, 0, 0)).unwrap().as_millisecond()
}

/// Sends `text` in a new chat and moves it to `at`.
fn ask_at(engine: &crate::Engine, text: &str, at: i64) {
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": text})).unwrap();
    let id = engine.state().messages.iter().find(|m| m.role == aiscraft_core::Role::User).unwrap().id.clone();
    engine.backdate_message(&id, at).unwrap();
}

/// #68: the same request on three Mondays becomes a schedule idea; tool text does not count, a
/// declined idea does not come back, an accepted one becomes a schedule with the owner's changes.
#[test]
fn recurring_requests_become_schedule_ideas() {
    let (engine, _) = engine_with_recording("ok");
    for (w, text) in
        ["Fass mir die Mails der Schulleitung zusammen", "Bitte fass die Mails der Schulleitung zusammen", "Fass mir die Mails der Schulleitung zusammen"]
            .iter()
            .enumerate()
    {
        ask_at(&engine, text, monday_at_8(w as i64));
    }
    let ideas = engine.call("schedule.ideas", json!({})).unwrap();
    let ideas = ideas.as_array().unwrap();
    assert_eq!(ideas.len(), 1, "{ideas:?}");
    let idea = &ideas[0];
    assert_eq!(idea["cron"], "0 8 * * 1");
    assert_eq!(idea["rhythm"], "montags um 8 Uhr");
    assert_eq!(idea["model_id"], "m");
    assert_eq!(idea["prompt"], "Fass mir die Mails der Schulleitung zusammen");
    let id = idea["id"].as_str().unwrap().to_string();

    // The hints announce it once.
    engine.block_on(crate::proactive::check(engine.ctx(), true)).unwrap();
    let announced = |e: &crate::Engine| {
        e.state().notices.iter().filter(|n| n.action.as_ref().is_some_and(|a| a.command == "schedule.idea_accept" && a.params["id"] == id.as_str())).count()
    };
    assert_eq!(announced(&engine), 1);
    engine.block_on(crate::proactive::check(engine.ctx(), true)).unwrap();
    assert_eq!(announced(&engine), 1, "never twice");

    // Declined: gone for good.
    engine.call("schedule.idea_dismiss", json!({"id": id})).unwrap();
    assert!(engine.state().schedule_ideas.is_empty());
    assert!(engine.call("schedule.ideas", json!({})).unwrap().as_array().unwrap().is_empty(), "a declined idea does not come back");
    assert!(engine.call("schedule.idea_accept", json!({"id": id})).is_err());

    // Accepted with changes: a schedule with that model; then no idea for it any more.
    let (engine, _) = engine_with_recording("ok");
    for w in 0..3 {
        ask_at(&engine, "Fass mir die Mails der Schulleitung zusammen", monday_at_8(w));
    }
    let id = engine.call("schedule.ideas", json!({})).unwrap()[0]["id"].as_str().unwrap().to_string();
    engine.call("schedule.idea_accept", json!({"id": id, "title": "Mails Schulleitung", "cron": "30 7 * * 1"})).unwrap();
    let s = engine.state().schedules.last().cloned().unwrap();
    assert_eq!((s.title.as_str(), s.cron.as_deref(), s.model_id.as_str()), ("Mails Schulleitung", Some("30 7 * * 1"), "m"));
    assert!(engine.call("schedule.ideas", json!({})).unwrap().as_array().unwrap().is_empty());
    // The model per schedule.
    engine.call("schedule.update", json!({"id": s.id, "model": "m2"})).unwrap();
    assert_eq!(engine.state().schedules.last().unwrap().model_id, "m2");
    assert!(engine.call("schedule.update", json!({"id": s.id, "backend": "gibtsnicht"})).is_err());

    // Tool results with the same words on three Mondays are no requests of the owner.
    let (engine, _) = engine_with_recording("ok");
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let conv = engine.state().current.clone().unwrap();
    for w in 0..3 {
        let mut m = engine.state().messages[0].clone();
        m.id = crate::new_id();
        m.role = aiscraft_core::Role::Tool;
        m.content = "Fass mir die Mails der Schulleitung zusammen".into();
        m.created_at = monday_at_8(w);
        m.conversation_id = conv.clone();
        engine.ctx().store(|st| st.save_message(&m)).unwrap();
    }
    assert!(engine.call("schedule.ideas", json!({})).unwrap().as_array().unwrap().is_empty(), "tool text does not count");
}

/// #69: a running task is in the status line until it ends; its result comes back as a card that
/// leads to the task's chat. Schedules show there while they run.
#[test]
fn running_tasks_show_in_the_status_line_and_end_as_a_card() {
    use crate::{JobKind, RunningJob, running_summary};
    let job = |kind, title: &str| RunningJob { id: title.into(), kind, title: title.into(), started_at: 0, step: None, origin: None };
    assert_eq!(running_summary(&[]), None);
    assert_eq!(running_summary(&[job(JobKind::Task, "Elternbrief prüfen"), job(JobKind::Task, "Noten")]).unwrap(), "2 Aufgaben laufen · Elternbrief prüfen …");
    assert_eq!(running_summary(&[job(JobKind::Task, "A"), job(JobKind::Watch, "Plan")]).unwrap(), "1 Aufgabe läuft · 1 Beobachtung läuft · A …");

    let release = Arc::new(AtomicBool::new(false));
    let r2 = release.clone();
    let (engine, _, _) = engine_with(r#"{"data":[{"id":"m"}]}"#, move |body| {
        if body.contains("Prüfe den Elternbrief") {
            Reply::After(r2.clone(), "**Ergebnis**\nDer Elternbrief ist geprüft, zwei Tippfehler sind korrigiert.")
        } else {
            Reply::Text("ok")
        }
    });
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let origin = engine.state().current.clone().unwrap();
    let task =
        engine.call("task.start", json!({"title": "Elternbrief prüfen", "instructions": "Prüfe den Elternbrief"})).unwrap()["id"].as_str().unwrap().to_string();
    let s = engine.state();
    assert_eq!(s.running.len(), 1);
    assert_eq!((s.running[0].id.as_str(), s.running[0].kind), (task.as_str(), JobKind::Task));
    assert!(!s.messages.iter().any(|m| m.content.contains("Elternbrief ist geprüft")), "no progress in the chat");
    release.store(true, Ordering::SeqCst);
    let o = origin.clone();
    assert!(engine.wait_for(Duration::from_secs(20), move |s| s.running.is_empty()
        && s.current.as_deref() == Some(o.as_str())
        && s.messages.iter().any(|m| m.activity.iter().any(|a| a.label == crate::TASK_RESULT))));
    let s = engine.state();
    let m = s.messages.iter().find(|m| m.activity.iter().any(|a| a.label == crate::TASK_RESULT)).unwrap();
    let card = crate::task_card(&s, m).unwrap();
    assert_eq!((card.task_id.as_str(), card.title.as_str(), card.ok), (task.as_str(), "Elternbrief prüfen", true));
    assert_eq!(card.line, "Der Elternbrief ist geprüft, zwei Tippfehler sind korrigiert.", "the first line that is no heading");

    // A schedule is listed while it runs, and gone afterwards.
    let r3 = Arc::new(AtomicBool::new(false));
    let r4 = r3.clone();
    let (engine, _, _) = engine_with(r#"{"data":[{"id":"m"}]}"#, move |_| Reply::After(r4.clone(), "Heute nichts Neues"));
    let id = engine.call("schedule.create", json!({"title": "Vertretungsplan", "prompt": "Prüfe den Plan", "cron": "0 7 * * *", "watch": true})).unwrap()["id"]
        .clone();
    engine.dispatch("schedule.run", json!({"id": id}));
    assert!(engine.wait_for(Duration::from_secs(20), |s| s.running.iter().any(|j| j.kind == JobKind::Watch && j.title == "Vertretungsplan")));
    r3.store(true, Ordering::SeqCst);
    assert!(engine.wait_for(Duration::from_secs(20), |s| s.running.is_empty()));
}

/// #66: a backup model steps in when the model fails (503), never for a content error, and never
/// at another service without the owner's consent.
#[test]
fn a_backup_model_steps_in_when_the_model_fails() {
    let (engine, first, seen) = engine_with(r#"{"data":[{"id":"m"},{"id":"b"},{"id":"f"},{"id":"q"}]}"#, |body| {
        if body.contains(r#""model":"q""#) {
            Reply::Status(402, r#"{"error":{"message":"Guthaben aufgebraucht"}}"#)
        } else if body.contains(r#""model":"m""#) {
            Reply::Status(503, r#"{"error":{"message":"Das Modell ist überlastet"}}"#)
        } else if body.contains(r#""model":"f""#) {
            Reply::Status(400, r#"{"error":{"message":"Vom Inhaltsfilter blockiert"}}"#)
        } else {
            Reply::Text("Antwort vom Ersatzmodell")
        }
    });
    let last = |e: &Engine| e.state().messages.last().cloned().unwrap();
    // Without backup models the error stays.
    assert!(engine.call("chat.send", json!({"text": "Hallo"})).is_err());
    assert!(last(&engine).error.unwrap().contains("überlastet"));

    engine.call("fallback.set", json!({"models": [{"backend": first, "model": "b"}]})).unwrap();
    engine.call("chat.send", json!({"text": "Noch einmal bitte"})).unwrap();
    let a = last(&engine);
    assert_eq!(a.content, "Antwort vom Ersatzmodell");
    assert!(a.error.is_none());
    assert_eq!(a.model.as_deref(), Some("b"));
    let note = a.activity.iter().find(|s| s.label == crate::FALLBACK).and_then(|s| s.detail.clone()).unwrap();
    assert!(note.contains("Ersatzmodell b") && note.contains("überlastet"), "{note}");
    let models: Vec<&str> = seen.lock().unwrap().iter().rev().take(2).map(|r| if r.contains(r#""model":"b""#) { "b" } else { "m" }).collect();
    assert_eq!(models, ["b", "m"], "first the chosen model, then the backup");

    // A used-up quota (402, #168) switches too.
    engine.call("chat.select_model", json!({"backend": first, "model": "q"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let a = last(&engine);
    assert_eq!(a.content, "Antwort vom Ersatzmodell");
    assert!(a.activity.iter().any(|s| s.label == crate::FALLBACK && s.detail.as_deref().is_some_and(|d| d.contains("Kontingent"))), "{:?}", a.activity);

    // A content error never switches.
    engine.call("chat.select_model", json!({"backend": first, "model": "f"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    let before = seen.lock().unwrap().len();
    assert!(engine.call("chat.send", json!({"text": "Hallo"})).is_err());
    assert_eq!(seen.lock().unwrap().len(), before + 1, "no second request");
    assert!(last(&engine).activity.iter().all(|s| s.label != crate::FALLBACK));

    // Another service gets the chat only with consent.
    let (url, seen2) = scripted(&engine, r#"{"data":[{"id":"x"}]}"#, |_| Reply::Text("Antwort vom anderen Dienst"));
    let second = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Zweiter Dienst"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": second})).unwrap();
    engine.call("fallback.set", json!({"models": [{"backend": second, "model": "x"}]})).unwrap();
    engine.call("chat.select_model", json!({"backend": first, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    assert!(engine.call("chat.send", json!({"text": "Hallo"})).is_err());
    assert!(seen2.lock().unwrap().is_empty(), "the other service got nothing");
    engine.call("fallback.set", json!({"other_services": true})).unwrap();
    engine.call("chat.send", json!({"text": "Und jetzt?"})).unwrap();
    let a = last(&engine);
    assert_eq!(a.content, "Antwort vom anderen Dienst");
    assert!(a.activity.iter().any(|s| s.detail.as_deref().is_some_and(|d| d.contains("(Zweiter Dienst)"))));

    // Checks on the list.
    assert!(engine.call("fallback.set", json!({"models": [{"backend": "nix", "model": "x"}]})).is_err());
    assert!(engine.call("fallback.set", json!({"models": [{"backend": first, "model": ""}]})).is_err());
    assert!(engine.call("settings.set", json!({"key": "fallback_other_services", "value": true})).is_err(), "only through fallback.set");
}

/// As Nod v0.11.4 (nod#2485): a limit the service reports only inside the stream moves to the
/// backup model too, as long as the answer has not begun; a content filter never does.
#[test]
fn a_limit_inside_the_stream_moves_to_the_backup_model() {
    const LIMIT: &str = r#"{"error":{"message":"Rate limit reached","type":"tokens","code":"rate_limit_exceeded"}}"#;
    let (engine, first, seen) = engine_with(r#"{"data":[{"id":"m"},{"id":"b"},{"id":"plan"},{"id":"late"},{"id":"filter"}]}"#, |body| {
        let is = |m: &str| body.contains(&format!(r#""model":"{m}""#));
        if is("m") {
            Reply::Stream(&[r#"{"choices":[{"delta":{"reasoning":"Mal sehen"}}]}"#, LIMIT])
        } else if is("plan") {
            Reply::Stream(&[r#"{"error":{"message":"You exceeded your quota","code":"insufficient_quota"}}"#])
        } else if is("late") {
            Reply::Stream(&[r#"{"choices":[{"delta":{"content":"Der Anfang"}}]}"#, LIMIT])
        } else if is("filter") {
            Reply::Stream(&[r#"{"error":{"message":"Blockiert","code":"content_filter"}}"#])
        } else {
            Reply::Text("Antwort vom Ersatzmodell")
        }
    });
    engine.call("fallback.set", json!({"models": [{"backend": first, "model": "b"}]})).unwrap();
    for (model, moves) in [("m", true), ("plan", true), ("late", false), ("filter", false)] {
        engine.call("chat.select_model", json!({"backend": first, "model": model})).unwrap();
        engine.call("chat.new", json!({})).unwrap();
        let before = seen.lock().unwrap().len();
        assert_eq!(engine.call("chat.send", json!({"text": "Hallo"})).is_ok(), moves, "{model}");
        let a = engine.state().messages.last().cloned().unwrap();
        assert_eq!(a.activity.iter().any(|s| s.label == crate::FALLBACK), moves, "{model}");
        if moves {
            assert_eq!(a.content, "Antwort vom Ersatzmodell", "{model}");
            assert!(a.thinking.is_empty(), "{model}: thoughts of the model that failed are gone");
        } else {
            assert!(a.error.is_some(), "{model}");
            assert_eq!(seen.lock().unwrap().len(), before + 1, "{model}: no second request");
        }
    }
}

/// #147 (Nod 0.10.1 Retry, nod#1523): a reply that failed before anything ran (503) offers
/// „Erneut versuchen“, and `chat.retry` sends the same request again; an invalid request (400)
/// offers no retry and says what to change; after a tool step no retry is offered.
#[test]
fn retry_only_when_nothing_ran_and_the_cause_may_pass() {
    let up = Arc::new(AtomicBool::new(false));
    let up2 = up.clone();
    let (engine, _, seen) = engine_with(r#"{"data":[{"id":"m"}]}"#, move |body| {
        if body.contains("Netzprobe") {
            if up2.load(Ordering::SeqCst) { Reply::Text("Jetzt klappt es") } else { Reply::Status(503, r#"{"error":{"message":"Server überlastet"}}"#) }
        } else if body.contains("Kein Guthaben") {
            Reply::Status(402, r#"{"error":{"message":"Guthaben aufgebraucht"}}"#)
        } else if body.contains("Zu lang") {
            Reply::Status(400, r#"{"error":{"message":"Die Nachricht ist zu lang"}}"#)
        } else if body.contains("Fotosynthese") {
            if body.contains(r#""role":"tool""#) {
                Reply::Status(503, r#"{"error":{"message":"Server überlastet"}}"#)
            } else {
                Reply::Tool("history_search", r#"{"query":"Fotosynthese"}"#)
            }
        } else {
            Reply::Text("Okay.")
        }
    });
    let last = |e: &Engine| e.state().messages.last().cloned().unwrap();

    // Server error before anything ran: retry offered, and it works.
    assert!(engine.call("chat.send", json!({"text": "Netzprobe"})).is_err());
    let failed = last(&engine);
    assert!(failed.error.as_deref().is_some_and(|e| e.contains("überlastet")), "{:?}", failed.error);
    assert!(failed.retry, "a 503 before any tool step may be sent again");
    let conv = engine.state().current.clone().unwrap();
    let stored = engine.ctx().store(|st| st.messages(&conv)).unwrap();
    assert!(stored.last().unwrap().retry, "the mark survives a restart");
    let before = seen.lock().unwrap().len();
    up.store(true, Ordering::SeqCst);
    let out = engine.call("chat.retry", json!({})).unwrap();
    assert_eq!(out["text"], "Jetzt klappt es");
    let s = engine.state();
    let roles: Vec<_> = s.messages.iter().map(|m| m.role.as_str()).collect();
    assert_eq!(roles, ["user", "assistant"], "the request is sent again, not a second user message");
    let ok = s.messages.last().unwrap();
    assert!(ok.error.is_none() && !ok.retry);
    assert_eq!(s.variants.get(&ok.id).map(|v| v.count), Some(2), "the failed answer stays as an older version");
    assert!(seen.lock().unwrap().len() > before);
    assert!(engine.call("chat.retry", json!({})).is_err(), "nothing failed: nothing to retry");

    // An invalid request: no retry, the error says what to change.
    engine.call("chat.new", json!({})).unwrap();
    assert!(engine.call("chat.send", json!({"text": "Zu lang"})).is_err());
    let invalid = last(&engine);
    assert!(!invalid.retry);
    let err = invalid.error.unwrap();
    assert!(err.contains("zu lang") && err.contains(aiscraft_core::CHANGE_REQUEST_HINT), "{err}");
    let before = seen.lock().unwrap().len();
    assert!(engine.call("chat.retry", json!({})).is_err());
    assert_eq!(seen.lock().unwrap().len(), before, "no request for a refused retry");

    // A used-up quota (402, #168): no retry, the error says it.
    engine.call("chat.new", json!({})).unwrap();
    assert!(engine.call("chat.send", json!({"text": "Kein Guthaben"})).is_err());
    let quota = last(&engine);
    assert!(!quota.retry, "sending again fails until the quota is refilled");
    assert!(quota.error.as_deref().is_some_and(|e| e.contains("Kontingent") && e.contains("wieder aufgefüllt")), "{:?}", quota.error);

    // After a tool step: never offered, also when the server failed only afterwards.
    engine.call("chat.new", json!({})).unwrap();
    assert!(engine.call("chat.send", json!({"text": "Was weißt du über Fotosynthese?"})).is_err());
    let s = engine.state();
    let roles: Vec<_> = s.messages.iter().map(|m| m.role.as_str()).collect();
    assert_eq!(roles, ["user", "assistant", "tool", "assistant"], "the tool ran");
    let after_tool = s.messages.last().unwrap();
    assert!(after_tool.error.is_some() && !after_tool.retry, "no retry after a tool step");
    let before = seen.lock().unwrap().len();
    assert!(engine.call("chat.retry", json!({})).is_err());
    assert_eq!(seen.lock().unwrap().len(), before);
}

/// #196 (Nod 0.10.8, 0.10.9): a task says whether it works, waits for the person, failed or is
/// done; a finished one opens the chat it came from at its result; it answers in the language the
/// person wrote last; schedules come first in `task.list`; a purged chat leaves no task behind;
/// tasks that ran when the app ended are failed after the restart.
#[test]
fn tasks_say_where_they_stand_and_jump_to_their_result() {
    use crate::TaskStatus;
    let release = Arc::new(AtomicBool::new(false));
    let r2 = release.clone();
    let (engine, _, seen) = engine_with(r#"{"data":[{"id":"m"}]}"#, move |body| {
        if body.contains("Aufgabe „Leer“") {
            Reply::Text("")
        } else if body.contains("Aufgabe „Kaputt“") {
            Reply::Status(400, r#"{"error":{"message":"Das Modell kennt diese Anfrage nicht"}}"#)
        } else if body.contains("Aufgabe „Brief“") {
            Reply::After(r2.clone(), "**Result**\nThe letter is fine.")
        } else {
            Reply::Text("ok")
        }
    });
    let entries = |engine: &Engine| engine.call("task.list", json!({})).unwrap()["entries"].as_array().cloned().unwrap();
    let status_of = |engine: &Engine, id: &str| {
        entries(engine).into_iter().find(|e| e["id"] == id).map(|e| e["status"].as_str().unwrap_or("").to_string()).unwrap_or_default()
    };
    assert!(entries(&engine).is_empty());
    let sched = engine.call("schedule.create", json!({"title": "Tagesüberblick", "prompt": "Was steht an?", "cron": "0 7 * * *"})).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    engine.call("chat.send", json!({"text": "Check the letter to the parents, please"})).unwrap();
    let origin = engine.state().current.clone().unwrap();
    let task = engine.call("task.start", json!({"title": "Brief", "instructions": "Prüfe den Brief"})).unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(status_of(&engine, &task), "working");
    let list = entries(&engine);
    assert_eq!((list[0]["kind"].as_str(), list[0]["id"].as_str()), (Some("schedule"), Some(sched.as_str())), "schedules first");
    assert_eq!(list[0]["status"], serde_json::Value::Null, "a schedule before its first run has no status");
    assert_eq!(list[1]["kind"], "task");
    // The language of the person's last words goes along, although the frame is German.
    let mut body = None;
    for _ in 0..2000 {
        body = seen.lock().unwrap().iter().find(|b| b.contains("Aufgabe „Brief“")).cloned();
        if body.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let body = body.expect("the task's request reached the service");
    assert!(body.contains("Antworte in der Sprache, in der die Person zuletzt geschrieben hat") && body.contains("Check the letter to the parents"), "{body}");

    // An open approval in the task's chat: it waits for the person.
    let approval: crate::Approval = serde_json::from_value(json!({
        "id": "a1", "conversation_id": task, "tool": "x", "label": "X", "arguments": {}, "destructive": false
    }))
    .unwrap();
    engine.ctx().update(|s| s.approvals.push(approval));
    assert_eq!(status_of(&engine, &task), "waiting");
    assert_eq!(crate::task_status(&engine.state(), &engine.state().tasks[0]), TaskStatus::Waiting);
    engine.ctx().update(|s| s.approvals.clear());

    // Done: „task.open“ opens the chat it came from, at the result.
    release.store(true, Ordering::SeqCst);
    let t = task.clone();
    assert!(engine.wait_for(Duration::from_secs(20), move |s| s.tasks.iter().any(|x| x.id == t && x.finished_at.is_some()) && s.running.is_empty()));
    assert_eq!(status_of(&engine, &task), "done");
    let result = engine.state().tasks[0].result.clone().expect("the result message is kept");
    engine.call("chat.new", json!({})).unwrap();
    let out = engine.call("task.open", json!({"id": task})).unwrap();
    assert_eq!((out["conversation"].as_str(), out["message"].as_str()), (Some(origin.as_str()), Some(result.as_str())));
    let s = engine.state();
    assert_eq!(s.current.as_deref(), Some(origin.as_str()));
    assert_eq!(s.focus_message.as_deref(), Some(result.as_str()));
    assert!(s.messages.iter().any(|m| m.id == result && m.activity.iter().any(|a| a.label == crate::TASK_RESULT)));
    // Opening another chat forgets the jump.
    engine.call("chat.open", json!({"id": task})).unwrap();
    assert_eq!(engine.state().focus_message, None);

    // Failed: the reason in one sentence; finished tasks come after unfinished ones.
    let broken = engine.call("task.start", json!({"title": "Kaputt", "instructions": "Geht nicht", "conversation": origin})).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let b = broken.clone();
    assert!(engine.wait_for(Duration::from_secs(20), move |s| s.tasks.iter().any(|x| x.id == b && x.finished_at.is_some())));
    assert_eq!(status_of(&engine, &broken), "failed", "a failed answer fails the task: {:?}", engine.state().tasks);
    let failed = entries(&engine).into_iter().find(|e| e["id"] == broken.as_str()).unwrap();
    assert!(failed["detail"].as_str().is_some_and(|d| !d.is_empty() && !d.contains('\n')), "{failed}");
    assert!(engine.call("task.open", json!({"id": "gibt-es-nicht"})).is_err());
    // An empty answer is no result either.
    let empty =
        engine.call("task.start", json!({"title": "Leer", "instructions": "Sag nichts", "conversation": origin})).unwrap()["id"].as_str().unwrap().to_string();
    let e = empty.clone();
    assert!(engine.wait_for(Duration::from_secs(20), move |s| s.tasks.iter().any(|x| x.id == e && x.finished_at.is_some())));
    assert_eq!(status_of(&engine, &empty), "failed", "{:?}", engine.state().tasks);
    let list = entries(&engine);
    let pos = |id: &str| list.iter().position(|e| e["id"] == id).unwrap();
    assert!(pos(&sched) < pos(&empty) && pos(&empty) < pos(&broken), "schedules, then the newest finished task first");

    // A schedule's run: failed with an issue (#194), done after a run that went well.
    let mut sch = engine.state().schedules.iter().find(|x| x.id == sched).cloned().unwrap();
    sch.last_run = Some(crate::now_ms());
    assert_eq!(crate::schedule_status(&engine.state(), &sch), Some(TaskStatus::Done));
    sch.issue = Some(crate::RunIssue { at: crate::now_ms(), text: "Der Lauf ist ausgefallen.".into() });
    assert_eq!(crate::schedule_status(&engine.state(), &sch), Some(TaskStatus::Failed));

    // Deleted for good: the task's chat takes its entry along.
    engine.call("chat.delete", json!({"id": task})).unwrap();
    engine.call("chat.purge", json!({"id": task})).unwrap();
    assert!(!engine.state().tasks.iter().any(|x| x.id == task));
    assert!(crate::tasks::load(engine.ctx()).iter().all(|x| x.id != task), "gone from disk too");

    // After a restart, a task that was running is failed: its work ended with the app.
    let mut saved = crate::tasks::load(engine.ctx());
    saved.iter_mut().for_each(|x| x.finished_at = None);
    engine.ctx().store(|st| st.set_setting("tasks", &serde_json::to_value(&saved)?)).unwrap();
    let loaded = crate::tasks::load(engine.ctx());
    assert!(!loaded.is_empty() && loaded.iter().all(|x| x.failed && x.error.as_deref() == Some(crate::ENDED_WITH_APP)));
    assert!(crate::tasks::load(engine.ctx()).iter().all(|x| x.finished_at.is_some()), "saved as failed");
}

/// #224 (Nod 0.10.17): the line below the chat names an open job and its current step; jobs that
/// wait for the person come first, then the newest. The step follows the job's answer.
#[test]
fn open_jobs_with_their_step_waiting_ones_first() {
    use crate::{JobKind, RunningJob};
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    assert_eq!(engine.call("task.open_jobs", json!({})).unwrap()["jobs"], json!([]));
    let job = |id: &str, kind, started_at| RunningJob { id: id.into(), kind, title: format!("Titel {id}"), started_at, step: None, origin: None };
    engine.ctx().update(|s| {
        s.running = vec![job("alt", JobKind::Task, 1), job("neu", JobKind::Schedule, 3), job("frage", JobKind::Task, 2)];
    });
    // Its answer runs a tool: the open step becomes the job's step; other chats change nothing.
    let mut answer = crate::chat::plain_message("neu", aiscraft_core::Role::Assistant, "");
    answer.activity = vec![
        aiscraft_core::ActivityStep { label: "Im Web gesucht".into(), done: true, ..Default::default() },
        aiscraft_core::ActivityStep { label: "Webseite lesen".into(), ..Default::default() },
    ];
    crate::chat::put_message(engine.ctx(), "neu", &answer);
    crate::chat::put_message(engine.ctx(), "anderer-chat", &crate::chat::plain_message("anderer-chat", aiscraft_core::Role::Assistant, ""));
    // One waits for a yes.
    let approval: crate::Approval = serde_json::from_value(json!({"id": "a1", "conversation_id": "frage", "tool": "mail", "label": "Mail",
        "arguments": {}, "destructive": false}))
    .unwrap();
    engine.ctx().update(|s| s.approvals.push(approval));

    let jobs = engine.call("task.open_jobs", json!({})).unwrap()["jobs"].clone();
    let ids: Vec<&str> = jobs.as_array().unwrap().iter().map(|j| j["id"].as_str().unwrap()).collect();
    assert_eq!(ids, ["frage", "neu", "alt"], "waiting first, then the newest");
    assert_eq!((jobs[0]["waiting"].as_bool(), jobs[1]["step"].as_str(), jobs[1]["kind"].as_str()), (Some(true), Some("Webseite lesen"), Some("schedule")));
    let open = crate::open_jobs(&engine.state());
    let lines: Vec<String> = open.iter().map(|j| j.line()).collect();
    assert_eq!(lines, ["Titel frage · wartet auf dich", "Titel neu · Webseite lesen", "Titel alt · arbeitet …"]);

    // All steps done: the last one stays the step.
    answer.activity[1].done = true;
    crate::chat::put_message(engine.ctx(), "neu", &answer);
    assert_eq!(crate::open_jobs(&engine.state())[1].step.as_deref(), Some("Webseite lesen"));
}

/// #228 (Nod v0.11.0): `app.settings` opens the settings over the work, closes them, toggles
/// without `open` (Strg+,), opens a named part and refuses an unknown one; the palette offers it
/// with its shortcut.
#[test]
fn settings_open_over_the_work_and_toggle() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let view = || engine.state().settings_view.clone();
    assert!(!view().open);
    assert_eq!(engine.call("app.settings", json!({})).unwrap()["open"], true, "toggles open");
    assert!(view().open && view().tab.is_none(), "where they were");
    assert_eq!(engine.call("app.settings", json!({})).unwrap()["open"], false, "and closed again");
    engine.call("app.settings", json!({"tab": "schedules"})).unwrap();
    assert_eq!((view().open, view().tab.as_deref()), (true, Some("schedules")), "a part opens them there");
    engine.call("app.settings", json!({"tab": "usage"})).unwrap();
    assert_eq!((view().open, view().tab.as_deref()), (true, Some("usage")), "also when open already");
    let seq = view().seq;
    engine.call("app.settings", json!({"open": true})).unwrap();
    assert!(view().open && view().seq == seq + 1, "the window follows every call");
    engine.call("app.settings", json!({"open": false})).unwrap();
    assert!(!view().open && view().tab.is_none());
    assert!(engine.call("app.settings", json!({"tab": "gibt-es-nicht"})).is_err());
    assert!(!view().open, "an unknown part changes nothing");
    let spec = crate::commands::commands().iter().find(|c| c.id == "app.settings").map(|c| (c.palette, c.shortcut));
    assert_eq!(spec, Some((true, Some("Ctrl+,"))));
}

/// The JSON body of a recorded request.
fn body_json(req: &str) -> serde_json::Value {
    serde_json::from_str(req.split_once("\r\n\r\n").map_or("", |(_, b)| b)).unwrap()
}

/// #229 (Nod v0.10.16): the start of the request stays the same, between the rounds of one
/// answer and from turn to turn, so the service's prompt cache can keep it: each request is the
/// one before plus what came since.
#[test]
fn the_start_of_the_request_stays_the_same() {
    // A large context: a small one (8k) shortens the tool list to fit each request (#167).
    let (engine, _, seen) = engine_with(r#"{"data":[{"id":"m","context_length":200000}]}"#, |body| {
        if body.contains("Fotosynthese") && !body.contains(r#""role":"tool""#) {
            Reply::Tool("history_search", r#"{"query":"Fotosynthese"}"#)
        } else {
            Reply::Text("Gefunden.")
        }
    });
    engine.call("memory.add", json!({"text": "Ich unterrichte Biologie in der 7b."})).unwrap();
    // The owner's style goes along only for a writing request (the second turn): at the end.
    engine.call("memory.add", json!({"text": "Kurze Sätze, freundlich, Sie-Form.", "area": "style"})).unwrap();
    engine.call("chat.send", json!({"text": "Such meine Chats zur Fotosynthese"})).unwrap();
    engine.call("chat.send", json!({"text": "Danke, und schreib mir einen Brief an die Eltern dazu."})).unwrap();
    let bodies: Vec<serde_json::Value> = seen.lock().unwrap().iter().filter(|r| r.starts_with("POST")).map(|r| body_json(r)).collect();
    assert_eq!(bodies.len(), 3, "a tool round, its answer, the next turn");
    let messages = |b: &serde_json::Value| b["messages"].as_array().cloned().unwrap();
    let system = |b: &serde_json::Value| messages(b)[0]["content"].as_str().unwrap_or_default().to_string();
    for pair in bodies.windows(2) {
        let (before, after) = (messages(&pair[0]), messages(&pair[1]));
        assert!(after.len() > before.len());
        assert!(system(&pair[1]).starts_with(&system(&pair[0])), "the system prompt only grows at its end");
        assert_eq!(after[1..before.len()], before[1..], "the earlier request is the start of the next one");
        assert_eq!(pair[0]["tools"], pair[1]["tools"], "the same tools");
    }
    assert!(system(&bodies[0]).contains("Biologie in der 7b"));
    assert!(!system(&bodies[1]).contains("Sie-Form") && system(&bodies[2]).ends_with("Kurze Sätze, freundlich, Sie-Form."), "{}", system(&bodies[2]));
}

/// Settings are stored as a whole: changes at the same moment must all stay.
#[test]
fn settings_changed_at_the_same_moment_all_stay() {
    let (engine, _) = engine_with_recording("ok");
    for round in 0..20 {
        let on = round % 2 == 0;
        std::thread::scope(|s| {
            for key in ["openui", "look_chosen", "recall", "check_links"] {
                let engine = &engine;
                s.spawn(move || engine.call("settings.set", json!({"key": key, "value": on})).unwrap());
            }
            let engine = &engine;
            s.spawn(move || engine.call("trust.rule_add", json!({"kind": "forbid", "text": format!("nie Mails senden {round}")})).unwrap());
        });
        let s = engine.state().settings.clone();
        assert_eq!([s.openui, s.look_chosen, s.recall, s.check_links], [on; 4], "round {round}");
        assert_eq!(s.trust_rules.len(), round + 1);
    }
}
