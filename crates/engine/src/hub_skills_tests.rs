//! Skills from KI-CollabHub (#281) against a scripted CollabHub (MCP over HTTP):
//! `skill.sync_collabhub` takes verified skills over, fetches only new or changed versions,
//! removes those gone there, leaves unverified ones out unless the setting allows them, and the
//! skills stay read-only: neither the person here nor `learn_from` changes them.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::Engine;

/// A skill at the hub: name, status, hash and SKILL.md.
#[derive(Clone)]
struct HubSkill {
    status: &'static str,
    hash: String,
    md: String,
    files: Vec<&'static str>,
}

#[derive(Default)]
struct Hub {
    skills: BTreeMap<String, HubSkill>,
    /// Every tools/call: name and arguments.
    calls: Vec<(String, Value)>,
    /// `skill_list` fails as if the hub could not be reached.
    down: bool,
}

type Shared = Arc<Mutex<Hub>>;

async fn read_request(sock: &mut tokio::net::TcpStream) -> String {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n = sock.read(&mut chunk).await.unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        let s = String::from_utf8_lossy(&buf).to_string();
        if let Some(end) = s.find("\r\n\r\n") {
            let len = s[..end]
                .lines()
                .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                .unwrap_or(0);
            if buf.len() >= end + 4 + len {
                break;
            }
        }
    }
    String::from_utf8_lossy(&buf).to_string()
}

fn tool(name: &str) -> Value {
    json!({"name": name, "description": name, "inputSchema": {"type": "object"}})
}

fn text(v: Value) -> Value {
    json!({"content": [{"type": "text", "text": v.to_string()}]})
}

fn hub_server(engine: &Engine, shared: Shared) -> String {
    engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let shared = shared.clone();
                tokio::spawn(async move {
                    let req = read_request(&mut sock).await;
                    let body = req.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default();
                    let v: Value = serde_json::from_str(&body).unwrap_or_default();
                    let result = match v["method"].as_str().unwrap_or("") {
                        "initialize" => {
                            json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "collabhub", "version": "0.20.0"}})
                        }
                        "tools/list" => {
                            let tools: Vec<Value> = ["create", "share", "open", "board_edit", "skill_list", "skill_get"].map(tool).to_vec();
                            json!({ "tools": tools })
                        }
                        "tools/call" => {
                            let name = v["params"]["name"].as_str().unwrap_or("").to_string();
                            let args = v["params"]["arguments"].clone();
                            let mut s = shared.lock().unwrap();
                            s.calls.push((name.clone(), args.clone()));
                            let link = |id: &str| format!("https://hub.example.org/d/{id}");
                            match name.as_str() {
                                "skill_list" if s.down => json!({"isError": true, "content": [{"type": "text", "text": "Wartung"}]}),
                                "skill_list" => {
                                    let only = args["nur_geprueft"] == true;
                                    let list: Vec<Value> = s
                                        .skills
                                        .iter()
                                        .filter(|(_, k)| !only || k.status == "geprueft")
                                        .map(|(id, k)| json!({"id": id, "status": k.status, "hash": k.hash, "link": link(id)}))
                                        .collect();
                                    text(json!({"anzahl": list.len(), "skills": list}))
                                }
                                "skill_get" => match s.skills.get(args["skill"].as_str().unwrap_or("")) {
                                    Some(k) => {
                                        let id = args["skill"].as_str().unwrap_or("");
                                        text(json!({"id": id, "status": k.status, "hash": k.hash, "link": link(id), "skill_md": k.md, "dateien": k.files}))
                                    }
                                    None => json!({"isError": true, "content": [{"type": "text", "text": "Skill nicht gefunden oder kein Zugriff."}]}),
                                },
                                _ => json!({"isError": true, "content": [{"type": "text", "text": "unbekannt"}]}),
                            }
                        }
                        _ => {
                            let _ = sock.write_all(b"HTTP/1.1 202 Accepted\r\nconnection: close\r\ncontent-length: 0\r\n\r\n").await;
                            return;
                        }
                    };
                    let out = json!({"jsonrpc": "2.0", "id": v["id"], "result": result}).to_string();
                    let _ = sock
                        .write_all(
                            format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{out}", out.len())
                                .as_bytes(),
                        )
                        .await;
                });
            }
        });
        origin
    })
}

fn calls(shared: &Shared, name: &str) -> Vec<Value> {
    shared.lock().unwrap().calls.iter().filter(|(n, _)| n == name).map(|(_, a)| a.clone()).collect()
}

fn md(name: &str, description: &str, steps: &str) -> String {
    format!("---\nname: {name}\ndescription: {description}\n---\n\n# Anleitung\n{steps}")
}

fn hub_skills(engine: &Engine) -> Vec<crate::Skill> {
    engine.state().skills.iter().filter(|s| s.from_hub()).cloned().collect()
}

#[test]
fn skills_from_collabhub_are_matched_and_stay_read_only() {
    let (engine, seen) =
        crate::tests::engine_with_recording(r#"{"title": "elternbrief schreiben", "when": "Elternbrief", "steps": "1. Vom Modell überschrieben"}"#);
    // No CollabHub: the way to connect it.
    let e = engine.call("skill.sync_collabhub", json!({})).unwrap_err();
    assert!(e.message.contains("KI-CollabHub"), "{}", e.message);

    let shared = Shared::default();
    {
        let mut h = shared.lock().unwrap();
        h.skills.insert(
            "s1".into(),
            HubSkill {
                status: "geprueft",
                hash: "h1".into(),
                md: md("elternbrief-schreiben", "Wenn ein Elternbrief gebraucht wird", "1. Anlass klären\n2. Entwurf"),
                files: vec!["references/vorlage.md", "scripts/zaehle.py"],
            },
        );
        h.skills
            .insert("s2".into(), HubSkill { status: "ungeprueft", hash: "h2".into(), md: md("quiz-bauen", "Quiz für die Klasse", "1. Fragen"), files: vec![] });
    }
    let origin = hub_server(&engine, shared.clone());
    let conn = engine.call("connector.add", json!({"name": "KI-CollabHub", "url": format!("{origin}/mcp")})).unwrap()["id"].as_str().unwrap().to_string();
    assert!(engine.wait_for(Duration::from_secs(10), |s| s.connectors.iter().any(|k| k.id == conn && k.tools.len() == 6)), "the hub's tools load");

    // Only verified ones by default; the unverified one is not even fetched.
    let out = engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert_eq!((out["added"].as_u64(), out["skills"].as_u64()), (Some(1), Some(1)), "{out}");
    assert_eq!(calls(&shared, "skill_list")[0]["nur_geprueft"], true);
    assert_eq!(calls(&shared, "skill_get"), vec![json!({"skill": "s1"})]);
    let sk = hub_skills(&engine).pop().unwrap();
    assert_eq!(
        (sk.title.as_str(), sk.when.as_str(), sk.steps.as_str()),
        ("elternbrief schreiben", "Wenn ein Elternbrief gebraucht wird", "1. Anlass klären\n2. Entwurf")
    );
    assert_eq!(sk.origin, "collabhub");
    let h = sk.hub.clone().unwrap();
    assert_eq!((h.connector.as_str(), h.id.as_str(), h.hash.as_str(), h.badge()), (conn.as_str(), "s1", "h1", "Geprüft"));
    assert_eq!(h.link, "https://hub.example.org/d/s1");
    assert_eq!(h.files.len(), 2);
    let st = engine.state().hub_skill_sync.clone();
    assert!(st.at > 0 && st.error.is_none() && !st.running && st.connector.as_deref() == Some(conn.as_str()));

    // Unchanged: nothing is fetched again.
    engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert_eq!(calls(&shared, "skill_get").len(), 1);

    // It goes along with a fitting request, marked as from KI-CollabHub, with the way to its files.
    engine.call("chat.send", json!({"text": "Schreib einen Elternbrief zum Sportfest"})).unwrap();
    let last = seen.lock().unwrap().last().cloned().unwrap();
    assert!(last.contains("Aus KI-CollabHub, geprüft") && last.contains("references/vorlage.md") && last.contains("nicht ausgeführt"), "{last}");
    assert_eq!(hub_skills(&engine)[0].uses, 1);

    // Read-only: not edited, deleted or restored here; the link says where.
    for (cmd, p) in [
        ("skill.update", json!({"id": sk.id, "steps": "anders"})),
        ("skill.delete", json!({"id": sk.id})),
        ("skill.restore", json!({"id": sk.id, "version": 1})),
    ] {
        let e = engine.call(cmd, p).unwrap_err();
        assert!(e.message.contains("schreibgeschützt") && e.message.contains("https://hub.example.org/d/s1"), "{cmd}: {}", e.message);
    }
    // The model learns a skill of the same name: it stays as it is in KI-CollabHub.
    let conv = engine.state().current.clone().unwrap();
    let mut m = engine.ctx().store(|st| st.messages(&conv)).unwrap().into_iter().find(|m| m.role == aiscraft_core::Role::Assistant).unwrap();
    for i in 0..2 {
        m.tool_calls.push(aiscraft_core::ToolCall { id: format!("t{i}"), name: "document_create".into(), arguments: json!({}), outcome: Some("ok".into()) });
    }
    engine.ctx().store(|st| st.save_message(&m)).unwrap();
    assert_eq!(engine.block_on(crate::skills::learn_from(engine.ctx(), &conv)).unwrap(), None);
    assert_eq!(hub_skills(&engine)[0].steps, "1. Anlass klären\n2. Entwurf");

    // Changed there: fetched again, the same skill here with the new steps (and its count).
    {
        let mut h = shared.lock().unwrap();
        let k = h.skills.get_mut("s1").unwrap();
        k.hash = "h1b".into();
        k.md = md("elternbrief-schreiben", "Wenn ein Elternbrief gebraucht wird", "1. Anlass\n2. Entwurf\n3. Gegenlesen");
    }
    let out = engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert_eq!(out["updated"], 1, "{out}");
    let now = hub_skills(&engine);
    assert_eq!(now.len(), 1);
    assert_eq!((now[0].id.as_str(), now[0].uses, now[0].hub.as_ref().unwrap().hash.as_str()), (sk.id.as_str(), 1, "h1b"));
    assert!(now[0].steps.ends_with("3. Gegenlesen"));

    // Unverified ones too, with the setting: fetched and marked.
    engine.call("settings.set", json!({"key": "collabhub_unverified_skills", "value": true})).unwrap();
    engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert!(calls(&shared, "skill_list").last().unwrap().get("nur_geprueft").is_none());
    let quiz = hub_skills(&engine).into_iter().find(|s| s.title == "quiz bauen").expect("the unverified one");
    assert_eq!(quiz.hub.as_ref().unwrap().badge(), "Ungeprüft (CollabHub)");
    assert_eq!(crate::skills::relevant(engine.ctx(), "Quiz bauen", 3, None, &Default::default()).len(), 1);
    // Not in a chat without the connector (or without any tools).
    let without = aiscraft_core::Sources { connectors: Some(Vec::new()), ..Default::default() };
    assert!(crate::skills::relevant(engine.ctx(), "Quiz bauen", 3, None, &without).is_empty());
    let no_tools = aiscraft_core::Sources { tools: false, ..Default::default() };
    assert!(crate::skills::relevant(engine.ctx(), "Quiz bauen", 3, None, &no_tools).is_empty());
    // Setting off again: not used at once, and gone with the next match.
    engine.call("settings.set", json!({"key": "collabhub_unverified_skills", "value": false})).unwrap();
    assert!(crate::skills::relevant(engine.ctx(), "Quiz bauen", 3, None, &Default::default()).is_empty());
    let out = engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert_eq!(out["removed"], 1, "{out}");

    // Not reachable: the skills stay until the next match.
    shared.lock().unwrap().down = true;
    assert!(engine.call("skill.sync_collabhub", json!({})).is_err());
    assert_eq!(hub_skills(&engine).len(), 1);
    assert!(engine.state().hub_skill_sync.error.as_deref().is_some_and(|e| e.contains("Wartung")));
    shared.lock().unwrap().down = false;

    // Gone there (or no access any more): gone here, too. The person's own skills stay.
    engine.call("skill.create", json!({"title": "Zeugnis", "steps": "1. Noten"})).unwrap();
    shared.lock().unwrap().skills.clear();
    let out = engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert_eq!(out["removed"], 1, "{out}");
    assert!(hub_skills(&engine).is_empty());
    assert!(engine.state().skills.iter().any(|s| s.title == "Zeugnis"));
}

#[test]
fn without_a_collabhub_its_skills_go() {
    let engine = Engine::open(crate::Options { data_dir: None, secrets: None }).unwrap();
    let shared = Shared::default();
    shared
        .lock()
        .unwrap()
        .skills
        .insert("s1".into(), HubSkill { status: "geprueft", hash: "h".into(), md: md("protokoll", "Protokoll führen", "1. Mitschreiben"), files: vec![] });
    let origin = hub_server(&engine, shared.clone());
    let conn = engine.call("connector.add", json!({"name": "KI-CollabHub", "url": format!("{origin}/mcp")})).unwrap()["id"].as_str().unwrap().to_string();
    assert!(engine.wait_for(Duration::from_secs(10), |s| s.connectors.iter().any(|k| k.id == conn && k.tools.len() == 6)));
    engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert_eq!(hub_skills(&engine).len(), 1);
    // A sync when nothing changed was due: the clock leaves it be.
    crate::hub_skills::tick(engine.ctx());
    assert_eq!(calls(&shared, "skill_list").len(), 1);
    // The connector removed: the clock takes its skills away.
    engine.call("connector.remove", json!({"id": conn})).unwrap();
    crate::hub_skills::tick(engine.ctx());
    assert!(hub_skills(&engine).is_empty());
    assert!(engine.call("skill.sync_collabhub", json!({})).is_err());
}
