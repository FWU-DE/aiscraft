//! AG-UI agents as a backend (#277): `backend.add` with `ag_ui`, and the whole tool round: the
//! agent asks for one of our tools, the engine runs it and starts the next run with the result.

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{Engine, Options};

/// A scripted AG-UI agent: `GET` is not allowed (agents only take runs), every `POST` is a run.
/// The first run of a question asks for `history_search`; the run with its result answers.
fn agent(engine: &Engine) -> (String, std::sync::Arc<std::sync::Mutex<Vec<String>>>) {
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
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
                    seen.lock().unwrap().push(req.clone());
                    if req.starts_with("GET") {
                        let _ = sock.write_all(b"HTTP/1.1 405 Method Not Allowed\r\nconnection: close\r\ncontent-length: 0\r\n\r\n").await;
                        return;
                    }
                    let body: Value = req.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok()).unwrap_or_default();
                    let (thread, run) = (body["threadId"].clone(), body["runId"].clone());
                    let asked = body["messages"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .rev()
                        .find(|m| m["role"] == "user")
                        .and_then(|m| m["content"].as_str())
                        .unwrap_or("")
                        .to_string();
                    let tool_result = body["messages"].as_array().into_iter().flatten().find(|m| m["role"] == "tool").cloned();
                    let mut events = vec![json!({"type": "RUN_STARTED", "threadId": thread, "runId": run})];
                    match tool_result {
                        Some(r) => {
                            let found = r["content"].as_str().unwrap_or("").contains("Fotosynthese");
                            let text = if found { "Ja, du hattest nach Fotosynthese gefragt." } else { "Nichts gefunden." };
                            events.push(json!({"type": "TEXT_MESSAGE_START", "messageId": "m2", "role": "assistant"}));
                            events.push(json!({"type": "TEXT_MESSAGE_CONTENT", "messageId": "m2", "delta": text}));
                            events.push(json!({"type": "TEXT_MESSAGE_END", "messageId": "m2"}));
                        }
                        None if body["tools"].as_array().into_iter().flatten().any(|t| t["name"] == "history_search") && asked.contains("Was hatten wir") => {
                            events.push(json!({"type": "TOOL_CALL_START", "toolCallId": "c1", "toolCallName": "history_search"}));
                            events.push(json!({"type": "TOOL_CALL_ARGS", "toolCallId": "c1", "delta": "{\"query\":\"Fotosynthese\"}"}));
                            events.push(json!({"type": "TOOL_CALL_END", "toolCallId": "c1"}));
                        }
                        None => {
                            events.push(json!({"type": "TEXT_MESSAGE_CHUNK", "messageId": "m1", "delta": "Okay."}));
                        }
                    }
                    events.push(json!({"type": "RUN_FINISHED", "threadId": thread, "runId": run}));
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    for e in events {
                        let _ = sock.write_all(format!("data: {e}\n\n").as_bytes()).await;
                    }
                });
            }
        });
        format!("http://{addr}/agent")
    });
    (url, seen)
}

#[test]
fn an_agui_agent_uses_our_tools() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let (url, seen) = agent(&engine);
    let id = engine.call("backend.add", json!({"kind": "ag_ui", "base_url": url, "name": "Lernagent"})).unwrap()["id"].as_str().unwrap().to_string();
    assert!(id.starts_with("agui-"), "{id}");
    engine.call("backend.check", json!({"id": id})).unwrap();
    let b = engine.state().backend(&id).cloned().unwrap();
    assert_eq!(b.config.default_model.as_deref(), Some("agent"));
    assert_eq!(b.models.iter().map(|m| m.name.as_str()).collect::<Vec<_>>(), ["Lernagent"], "the agent is its own model");
    engine.call("chat.select_model", json!({"backend": id, "model": "agent"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    assert_eq!(engine.call("chat.send", json!({"text": "Erkläre Fotosynthese"})).unwrap()["text"], "Okay.");
    engine.call("chat.new", json!({})).unwrap();
    let out = engine.call("chat.send", json!({"text": "Was hatten wir neulich besprochen?"})).unwrap();
    assert_eq!(out["text"], "Ja, du hattest nach Fotosynthese gefragt.");
    let s = engine.state();
    let roles: Vec<_> = s.messages.iter().map(|m| m.role.as_str()).collect();
    assert_eq!(roles, ["user", "assistant", "tool", "assistant"]);
    assert_eq!(s.messages[1].tool_calls[0].outcome.as_deref(), Some("ok"));
    // Both runs of the answer belong to the same thread, each with its own run id.
    let runs: Vec<Value> = seen
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r.starts_with("POST") && r.contains("\"content\":\"Was hatten wir"))
        .filter_map(|r| r.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str(b).ok()))
        .collect();
    assert_eq!(runs.len(), 2);
    assert_eq!(runs[0]["threadId"], runs[1]["threadId"]);
    assert_ne!(runs[0]["runId"], runs[1]["runId"]);
    let second = runs[1]["messages"].as_array().unwrap();
    let call = second.iter().find(|m| m["role"] == "assistant" && m["toolCalls"].is_array()).unwrap();
    assert_eq!(call["toolCalls"][0]["id"], "c1");
    assert!(second.iter().any(|m| m["role"] == "tool" && m["toolCallId"] == "c1"));
    // An address that is no web address is refused before anything is saved.
    assert!(engine.call("backend.add", json!({"kind": "ag_ui", "base_url": "ftp://x"})).is_err());
}
