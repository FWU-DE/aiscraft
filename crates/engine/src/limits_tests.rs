//! #227 (as Nod v0.11.1): an answer goes on while the model makes progress, is cut after a
//! silence and after the hard limit in any case; schedules with incomplete instructions pause.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::Engine;
use crate::chat::AnswerLimits;

/// A local OpenAI-compatible server. „fortschritt“: eight pieces 150 ms apart; „haengt“: one
/// piece, then silence; „endlos“: a piece every 100 ms for five seconds; else „Fertig.“ at once.
/// Counts the chat requests.
fn pacing_server(engine: &Engine) -> (String, Arc<AtomicUsize>) {
    let posts = Arc::new(AtomicUsize::new(0));
    let counted = posts.clone();
    let url = engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let counted = counted.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 1 << 16];
                    let mut n = 0;
                    for _ in 0..50 {
                        let k = sock.read(&mut buf[n..]).await.unwrap_or(0);
                        n += k;
                        let s = String::from_utf8_lossy(&buf[..n]);
                        if k == 0 || s.starts_with("GET") && s.contains("\r\n\r\n") || s.contains("\"stream\"") {
                            break;
                        }
                    }
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    if req.starts_with("GET") {
                        let body = r#"{"data":[{"id":"m"}]}"#;
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    counted.fetch_add(1, Ordering::SeqCst);
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    let (pieces, gap, then_silent) = if req.contains("fortschritt") {
                        (8, 150, false)
                    } else if req.contains("haengt") {
                        (1, 0, true)
                    } else if req.contains("endlos") {
                        (50, 100, false)
                    } else {
                        (0, 0, false)
                    };
                    if pieces == 0 {
                        let chunk = json!({"choices":[{"delta":{"content":"Fertig."}}]});
                        let _ = sock.write_all(format!("data: {chunk}\n\n").as_bytes()).await;
                    }
                    for _ in 0..pieces {
                        let chunk = json!({"choices":[{"delta":{"content":"x"}}]});
                        if sock.write_all(format!("data: {chunk}\n\n").as_bytes()).await.is_err() {
                            return;
                        }
                        tokio::time::sleep(Duration::from_millis(gap)).await;
                    }
                    if then_silent {
                        tokio::time::sleep(Duration::from_secs(20)).await;
                    }
                    let _ = sock.write_all(b"data: [DONE]\n\n").await;
                });
            }
        });
        format!("http://{addr}/v1")
    });
    (url, posts)
}

fn engine(limits: AnswerLimits) -> (Engine, Arc<AtomicUsize>) {
    let engine = Engine::open(crate::Options { data_dir: None, secrets: None }).unwrap();
    *engine.ctx().0.answer_limits.lock().unwrap() = limits;
    let (url, posts) = pacing_server(&engine);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Testdienst"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    (engine, posts)
}

/// Sends `text` in a new chat and waits for the answer; the answer and how long it took.
fn ask(engine: &Engine, text: &str) -> (aiscraft_core::Message, Duration) {
    engine.call("chat.new", json!({})).unwrap();
    let start = Instant::now();
    // A cut answer is an error of the send as well; the answer keeps what came.
    let _ = engine.call("chat.send", json!({"text": text}));
    let conv = engine.state().current.clone().unwrap();
    while engine.state().is_generating(&conv) {
        assert!(start.elapsed() < Duration::from_secs(15), "timed out: {text}");
        std::thread::sleep(Duration::from_millis(20));
    }
    let took = start.elapsed();
    let msgs = engine.ctx().store(|st| st.messages(&conv)).unwrap();
    (msgs.into_iter().rfind(|m| m.role == aiscraft_core::Role::Assistant).unwrap(), took)
}

/// Progress keeps an answer going past the silence limit; silence ends it, with what came.
#[test]
fn an_answer_goes_on_while_it_makes_progress_and_ends_when_silent() {
    let (engine, _) = engine(AnswerLimits { stall: Duration::from_millis(500), max: Duration::from_secs(30) });
    let (done, took) = ask(&engine, "Bitte mit fortschritt");
    assert!(took > Duration::from_millis(1000), "longer than the silence limit: {took:?}");
    assert_eq!(done.content, "xxxxxxxx", "nothing cut off");
    assert_eq!(done.error, None);

    let (cut, took) = ask(&engine, "Das haengt");
    assert!(took < Duration::from_secs(5), "cut after the silence: {took:?}");
    assert_eq!(cut.content, "x", "what came stays");
    let error = cut.error.unwrap_or_default();
    assert!(error.starts_with("Abgebrochen: Testdienst hat seit 500 Millisekunden nichts mehr geschickt"), "{error}");
}

/// The hard limit ends even an answer that keeps making progress.
#[test]
fn the_hard_limit_ends_even_a_busy_answer() {
    let (engine, _) = engine(AnswerLimits { stall: Duration::from_secs(5), max: Duration::from_millis(800) });
    let (cut, took) = ask(&engine, "Bitte endlos");
    assert!(took < Duration::from_secs(4), "ended at the limit: {took:?}");
    assert!(!cut.content.is_empty() && cut.content.len() < 50, "{}", cut.content);
    let error = cut.error.unwrap_or_default();
    assert!(error.contains("So lange darf eine Anfrage höchstens laufen"), "{error}");
    assert!(!cut.retry, "sending the same again does not help");
    // The usual limits: ten minutes of silence, four hours at most.
    assert_eq!(AnswerLimits::DEFAULT, AnswerLimits { stall: Duration::from_secs(600), max: Duration::from_secs(4 * 3600) });
}

/// A schedule whose instructions are empty or break off pauses instead of running; „Geplant“
/// says why; checked and saved, it goes on.
#[test]
fn incomplete_schedules_pause_and_go_on_after_saving() {
    use crate::schedules::incomplete;
    assert!(incomplete("Fasse die neuen Elternbriefe zusammen.").is_none());
    assert!(incomplete("Wie wird das Wetter morgen in Berlin").is_none(), "no full stop needed");
    assert!(incomplete("Schreibe die Nachrichten auf").is_none(), "„auf“ ends a sentence");
    for cut in
        ["  ", "Fasse zusammen und", "Prüfe die Liste:", "Schreibe an „Familie Müller", "Erstelle (für die 7b", "Plane die Woche …", "Plane die Woche..."]
    {
        assert!(incomplete(cut).is_some(), "{cut:?}");
    }

    let (engine, posts) = engine(AnswerLimits::DEFAULT);
    let out = engine.call("schedule.create", json!({"title": "Wochenbrief", "prompt": "Fasse die Elternbriefe zusammen und", "cron": "0 7 * * 1"})).unwrap();
    let id = out["id"].as_str().unwrap().to_string();
    assert!(out["paused"].is_string(), "{out}");
    let s = engine.state().schedules.iter().find(|x| x.id == id).cloned().unwrap();
    assert!(!s.enabled && s.paused.is_some());
    assert!(s.issue.unwrap().text.starts_with("Pausiert: Der Auftrag bricht mitten im Satz ab"));
    assert!(engine.call("schedule.run", json!({"id": id})).is_err(), "it does not run");
    assert_eq!(posts.load(Ordering::SeqCst), 0, "nothing went to the model");
    assert!(engine.call("schedule.update", json!({"id": id, "enabled": true})).is_err(), "„Fortsetzen“ alone does not take it up");

    // Checked and saved: it goes on, and runs.
    engine.call("schedule.update", json!({"id": id, "prompt": "Fasse die Elternbriefe zusammen und nenne offene Fragen."})).unwrap();
    let s = engine.state().schedules.iter().find(|x| x.id == id).cloned().unwrap();
    assert!(s.enabled && s.paused.is_none() && s.issue.is_none());
    engine.call("schedule.run", json!({"id": id})).unwrap();
    assert_eq!(posts.load(Ordering::SeqCst), 1);

    // An instruction that breaks off later is paused when it is due, with a notice.
    engine.call("schedule.update", json!({"id": id, "prompt": "Schreibe an „Familie Müller"})).unwrap();
    assert!(engine.state().schedules.iter().find(|x| x.id == id).unwrap().enabled, "a change alone does not pause it");
    assert!(engine.call("schedule.run", json!({"id": id})).is_err());
    let s = engine.state().schedules.iter().find(|x| x.id == id).cloned().unwrap();
    assert!(!s.enabled && s.paused.as_deref().is_some_and(|w| w.contains("Anführungszeichen")));
    assert_eq!(posts.load(Ordering::SeqCst), 1, "still one request");
    assert!(engine.state().inbox.iter().any(|n| n.title == "Wochenbrief" && n.text.starts_with("Pausiert:")));
}
