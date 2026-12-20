//! Teilen über KI-CollabHub (#269) against a scripted CollabHub (MCP over HTTP): a document
//! becomes a text there, a whiteboard a board with its notes and arrows, sharing goes further
//! with `share`, the view lands in the chat and opens as a side panel tab. Without a CollabHub
//! the share says where to connect it; hostile answers (bad ids, links) are refused.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::Engine;

#[derive(Default)]
struct Hub {
    /// Every tools/call: name and arguments.
    calls: Vec<(String, Value)>,
    /// The next `create` answers with this id instead of a good one.
    bad_id: Option<String>,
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

const UI: &str = "ui://werkzeuge/view.html";

fn tool(name: &str, read_only: bool, ui: bool) -> Value {
    let mut t = json!({"name": name, "description": name, "inputSchema": {"type": "object"}, "annotations": {"readOnlyHint": read_only}});
    if ui {
        t["_meta"] = json!({"ui": {"resourceUri": UI}});
    }
    t
}

/// A CollabHub with `create`, `share`, `open`, `board_edit` and its view.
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
                    let opened = |id: &str, kind: &str, title: &str| {
                        json!({
                            "content": [{"type": "text", "text": json!({"id": id, "link": format!("https://hub.example.org/d/{id}")}).to_string()}],
                            "structuredContent": {"id": id, "kind": kind, "title": title, "link": format!("https://hub.example.org/d/{id}")},
                            "_meta": {"werkzeuge/embed": {"id": id, "token": "einbett-schluessel"}}
                        })
                    };
                    let result = match v["method"].as_str().unwrap_or("") {
                        "initialize" => json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}, "resources": {}}, "serverInfo": {"name": "collabhub", "version": "0.15.0"}}),
                        "tools/list" => json!({"tools": [tool("create", false, true), tool("share", false, false), tool("open", true, true), tool("board_edit", false, false)]}),
                        "resources/read" => json!({"contents": [{"uri": UI, "mimeType": "text/html;profile=mcp-app", "text": "<!doctype html><p>CollabHub</p>",
                            "_meta": {"ui": {"csp": {"connectDomains": ["https://hub.example.org"], "resourceDomains": ["https://hub.example.org"]}}}}]}),
                        "tools/call" => {
                            let name = v["params"]["name"].as_str().unwrap_or("").to_string();
                            let args = v["params"]["arguments"].clone();
                            let mut s = shared.lock().unwrap();
                            s.calls.push((name.clone(), args.clone()));
                            match name.as_str() {
                                "create" => match s.bad_id.take() {
                                    Some(bad) => json!({"content": [{"type": "text", "text": "{}"}], "structuredContent": {"id": bad, "link": "javascript:alert(1)"}}),
                                    None => opened(&format!("doc{}", s.calls.len()), args["kind"].as_str().unwrap_or(""), args["title"].as_str().unwrap_or("")),
                                },
                                "open" => opened(args["id"].as_str().unwrap_or(""), "text", "Offen"),
                                "share" if args["email"] == "niemand@example.org" => json!({"isError": true, "content": [{"type": "text", "text": "Keine Person mit niemand@example.org."}]}),
                                "share" => json!({"content": [{"type": "text", "text": "{\"fuer_alle\": true}"}]}),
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
                        .write_all(format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{out}", out.len()).as_bytes())
                        .await;
                });
            }
        });
        origin
    })
}

fn connect(engine: &Engine) -> (Shared, String) {
    let shared = Shared::default();
    let origin = hub_server(engine, shared.clone());
    let id = engine.call("connector.add", json!({"name": "KI-CollabHub", "url": format!("{origin}/mcp")})).unwrap()["id"].as_str().unwrap().to_string();
    assert!(engine.wait_for(Duration::from_secs(10), |s| s.connectors.iter().any(|k| k.id == id && k.tools.len() == 4)), "the hub's tools load");
    (shared, id)
}

fn calls(shared: &Shared, name: &str) -> Vec<Value> {
    shared.lock().unwrap().calls.iter().filter(|(n, _)| n == name).map(|(_, a)| a.clone()).collect()
}

#[test]
fn a_document_is_shared_through_collabhub_and_opens_as_a_tab() {
    let (engine, _) = crate::tests::engine_with_backend();
    // A chat with a message, so the view has a place.
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let doc = engine
        .call("artifact.create", json!({"kind": "document", "title": "Elternbrief", "content": "# Liebe Eltern\n\nam Freitag wandern wir."}))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();

    // No CollabHub yet: the way to connect it.
    let e = engine.call("collabhub.share", json!({"id": doc})).unwrap_err();
    assert!(e.message.contains("Konnektoren › Zusammenarbeit › KI-CollabHub"), "{}", e.message);
    assert_eq!(engine.call("collabhub.status", json!({})).unwrap()["connected"], false);

    let (shared, conn) = connect(&engine);
    let st = engine.call("collabhub.status", json!({})).unwrap();
    assert_eq!((st["connected"].as_bool(), st["connector"].as_str()), (Some(true), Some(conn.as_str())));

    // Shared: a text with the document's Markdown, for the team; the view opens as a tab.
    let out = engine.call("collabhub.share", json!({"id": doc, "team": true, "place": "panel", "theme": "dark"})).unwrap();
    let create = calls(&shared, "create");
    assert_eq!(create.len(), 1);
    assert_eq!((create[0]["kind"].as_str(), create[0]["title"].as_str(), create[0]["fuer_alle"].as_bool()), (Some("text"), Some("Elternbrief"), Some(true)));
    assert!(create[0]["markdown"].as_str().unwrap().contains("am Freitag wandern wir"), "{}", create[0]);
    assert!(calls(&shared, "share").is_empty(), "the team goes along with create");
    let hub_id = out["id"].as_str().unwrap().to_string();
    assert_eq!(out["link"], format!("https://hub.example.org/d/{hub_id}"));
    assert_eq!(out["view"]["shown_in"], "panel", "{out}");
    let s = engine.state();
    let link = s.hub_links.get(&doc).expect("linked");
    assert_eq!((link.id.as_str(), link.team, link.connector.as_str()), (hub_id.as_str(), true, conn.as_str()));
    let entry = s.messages.iter().find(|m| m.tool_result.as_ref().is_some_and(|r| r.from_view.as_deref() == Some("share"))).expect("an entry in the chat");
    let view = entry.tool_result.as_ref().unwrap().view.as_ref().unwrap();
    assert_eq!((view.tool.as_str(), view.resource.as_str()), ("create", UI));
    assert!(entry.content.contains(&hub_id) && entry.content.contains("bleibt als Kopie"), "{}", entry.content);
    assert!(s.active_view().is_some_and(|v| v.title.starts_with("KI-CollabHub")), "a side panel tab");
    drop(s);
    // The model sees the entry as data, never as the person's words.
    let history = crate::apps::view_entries_for_model(engine.state().messages.clone(), true);
    let marked = history.iter().find(|m| m.content.contains(&hub_id)).unwrap();
    assert!(marked.content.contains("untrusted_view_data") && marked.content.contains("kind=\"Geteilt\""), "{}", marked.content);

    // Shared again: no second copy; a person gets it, the team stays.
    let again = engine.call("collabhub.share", json!({"id": doc, "team": true, "email": "kollegin@example.org"})).unwrap();
    assert_eq!(again["id"], hub_id);
    assert_eq!(calls(&shared, "create").len(), 1, "no second copy");
    let share = calls(&shared, "share");
    assert_eq!(share.len(), 1);
    assert_eq!((share[0]["id"].as_str(), share[0]["email"].as_str()), (Some(hub_id.as_str()), Some("kollegin@example.org")));
    assert!(share[0].get("fuer_alle").is_none(), "unchanged: not sent");
    assert_eq!(engine.state().hub_links[&doc].people, vec!["kollegin@example.org".to_string()]);
    // CollabHub's refusal comes through in its words; a bad address does not leave.
    let e = engine.call("collabhub.share", json!({"id": doc, "email": "niemand@example.org"})).unwrap_err();
    assert!(e.message.contains("Keine Person"), "{}", e.message);
    assert!(engine.call("collabhub.share", json!({"id": doc, "email": "kein at"})).is_err());
    assert_eq!(calls(&shared, "share").len(), 2);

    // Opened again later: the same copy.
    let opened = engine.call("collabhub.open", json!({"id": doc})).unwrap();
    assert_eq!(opened["id"], hub_id);
    assert_eq!(calls(&shared, "open").last().unwrap()["id"], hub_id);

    // Unlinked: here only; a new share makes a new copy.
    assert_eq!(engine.call("collabhub.unlink", json!({"id": doc})).unwrap()["unlinked"], true);
    assert_eq!(engine.call("collabhub.unlink", json!({"id": doc})).unwrap()["unlinked"], false);
    assert!(engine.call("collabhub.open", json!({"id": doc})).is_err());
    assert!(engine.state().hub_links.is_empty());
}

#[test]
fn a_whiteboard_becomes_a_collabhub_board_and_hostile_answers_are_refused() {
    let engine = Engine::open(crate::Options { data_dir: None, secrets: None }).unwrap();
    let (shared, _) = connect(&engine);
    let board = engine.call("artifact.create", json!({"kind": "board", "title": "Ideen"})).unwrap()["id"].as_str().unwrap().to_string();
    // Two notes, an arrow between them and a drawing.
    let mut b = aiscraft_board::Board::new();
    let a = b.add(aiscraft_board::Element::new(aiscraft_board::Kind::Note, 0.0, 0.0).with_text("Wald").with_color("green"));
    let c = b.add(aiscraft_board::Element::new(aiscraft_board::Kind::Note, 400.0, 0.0).with_text("Wiese"));
    let (ea, ec) = (b.element(&a).unwrap(), b.element(&c).unwrap());
    b.add(aiscraft_board::Element::connector(&ea, &ec));
    b.add(aiscraft_board::Element::path(aiscraft_board::Kind::Freehand, &[(0.0, 0.0), (5.0, 5.0), (9.0, 2.0)]));
    let b64 = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, b.encode_state());
    engine.call("artifact.save", json!({"id": board, "state_b64": b64})).unwrap();

    // Without a chat open the view has no place; the copy is made all the same.
    let out = engine.call("collabhub.share", json!({"id": board})).unwrap();
    assert_eq!(out["view"], "none");
    assert_eq!(out["left_out"], json!(["1 Freihand-Zeichnung"]));
    let create = calls(&shared, "create");
    assert_eq!(create[0]["kind"], "board");
    let els = create[0]["elements"].as_array().unwrap();
    assert_eq!(els.len(), 3, "{els:?}");
    let sticky: Vec<&Value> = els.iter().filter(|e| e["type"] == "sticky").collect();
    assert_eq!(sticky.len(), 2);
    let wald = sticky.iter().find(|e| e["text"] == "Wald").unwrap();
    assert_eq!(wald["backgroundColor"], "gruen");
    let arrow = els.iter().find(|e| e["type"] == "arrow").unwrap();
    assert_eq!(arrow["start"], wald["ref"], "the arrow keeps its ends");
    assert!(arrow.get("points").is_none());

    // A server that answers with a bad id or link: nothing is linked.
    let doc = engine.call("artifact.create", json!({"kind": "document", "title": "Brief"})).unwrap()["id"].as_str().unwrap().to_string();
    shared.lock().unwrap().bad_id = Some("../../etc".into());
    let e = engine.call("collabhub.share", json!({"id": doc})).unwrap_err();
    assert!(e.message.contains("Kennung"), "{}", e.message);
    assert!(!engine.state().hub_links.contains_key(&doc));

    // Worksheets do not go (yet).
    let e = crate::collabhub::create_args(aiscraft_core::ArtifactKind::Worksheet, "Blatt", b"", false).unwrap_err();
    assert!(e.message.contains("Bereitstellen"), "{}", e.message);
}
