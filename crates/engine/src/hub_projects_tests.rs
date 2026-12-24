//! Projects linked with KI-CollabHub (#283) against a scripted CollabHub (MCP over HTTP):
//! `collabhub.projects` lists only the projects the person is a member of, `collabhub.project_link`
//! links one of them (nothing else), its skills apply only in the project's chats, sharing from the
//! project puts the copy into the hub project, and a hub project gone there shows as a broken link
//! whose skills drop out.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::Engine;

#[derive(Default)]
struct Hub {
    /// Projects the person is a member of: id → (title, skill ids linked with it).
    projects: BTreeMap<String, (String, Vec<String>)>,
    /// Skills: id → (SKILL.md, reachable only through a project).
    skills: BTreeMap<String, (String, bool)>,
    /// Every tools/call: name and arguments.
    calls: Vec<(String, Value)>,
    /// Calls fail as if the hub could not be reached.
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

fn fail(why: &str) -> Value {
    json!({"isError": true, "content": [{"type": "text", "text": why}]})
}

const TOOLS: [&str; 7] = ["create", "share", "open", "board_edit", "skill_list", "skill_get", "project_list"];

fn answer(s: &mut Hub, name: &str, args: &Value) -> Value {
    if s.down {
        return fail("Wartung");
    }
    let link = |id: &str| format!("https://hub.example.org/d/{id}");
    match name {
        "project_list" => {
            let mut list: Vec<Value> =
                s.projects.iter().map(|(id, (t, _))| json!({"id": id, "titel": t, "link": format!("https://hub.example.org/p/{id}")})).collect();
            // Malformed entries from the server are left out.
            list.push(json!({"id": "../boese", "titel": "Böse"}));
            text(json!({"projekte": list}))
        }
        "skill_list" => {
            let only: Option<Vec<String>> = match args["projekt"].as_str() {
                Some(p) => match s.projects.get(p) {
                    Some((_, sk)) => Some(sk.clone()),
                    None => return fail(&format!("Projekt {p} nicht gefunden oder du bist kein Mitglied. Siehe project_list.")),
                },
                None => None,
            };
            let list: Vec<Value> = s
                .skills
                .iter()
                .filter(|(id, (_, via))| only.as_ref().is_none_or(|o| o.contains(id)) && (!via || s.projects.values().any(|(_, sk)| sk.contains(id))))
                .map(|(id, (_, via))| {
                    let mut e = json!({"id": id, "status": "geprueft", "hash": "h1", "link": link(id)});
                    if *via {
                        e["ueber_projekt"] = json!(["Klimawoche"]);
                    }
                    e
                })
                .collect();
            text(json!({"skills": list}))
        }
        "skill_get" => match s.skills.get(args["skill"].as_str().unwrap_or("")) {
            Some((md, _)) => {
                let id = args["skill"].as_str().unwrap_or("");
                text(json!({"id": id, "status": "geprueft", "hash": "h1", "link": link(id), "skill_md": md, "dateien": []}))
            }
            None => fail("Skill nicht gefunden oder kein Zugriff."),
        },
        "create" => match args["projekt"].as_str() {
            Some(p) if !s.projects.contains_key(p) => fail(&format!("Projekt {p} nicht gefunden oder du bist kein Mitglied.")),
            _ => {
                let id = format!("doc{}", s.calls.len());
                json!({"content": [{"type": "text", "text": json!({"id": id, "link": link(&id)}).to_string()}],
                       "structuredContent": {"id": id, "kind": "text", "title": args["title"], "link": link(&id)}})
            }
        },
        _ => fail("unbekannt"),
    }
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
                            json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "collabhub", "version": "0.34.0"}})
                        }
                        "tools/list" => json!({ "tools": TOOLS.map(tool).to_vec() }),
                        "tools/call" => {
                            let name = v["params"]["name"].as_str().unwrap_or("").to_string();
                            let args = v["params"]["arguments"].clone();
                            let mut s = shared.lock().unwrap();
                            s.calls.push((name.clone(), args.clone()));
                            answer(&mut s, &name, &args)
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

fn md(name: &str, description: &str) -> String {
    format!("---\nname: {name}\ndescription: {description}\n---\n\n# Anleitung\n1. Los")
}

fn connect(engine: &Engine) -> (Shared, String) {
    let shared = Shared::default();
    {
        let mut h = shared.lock().unwrap();
        h.projects.insert("p1".into(), ("Klimawoche".into(), vec!["s2".into()]));
        h.projects.insert("p2".into(), ("Mathe-Fachschaft".into(), vec![]));
        h.skills.insert("s1".into(), (md("protokoll-fuehren", "Protokoll führen"), false));
        h.skills.insert("s2".into(), (md("klimaquiz-bauen", "Klimaquiz für die Projektwoche"), true));
    }
    let origin = hub_server(engine, shared.clone());
    let conn = engine.call("connector.add", json!({"name": "KI-CollabHub", "url": format!("{origin}/mcp")})).unwrap()["id"].as_str().unwrap().to_string();
    assert!(engine.wait_for(Duration::from_secs(10), |s| s.connectors.iter().any(|k| k.id == conn && k.tools.len() == TOOLS.len())), "the hub's tools load");
    (shared, conn)
}

fn titles(engine: &Engine, request: &str, project: Option<&str>) -> Vec<String> {
    crate::skills::relevant(engine.ctx(), request, 3, project, &Default::default()).into_iter().map(|s| s.title).collect()
}

#[test]
fn a_project_is_linked_with_a_collabhub_project_and_gets_its_skills() {
    let (engine, _) = crate::tests::engine_with_backend();
    let pid = engine.call("project.create", json!({"name": "Projektwoche Klima"})).unwrap()["id"].as_str().unwrap().to_string();
    // No CollabHub yet: the way to connect it.
    let e = engine.call("collabhub.projects", json!({})).unwrap_err();
    assert!(e.message.contains("KI-CollabHub"), "{}", e.message);
    assert!(engine.state().hub_project_choices.error.is_some(), "the dialog says why");

    let (shared, conn) = connect(&engine);
    // Only the projects the person is a member of, malformed ones left out.
    let out = engine.call("collabhub.projects", json!({})).unwrap();
    let ids: Vec<&str> = out["projects"].as_array().unwrap().iter().filter_map(|p| p["id"].as_str()).collect();
    assert_eq!(ids, vec!["p1", "p2"], "{out}");
    assert_eq!(out["projects"][0]["title"], "Klimawoche");
    let ch = engine.state().hub_project_choices.clone();
    assert!(!ch.loading && ch.error.is_none() && ch.projects.len() == 2, "{ch:?}");

    // Not a member (or made up), or a project here that does not exist: no link.
    let e = engine.call("collabhub.project_link", json!({"project": pid, "hub_project": "p9"})).unwrap_err();
    assert!(e.message.contains("kein Mitglied"), "{}", e.message);
    assert!(engine.call("collabhub.project_link", json!({"project": pid, "hub_project": "../x"})).is_err());
    assert!(engine.call("collabhub.project_link", json!({"project": "nope", "hub_project": "p1"})).is_err());
    assert!(engine.state().hub_projects.is_empty());

    // Before linking: the skill reachable only through the hub project is not taken over.
    engine.call("skill.sync_collabhub", json!({})).unwrap();
    let hub_titles = |e: &Engine| e.state().skills.iter().filter(|s| s.from_hub()).map(|s| s.title.clone()).collect::<Vec<_>>();
    assert_eq!(hub_titles(&engine), vec!["protokoll fuehren"]);

    // Linked: kept with its id, title and link; the next match brings the project's skills.
    let out = engine.call("collabhub.project_link", json!({"project": pid, "hub_project": "p1"})).unwrap();
    assert_eq!(out["hub_project"]["title"], "Klimawoche", "{out}");
    let l = engine.state().hub_projects.get(&pid).cloned().unwrap();
    assert_eq!((l.connector.as_str(), l.id.as_str(), l.link.as_str(), l.broken), (conn.as_str(), "p1", "https://hub.example.org/p/p1", false));
    assert_eq!(engine.state().hub_skill_sync.at, 0, "matched again right away");
    engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert!(calls(&shared, "skill_list").iter().any(|a| a["projekt"] == "p1" && a["nur_geprueft"] == true));
    let quiz = engine.state().skills.iter().find(|s| s.title == "klimaquiz bauen").cloned().expect("the project's skill");
    let h = quiz.hub.unwrap();
    assert!(h.via_project && h.projects == vec!["p1".to_string()], "{h:?}");

    // It applies only in the project's chats; the person's own skills everywhere.
    assert_eq!(titles(&engine, "Klimaquiz bauen", Some(&pid)), vec!["klimaquiz bauen"]);
    assert!(titles(&engine, "Klimaquiz bauen", None).is_empty());
    let other = engine.call("project.create", json!({"name": "Mathe"})).unwrap()["id"].as_str().unwrap().to_string();
    assert!(titles(&engine, "Klimaquiz bauen", Some(&other)).is_empty());
    assert_eq!(titles(&engine, "Protokoll führen", None), vec!["protokoll fuehren"]);
    // Through recall, too: the request in a chat of the project.
    engine.call("chat.new", json!({"project": pid})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let conv = engine.state().current.clone().map(|id| engine.state().conversation(&id).cloned().unwrap()).unwrap();
    let r = crate::skills::recall(engine.ctx(), &conv, "Klimaquiz bauen");
    assert!(r.items.iter().any(|i| i.label.contains("klimaquiz")), "{:?}", r.items);

    // Not reachable: the link and the skills stay.
    shared.lock().unwrap().down = true;
    assert!(engine.call("skill.sync_collabhub", json!({})).is_err());
    assert!(!engine.state().hub_projects[&pid].broken);
    assert_eq!(titles(&engine, "Klimaquiz bauen", Some(&pid)).len(), 1);
    shared.lock().unwrap().down = false;

    // Gone there (or no member any more): a broken link, its skills drop out, nothing crashes.
    shared.lock().unwrap().projects.remove("p1");
    engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert!(engine.state().hub_projects[&pid].broken);
    assert!(titles(&engine, "Klimaquiz bauen", Some(&pid)).is_empty());
    assert!(!engine.state().skills.iter().any(|s| s.title == "klimaquiz bauen"));
    // Back there: working again.
    shared.lock().unwrap().projects.insert("p1".into(), ("Klimawoche".into(), vec!["s2".into()]));
    engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert!(!engine.state().hub_projects[&pid].broken);
    assert_eq!(titles(&engine, "Klimaquiz bauen", Some(&pid)).len(), 1);

    // Unlinked: its skills go at once and with the next match; the project there stays.
    assert_eq!(engine.call("collabhub.project_unlink", json!({"project": pid})).unwrap()["unlinked"], true);
    assert!(titles(&engine, "Klimaquiz bauen", Some(&pid)).is_empty());
    assert_eq!(engine.call("collabhub.project_unlink", json!({"project": pid})).unwrap()["unlinked"], false);
    engine.call("skill.sync_collabhub", json!({})).unwrap();
    assert!(!engine.state().skills.iter().any(|s| s.title == "klimaquiz bauen"));
    assert!(shared.lock().unwrap().projects.contains_key("p1"));

    // Kept across a restart of the settings (loaded from the store).
    engine.call("collabhub.project_link", json!({"project": pid, "hub_project": "p2"})).unwrap();
    engine.ctx().update(|s| s.hub_projects.clear());
    crate::hub_projects::load(engine.ctx());
    assert_eq!(engine.state().hub_projects[&pid].id, "p2");
    // The project deleted here: its link goes, too.
    engine.call("project.delete", json!({"id": pid})).unwrap();
    assert!(engine.state().hub_projects.is_empty());
    crate::hub_projects::load(engine.ctx());
    assert!(engine.state().hub_projects.is_empty());
}

#[test]
fn sharing_from_a_linked_project_puts_the_copy_into_the_hub_project() {
    let (engine, _) = crate::tests::engine_with_backend();
    let (shared, _) = connect(&engine);
    let pid = engine.call("project.create", json!({"name": "Projektwoche Klima"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("collabhub.project_link", json!({"project": pid, "hub_project": "p1"})).unwrap();
    engine.call("chat.new", json!({"project": pid})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let doc = engine.call("artifact.create", json!({"kind": "document", "title": "Laufzettel", "content": "# Stationen"})).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let out = engine.call("collabhub.share", json!({"id": doc, "open": false})).unwrap();
    assert_eq!(calls(&shared, "create")[0]["projekt"], "p1");
    assert_eq!(out["hub_project"], "Klimawoche", "{out}");

    // Outside the project: as before, no project there.
    engine.call("chat.new", json!({"project": null})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let loose = engine.call("artifact.create", json!({"kind": "document", "title": "Notiz", "content": "frei"})).unwrap()["id"].as_str().unwrap().to_string();
    let out = engine.call("collabhub.share", json!({"id": loose, "open": false})).unwrap();
    assert!(calls(&shared, "create")[1].get("projekt").is_none());
    assert!(out["hub_project"].is_null());

    // A broken link: the copy does not go into the hub project.
    engine.ctx().update(|s| {
        if let Some(l) = s.hub_projects.get_mut(&pid) {
            l.broken = true;
        }
    });
    engine.call("chat.new", json!({"project": pid})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let third = engine.call("artifact.create", json!({"kind": "document", "title": "Plan", "content": "x"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("collabhub.share", json!({"id": third, "open": false})).unwrap();
    assert!(calls(&shared, "create")[2].get("projekt").is_none());
}
