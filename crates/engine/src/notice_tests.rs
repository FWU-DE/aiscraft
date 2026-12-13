//! Error notices (#195): the failed answer keeps its kind and a sentence to act on, a rate limit
//! names its limit and wait, „Anderes Modell wählen“ answers again on another model, and a
//! connection with a problem needs attention.

use std::sync::{Arc, Mutex};

use aiscraft_core::{ErrorAction, ErrorKind, Role, notice};
use serde_json::json;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{Engine, Options};

/// An OpenAI-compatible server: `/models` lists `m` and `b`; a chat request for `m` is
/// rate-limited (429 with `retry-after` and the request limit), one for `b` answers. Returns the
/// base URL and the models asked, in order.
fn server(engine: &Engine) -> (String, Arc<Mutex<Vec<&'static str>>>) {
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen2 = seen.clone();
    let url = engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let seen = seen2.clone();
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
                        let models = r#"{"data":[{"id":"m"},{"id":"b"}]}"#;
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", models.len());
                        let _ = sock.write_all(format!("{head}{models}").as_bytes()).await;
                        return;
                    }
                    if req.contains(r#""model":"m""#) {
                        seen.lock().unwrap().push("m");
                        let body = r#"{"error":{"message":"Rate limit reached for requests"}}"#;
                        let head = format!(
                            "HTTP/1.1 429 Too Many Requests\r\ncontent-type: application/json\r\nretry-after: 20\r\nx-ratelimit-limit-requests: 60\r\nconnection: close\r\ncontent-length: {}\r\n\r\n",
                            body.len()
                        );
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    seen.lock().unwrap().push("b");
                    let c = json!({"choices":[{"delta":{"content": "Antwort von b"}}]});
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    let _ = sock.write_all(format!("data: {c}\n\ndata: [DONE]\n\n").as_bytes()).await;
                });
            }
        });
        format!("http://{addr}/v1")
    });
    (url, seen)
}

#[test]
fn a_rate_limit_names_its_wait_and_another_model_answers_again() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let (url, seen) = server(&engine);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Dienst"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();

    // „Anderes Modell wählen“ needs a failed last answer.
    assert!(engine.call("chat.other_model", json!({"backend": id, "model": "b"})).is_err());

    assert!(engine.call("chat.send", json!({"text": "Hallo"})).is_err());
    let failed = engine.state().messages.last().cloned().unwrap();
    let info = failed.error_info.clone().expect("the failed answer keeps its kind");
    assert_eq!(info.kind, ErrorKind::Busy);
    assert_eq!(
        info.hint.as_deref(),
        Some("Das Limit des Dienstes (60 Anfragen pro Minute) ist erreicht: bitte 20 Sekunden warten oder ein anderes Modell wählen."),
        "the limit and the wait come from the headers"
    );
    assert!(failed.error.as_deref().is_some_and(|e| e.contains("Rate limit reached")), "the details keep the service's words: {:?}", failed.error);
    assert_eq!(notice::action(Some(info.kind), failed.retry, false), Some(ErrorAction::Retry), "nothing ran yet: send again (#147)");
    assert!(notice::summary(info.kind).is_some());

    // Another model answers the same request again; the failed answer stays as a version.
    engine.call("chat.other_model", json!({"backend": id, "model": "b"})).unwrap();
    let s = engine.state();
    let last = s.messages.last().unwrap();
    assert_eq!((last.role, last.content.as_str(), last.error.as_deref()), (Role::Assistant, "Antwort von b", None));
    assert_eq!(s.messages.iter().filter(|m| m.role == Role::User).count(), 1, "no second question");
    assert_eq!(s.selection.model_id, "b");
    assert_eq!(*seen.lock().unwrap(), ["m", "b"]);
    assert!(engine.call("chat.other_model", json!({"backend": id, "model": "m"})).is_err(), "the last answer did not fail");
}

#[test]
fn a_connection_with_a_problem_needs_attention() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    // Nothing listens here: the check fails.
    let id =
        engine.call("backend.add", json!({"kind": "openai", "base_url": "http://127.0.0.1:9/v1", "name": "Weg"})).unwrap()["id"].as_str().unwrap().to_string();
    let _ = engine.call("backend.check", json!({"id": id}));
    let s = engine.state();
    assert!(s.backend(&id).is_some_and(|b| b.needs_attention()), "{:?}", s.backend(&id).map(|b| &b.status));
    assert!(s.backends_need_attention());
    engine.call("backend.remove", json!({"id": id})).unwrap();
    assert!(!engine.state().backends.iter().any(|b| b.config.id == id && b.needs_attention()));
}
