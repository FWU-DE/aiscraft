//! Functional tests for learning apps and worksheets (`learn/`). Included from `tests.rs`, so
//! `every_command_has_a_functional_test` sees them.

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{Engine, Options};

const APP_V1: &str = "<!doctype html>\n<html lang=\"de\"><head><title>Bruch-Trainer</title></head><body><h1>Brüche</h1><script>fetch('https://tracker.example/x')</script></body></html>";
const APP_V2: &str = "<!doctype html>\n<html lang=\"de\"><head><title>Bruch-Trainer</title></head><body><h1>Brüche, Version 2</h1></body></html>";

fn sheet_json() -> Value {
    json!({
        "format": "aiscraft-worksheet", "version": 1, "title": "Bruchrechnung", "subject": "Mathematik", "grade": "6",
        "instructions": "Bearbeite alle Aufgaben.",
        "tasks": [
            {"id": "t1", "type": "choice", "prompt": "Welcher Bruch ist groesser?", "points": 1, "options": [{"text": "1/2", "correct": true}, {"text": "1/3"}]},
            {"id": "t2", "type": "true_false", "prompt": "1/4 ist kleiner als 1/2.", "answer": true},
            {"id": "t3", "type": "cloze", "prompt": "Ergaenze.", "text": "1/2 = [[2/4|0,5]]", "points": 2},
            {"id": "t4", "type": "numeric", "prompt": "Kehrwert von 4 als Dezimalzahl", "answer": 0.25, "tolerance": 0.001},
            {"id": "t5", "type": "free_text", "prompt": "Erklaere, warum 2/4 = 1/2 ist.", "sample": "Kuerzen mit 2", "points": 2}
        ]
    })
}

fn h5p_json() -> Value {
    json!({
        "format": "aiscraft-h5p", "version": 1, "title": "Igel", "intro": "Teste dein Wissen.",
        "tasks": [
            {"type": "choice", "prompt": "Was frisst der Igel?", "options": [{"text": "Insekten", "correct": true}, {"text": "Gras", "feedback": "Igel fressen Tiere"}]},
            {"type": "true_false", "prompt": "Igel halten Winterschlaf.", "answer": true},
            {"type": "cloze", "prompt": "Ergänze.", "text": "Der Igel hat [[Stacheln]]."},
            {"type": "cloze", "prompt": "Ziehe.", "text": "Igel sind [[nachtaktiv]].", "word_bank": true, "distractors": ["tagaktiv"]}
        ]
    })
}

fn board_json() -> Value {
    json!({
        "title": "Wasserkreislauf", "layout": "mindmap",
        "nodes": [{"id": "a", "text": "Wasserkreislauf"}, {"id": "b", "text": "Verdunstung"}, {"id": "c", "text": "Niederschlag"}],
        "links": [{"from": "a", "to": "b"}, {"from": "a", "to": "c"}]
    })
}

/// What the scripted model answers, by what the request contains.
fn route(req: &str) -> Vec<Value> {
    let text = |t: &str| vec![json!({"choices": [{"delta": {"content": t}}]})];
    let tool = |name: &str, args: Value| {
        vec![
            json!({"choices": [{"delta": {"tool_calls": [{"index": 0, "id": "c1", "function": {"name": name, "arguments": args.to_string()}}]}}]}),
            json!({"choices": [{"delta": {}, "finish_reason": "tool_calls"}]}),
        ]
    };
    let has_tool_result = req.contains("\"role\":\"tool\"");
    if req.contains("Werkzeug calendar_file_create") && !has_tool_result {
        return tool(
            "calendar_file_create",
            json!({"title": "Termine 7b", "events": [{"title": "Elternabend", "start": "2026-12-03T19:00", "end": "2026-12-03T20:30", "location": "Aula"}, {"title": "", "start": "kaputt"}]}),
        );
    }
    if req.contains("Kalendertermine zum Thema: Leer") && !has_tool_result {
        return text("Dazu kenne ich keine Termine.");
    }
    if req.contains("Kalendertermine zum Thema") && !has_tool_result {
        return text(
            "```ics\nBEGIN:VCALENDAR\nBEGIN:VEVENT\nSUMMARY:Klassenarbeit Mathe\nDTSTART;TZID=Europe/Berlin:20270118T080000\nDTEND;TZID=Europe/Berlin:20270118T093000\nEND:VEVENT\nBEGIN:VEVENT\nSUMMARY:Wandertag\nDTSTART;VALUE=DATE:20270615\nEND:VEVENT\nEND:VCALENDAR\n```\n- 18.1.: Klassenarbeit\n- 15.6.: Wandertag",
        );
    }
    if req.contains("Werkzeug board_create") && !has_tool_result {
        return tool("board_create", json!({"board": board_json()}));
    }
    if req.contains("reparierst ein Whiteboard") {
        return text(&if req.contains("NOCHMAL") {
            "```aiscraft-board\n{\"title\":\"NOCHMAL\",\"nodes\":[]}\n```".to_string()
        } else {
            format!("```aiscraft-board\n{}\n```", board_json())
        });
    }
    if req.contains("Whiteboard zum Thema: Dauerkaputt") && !has_tool_result {
        return text("```aiscraft-board\n{\"title\":\"NOCHMAL\",\"nodes\":[]}\n```");
    }
    if req.contains("Whiteboard zum Thema: Kaputt") && !has_tool_result {
        return text("```aiscraft-board\n{\"title\":\"Wasser\",\"nodes\":[{\"id\":\"a\"}]}\n```");
    }
    if req.contains("Whiteboard zum Thema") && !has_tool_result {
        return text(&format!("Hier dein Whiteboard:\n```aiscraft-board\n{}\n```", board_json()));
    }
    if req.contains("Werkzeug h5p_create") && !has_tool_result {
        return tool("h5p_create", json!({"h5p": h5p_json()}));
    }
    if req.contains("überarbeitest H5P-Inhalt") {
        let mut h = h5p_json();
        h["title"] = json!("Igel leicht");
        return text(&format!("```aiscraft-h5p\n{h}\n```"));
    }
    if req.contains("reparierst H5P-Inhalt") || (req.contains("H5P-Quiz zum Thema") && !has_tool_result) {
        return text(&format!("Hier dein Quiz:\n```aiscraft-h5p\n{}\n```", h5p_json()));
    }
    if req.contains("Werkzeug worksheet_create") && !has_tool_result {
        return tool("worksheet_create", json!({"worksheet": sheet_json()}));
    }
    if req.contains("Werkzeug learning_app_create") && !has_tool_result {
        return tool("learning_app_create", json!({"title": "Bruch-Trainer", "html": APP_V1}));
    }
    if has_tool_result {
        return text("Fertig.");
    }
    if req.contains("interaktive Lern-App zum Thema") || req.contains("Lern-App zum Thema") {
        return text(&format!("Hier ist deine App:\n\n```html\n{APP_V1}\n```\n\nViel Spaß."));
    }
    if req.contains("Du reparierst ein Arbeitsblatt") || req.contains("wandelst ein Dokument") || req.contains("interaktives Arbeitsblatt zum Thema") {
        return text(&format!("```aiscraft-worksheet\n{}\n```", sheet_json()));
    }
    if req.contains("überarbeitest eine Lern-App") {
        return text(&format!("```html\n{APP_V2}\n```"));
    }
    if req.contains("überarbeitest ein Arbeitsblatt") {
        let mut s = sheet_json();
        s["title"] = json!("Bruchrechnung leicht");
        return text(&format!("```aiscraft-worksheet\n{s}\n```"));
    }
    text("Okay.")
}

fn routed_engine() -> Engine {
    routed_engine_logged().0
}

/// The routed engine and the JSON bodies of the chat requests it sent.
fn routed_engine_logged() -> (Engine, std::sync::Arc<std::sync::Mutex<Vec<Value>>>) {
    let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let sent = log.clone();
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let url = engine.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let sent = sent.clone();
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
                        let body = r#"{"data":[{"id":"m"}]}"#;
                        let _ = sock
                            .write_all(
                                format!(
                                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
                                    body.len()
                                )
                                .as_bytes(),
                            )
                            .await;
                        return;
                    }
                    if let Some(body) = req.split_once("\r\n\r\n").and_then(|(_, b)| serde_json::from_str::<Value>(b).ok()) {
                        sent.lock().unwrap().push(body);
                    }
                    // JSON-escaped in the request body: unescape quotes so routes match plain text.
                    let plain = req.replace("\\\"", "\"").replace("\\n", "\n");
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    for c in route(&plain) {
                        let _ = sock.write_all(format!("data: {c}\n\n").as_bytes()).await;
                    }
                    let _ = sock.write_all(b"data: [DONE]\n\n").await;
                });
            }
        });
        format!("http://{addr}/v1")
    });
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    (engine, log)
}

/// Format requests (#56): the backend gets the whole format spec, exactly as before; the chat
/// and the Markdown export show the teacher's words with the spec folded away, for every
/// format in the registry.
#[test]
fn format_requests_send_the_spec_but_show_only_the_topic() {
    use crate::learn::{app_prompt, formats, worksheet_prompt};
    let (engine, log) = routed_engine_logged();
    engine.call("settings.set", json!({"key": "tools", "value": false})).unwrap();
    let cases = [
        ("worksheet.request", "worksheet", worksheet_prompt("Bruchrechnung (Klasse: 6)", 8, false, true)),
        ("learning_app.request", "learning_app", app_prompt("Bruchrechnung (Klasse: 6)", false)),
        ("h5p.request", "h5p", crate::learn::h5p::h5p_prompt("Bruchrechnung (Klasse: 6)", 6, false)),
        ("board.request", "board", crate::learn::board::board_prompt("Bruchrechnung (Klasse: 6)", None, false)),
        ("calendar.request", "calendar", crate::learn::calendar::calendar_prompt("Bruchrechnung (Klasse: 6)", false)),
    ];
    assert_eq!(cases.len(), formats::formats().len(), "every format in the registry is covered");
    for (command, format, expected) in cases {
        engine.call("chat.new", json!({})).unwrap();
        log.lock().unwrap().clear();
        let out = engine.call(command, json!({"topic": "Bruchrechnung", "grade": "6"})).unwrap();
        assert_eq!(out["created"], true, "{command}: {out}");
        // Sent payload unchanged: the last user message the server got is the whole prompt.
        let bodies = log.lock().unwrap().clone();
        let sent = bodies[0]["messages"].as_array().unwrap().iter().rev().find(|m| m["role"] == "user").unwrap()["content"].clone();
        let sent = sent.as_str().map(str::to_string).unwrap_or_else(|| sent.to_string());
        assert_eq!(sent, expected, "{command}: the backend gets the full format spec");
        // Stored whole, shown split.
        let s = engine.state();
        let user = s.messages.iter().find(|m| m.role == aiscraft_core::Role::User).unwrap();
        let title = &s.conversations.iter().find(|c| Some(&c.id) == s.current.as_ref()).unwrap().title;
        assert!(title.ends_with(": Bruchrechnung (Klasse: 6)"), "{command}: the chat is named after the topic, got {title}");
        assert_eq!(user.content, expected);
        let r = formats::split_request(&user.content).unwrap();
        assert_eq!(r.format.id, format);
        assert_eq!(r.topic, "Bruchrechnung (Klasse: 6)");
        assert!(r.spec.contains(&(r.format.prompt_description)(&formats::PromptOptions::default())), "{command}: the folded part is the spec");
        // The export carries a one-line note, not the spec.
        let md = engine.call("chat.export", json!({})).unwrap()["text"].as_str().unwrap().to_string();
        assert!(md.contains("Bruchrechnung (Klasse: 6)") && md.contains(&format!("_Mit Formatvorgabe: {}_", r.format.label)), "{md}");
        assert!(!md.contains(&(r.format.prompt_description)(&formats::PromptOptions::default())), "{command}: no spec in the export");
    }
}

/// Whiteboards as an output format (#56): the request carries the format, the block becomes a
/// laid-out board; a broken block gets exactly one repair round, then the answer stays text;
/// tool backends get `board_create`; a plain message carries no format description.
#[test]
fn whiteboard_format_one_round_one_repair_at_most() {
    use aiscraft_core::ArtifactKind;
    let (engine, log) = routed_engine_logged();
    engine.call("settings.set", json!({"key": "tools", "value": false})).unwrap();
    // A plain message: no format description goes along.
    engine.call("chat.send", json!({"text": "Was ist der Wasserkreislauf?"})).unwrap();
    let first = log.lock().unwrap()[0].to_string();
    assert!(!first.contains("aiscraft-board") && !first.contains("aiscraft-worksheet"), "{first}");

    engine.call("chat.new", json!({})).unwrap();
    let out = engine.call("board.request", json!({"topic": "Wasserkreislauf", "layout": "mindmap"})).unwrap();
    assert_eq!(out["created"], true, "{out}");
    let id = out["id"].as_str().unwrap().to_string();
    let s = engine.state();
    let a = s.artifacts.iter().find(|a| a.id == id).unwrap();
    assert_eq!((a.kind, a.title.as_str()), (ArtifactKind::Board, "Wasserkreislauf"));
    let text = engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string();
    assert!(text.contains("Verdunstung") && text.contains("Niederschlag"), "{text}");
    assert!(s.messages[0].content.contains("Anordnung: mindmap") && s.messages[0].content.contains("Format aiscraft-board"));
    assert!(engine.call("board.request", json!({"topic": "Wasser", "layout": "spirale"})).is_err());

    // Broken, repaired once.
    engine.call("chat.new", json!({})).unwrap();
    log.lock().unwrap().clear();
    let out = engine.call("board.request", json!({"topic": "Kaputt"})).unwrap();
    assert_eq!(out["created"], true, "{out}");
    assert_eq!(log.lock().unwrap().len(), 2, "the answer and one repair round");
    // Broken twice: no second repair, the answer stays text.
    engine.call("chat.new", json!({})).unwrap();
    log.lock().unwrap().clear();
    let before = engine.state().artifacts.len();
    let out = engine.call("board.request", json!({"topic": "Dauerkaputt"})).unwrap();
    assert_eq!(out["created"], false, "{out}");
    assert_eq!(log.lock().unwrap().len(), 2, "one repair round at most");
    assert_eq!(engine.state().artifacts.len(), before);

    // From a block (the card in the chat), from an object, through artifact.create.
    let block = format!("Text\n```aiscraft-board\n{}\n```", json!({"layout": "flow", "nodes": ["Erst", "Dann", "Zuletzt"]}));
    let out = engine.call("board.create", json!({"content": block, "title": "Ablauf"})).unwrap();
    assert_eq!((out["nodes"].as_u64(), out["layout"].as_str()), (Some(3), Some("flow")));
    let out = engine.call("board.create", json!({"board": board_json()})).unwrap();
    assert_eq!(out["nodes"], 3);
    assert!(engine.call("board.create", json!({"content": "{kaputt"})).is_err());
    let out = engine.call("artifact.create", json!({"kind": "board", "content": board_json().to_string()})).unwrap();
    let board_id = out["id"].as_str().unwrap().to_string();
    // Cards added to an open board from a JSON block.
    let added = engine.call("artifact.board_add", json!({"id": board_id, "outline": board_json().to_string()})).unwrap();
    assert!(added["added"].as_u64().unwrap() >= 3, "{added}");

    // With tools: board_create from the same description.
    engine.call("settings.set", json!({"key": "tools", "value": true})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    let out = engine.call("board.request", json!({"topic": "Wasserkreislauf"})).unwrap();
    assert_eq!(out["created"], true, "{out}");
    assert!(crate::learn::tool_specs(true).iter().any(|t| t.name == "board_create" && t.description.contains("aiscraft-board")));
}

/// Dates as a calendar file (#51), a format of the registry: the request carries the iCalendar
/// description, the answer's block is checked and saved as our own .ics (time zone, UID,
/// folding); a table with dates works too; tool backends get the file as a download.
#[test]
fn dates_become_a_calendar_file() {
    let (engine, log) = routed_engine_logged();
    engine.call("settings.set", json!({"key": "tools", "value": false})).unwrap();
    let out = engine.call("calendar.request", json!({"topic": "Termine 7b", "grade": "7"})).unwrap();
    assert_eq!(out["events"], 2, "{out}");
    assert!(log.lock().unwrap()[0].to_string().contains("BEGIN:VEVENT"), "the format goes along");
    let mid = engine.state().messages[1].id.clone();
    let checked = engine.call("calendar.validate", json!({"from_message": mid})).unwrap();
    assert_eq!((checked["ok"].as_bool(), checked["events"][0]["title"].as_str()), (Some(true), Some("Klassenarbeit Mathe")));
    let dir = tmp_dir("ics");
    let path = dir.join("termine.ics");
    let saved = engine.call("calendar.save", json!({"from_message": mid, "title": "Termine 7b", "path": path.display().to_string()})).unwrap();
    assert_eq!(saved["events"], 2);
    let ics = std::fs::read_to_string(&path).unwrap();
    assert!(ics.contains("BEGIN:VTIMEZONE") && ics.contains("DTSTART;TZID=Europe/Berlin:20270118T080000") && ics.contains("UID:"), "{ics}");
    assert!(!ics.contains("Erstellt mit KI"), "not labelled by default outside AIS.chat");
    // A table with dates, and plain text without any.
    let table = "| Datum | Was |\n|---|---|\n| 3.12.2026 | Elternabend |";
    let path2 = dir.join("tabelle.ics");
    engine.call("calendar.save", json!({"content": table, "path": path2.display().to_string()})).unwrap();
    assert!(std::fs::read_to_string(&path2).unwrap().contains("SUMMARY:Elternabend"));
    assert!(engine.call("calendar.save", json!({"content": "keine Termine", "path": path2.display().to_string()})).is_err());
    assert_eq!(engine.call("calendar.validate", json!({"content": "nichts"})).unwrap()["ok"], false);
    let out = engine.call("calendar.request", json!({"topic": "Leer"})).unwrap();
    assert_eq!(out["events"], 0);
    assert!(engine.state().notices.iter().any(|n| n.text.contains("keine Termine")));
    // With tools: calendar_file_create puts the file into the chat; broken events are skipped.
    engine.call("settings.set", json!({"key": "tools", "value": true})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("calendar.request", json!({"topic": "Elternabend"})).unwrap();
    let s = engine.state();
    let file = s.messages.iter().flat_map(|m| &m.attachments).find(|a| a.name.ends_with(".ics")).expect("a calendar file in the chat");
    assert_eq!(file.mime, "text/calendar");
    let body = std::fs::read_to_string(file.local_path.as_ref().unwrap()).unwrap();
    assert!(body.contains("SUMMARY:Elternabend") && body.contains("LOCATION:Aula"), "{body}");
}

/// AIS.chat has no tools: the format description travels in the message text, once per format
/// request and never with a plain message.
#[test]
fn ais_chat_gets_the_format_in_the_message_text() {
    let (engine, posted) = super::ais_engine();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let plain = posted.lock().unwrap().last().cloned().unwrap();
    assert!(!plain.contains("aiscraft-board"), "{plain}");
    engine.call("chat.new", json!({})).unwrap();
    let out = engine.call("board.request", json!({"topic": "Wasserkreislauf"})).unwrap();
    assert_eq!(out["created"], false, "the scripted answer has no block: {out}");
    let sent = posted.lock().unwrap().last().cloned().unwrap();
    assert!(sent.contains("Whiteboard zum Thema: Wasserkreislauf") && sent.contains("aiscraft-board"), "{sent}");
    assert!(!sent.contains("board_create"), "no tool wording for AIS.chat");
    assert!(engine.state().notices.iter().any(|n| n.text.contains("kein Whiteboard")));
}

fn tmp_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aiscraft-{name}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Without tools (the AIS.chat way): the prompt helper asks for an html block, the answer
/// becomes a learning app; it is saved with the CSP, revised to a new version, and opening it
/// is refused in an engine without a data folder.
#[test]
fn learning_app_from_an_html_block() {
    let engine = routed_engine();
    engine.call("settings.set", json!({"key": "tools", "value": false})).unwrap();
    assert!(engine.call("learning_app.request", json!({"topic": " "})).is_err(), "a topic is needed");
    assert!(engine.call("worksheet.request", json!({"topic": "\""})).is_err(), "a stray quote is no topic");
    let out = engine.call("learning_app.request", json!({"topic": "Brüche vergleichen", "grade": "6"})).unwrap();
    assert_eq!(out["created"], true);
    let id = out["id"].as_str().unwrap().to_string();
    let s = engine.state();
    let a = s.artifacts.iter().find(|a| a.id == id).unwrap();
    assert_eq!(a.kind, aiscraft_core::ArtifactKind::App);
    assert_eq!(a.title, "Bruch-Trainer");
    assert_eq!(s.open_artifact.as_deref(), Some(id.as_str()));
    // The request carried the constraints.
    assert!(s.messages[0].content.contains("keine externen Skripte") && s.messages[0].content.contains("```html"));

    // Saved copy: CSP before the script.
    let dir = tmp_dir("app");
    let path = dir.join("app.html");
    engine.call("learning_app.save", json!({"id": id, "path": path.display().to_string()})).unwrap();
    let saved = std::fs::read_to_string(&path).unwrap();
    assert!(saved.find("Content-Security-Policy").unwrap() < saved.find("<script>").unwrap());
    assert!(saved.contains("default-src 'none'"));
    let exported = engine.call("artifact.export", json!({"id": id, "format": "html"})).unwrap();
    assert!(exported["text"].as_str().unwrap().contains("Content-Security-Policy"));
    let _ = std::fs::remove_dir_all(dir);

    // Tests never open windows or browsers.
    let err = engine.call("learning_app.open", json!({"id": id})).unwrap_err();
    assert_eq!(err.kind, aiscraft_core::ErrorKind::Unsupported);

    // Revise: a new version, the old one kept.
    engine.call("artifact.revise", json!({"id": id, "instruction": "Version 2"})).unwrap();
    assert!(engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().contains("Version 2"));
    assert!(engine.call("artifact.versions", json!({"id": id})).unwrap().as_array().unwrap().len() >= 3);

    // From a message, and refusing snippets and oversized files.
    let mid = engine.state().messages.iter().find(|m| m.role == aiscraft_core::Role::Assistant && m.content.contains("```html")).unwrap().id.clone();
    let id2 = engine.call("learning_app.create", json!({"from_message": mid})).unwrap()["id"].as_str().unwrap().to_string();
    assert_ne!(id, id2);
    assert!(engine.call("learning_app.create", json!({"html": "<b>nur ein Schnipsel</b>"})).is_err());
    let huge = format!("<!doctype html><html>{}</html>", "x".repeat(crate::learn::MAX_APP_BYTES));
    assert!(engine.call("learning_app.create", json!({"html": huge})).is_err());
    assert!(engine.call("learning_app.save", json!({"id": "nope", "path": "/tmp/x.html"})).is_err());
}

/// With tools: the prompt helpers ask the model to use learning_app_create and worksheet_create.
#[test]
fn tool_backends_create_apps_and_worksheets_with_tools() {
    let engine = routed_engine();
    let out = engine.call("worksheet.request", json!({"topic": "Bruchrechnung", "count": 5})).unwrap();
    assert_eq!(out["created"], true);
    let s = engine.state();
    let ws = s.artifacts.iter().find(|a| a.kind == aiscraft_core::ArtifactKind::Worksheet).unwrap();
    assert_eq!(ws.title, "Bruchrechnung");
    assert!(s.messages.iter().any(|m| m.tool_calls.iter().any(|t| t.name == "worksheet_create")));
    engine.call("chat.new", json!({})).unwrap();
    let out = engine.call("learning_app.request", json!({"topic": "Brüche"})).unwrap();
    assert_eq!(out["created"], true);
    assert!(engine.state().artifacts.iter().any(|a| a.kind == aiscraft_core::ArtifactKind::App));
}

/// Worksheets without points (#72): the setting makes new sheets from the tools path go without
/// points and tells the model so; checking counts right tasks; the flag survives export, model
/// updates and revisions; the per-sheet switch brings the task points back.
#[test]
fn worksheets_without_points_from_the_setting() {
    let (engine, log) = routed_engine_logged();
    assert!(engine.state().settings.worksheet_points, "on by default");
    engine.call("settings.set", json!({"key": "worksheet_points", "value": false})).unwrap();
    let out = engine.call("worksheet.request", json!({"topic": "Bruchrechnung", "count": 5})).unwrap();
    assert_eq!(out["created"], true, "{out}");
    let s = engine.state();
    assert!(s.messages.iter().any(|m| m.tool_calls.iter().any(|t| t.name == "worksheet_create")), "made by the tool");
    let id = s.artifacts.iter().find(|a| a.kind == aiscraft_core::ArtifactKind::Worksheet).unwrap().id.clone();
    // The model was told: in the request and in the tool description.
    let sent = log.lock().unwrap().clone();
    let first = sent.first().unwrap().to_string();
    assert!(first.contains("keine Punkte") && first.contains("(ohne Punkte)"), "the request says so");
    let tool = sent.first().unwrap()["tools"].as_array().unwrap().iter().find(|t| t["function"]["name"] == "worksheet_create").unwrap().to_string();
    assert!(tool.contains("keine Punkte"), "{tool}");
    // The model sent points anyway: the sheet has none, the task points are kept.
    let text = engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string();
    assert!(text.contains("\"points\": false") && text.contains("\"points\": 2"), "{text}");
    let r = engine.call("worksheet.check", json!({"id": id, "answers": {"t1": [0], "t2": false, "t3": ["0.5"], "t4": "0,25", "t5": "weil"}})).unwrap();
    assert!(r.get("points").is_none() && r.get("max").is_none() && r["results"][0].get("points").is_none(), "{r}");
    assert_eq!((r["right"].as_u64(), r["checked"].as_u64(), r["open"].as_u64()), (Some(3), Some(4), Some(1)), "{r}");
    // JSON export keeps the flag; the printout names no points.
    let json_out = engine.call("worksheet.export", json!({"id": id, "format": "json"})).unwrap();
    let decoded = String::from_utf8(decode(&json_out)).unwrap();
    assert!(decoded.contains("\"points\": false"));
    for variant in ["arbeitsblatt", "loesung"] {
        let md = engine.call("artifact.export", json!({"id": id, "format": "markdown", "variant": variant})).unwrap()["text"].as_str().unwrap().to_string();
        assert!(md.contains("Welcher Bruch") && !md.contains("Punkt") && !md.contains("Gesamt"), "{variant}: {md}");
    }
    // A model update and an AI revision keep the teacher's switch.
    let r = crate::learn::run_tool(engine.ctx(), "worksheet_update", &json!({"id": id, "worksheet": sheet_json()})).unwrap().unwrap();
    assert!(r.contains("aktualisiert"));
    engine.call("artifact.revise", json!({"id": id, "instruction": "leichter"})).unwrap();
    let text = engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string();
    assert!(text.contains("Bruchrechnung leicht") && text.contains("\"points\": false"), "{text}");
    // Switched back on: the points are there again.
    engine.call("worksheet.set_points", json!({"id": id, "points": true})).unwrap();
    let r = engine.call("worksheet.check", json!({"id": id, "answers": {"t1": [0], "t3": ["0.5"]}})).unwrap();
    assert_eq!(r["points"], 3.0, "{r}");
    assert_eq!(r["max"], 5.0);
    assert!(!engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().contains("\"points\": false"));
    assert!(engine.call("worksheet.set_points", json!({"id": id})).is_err(), "points must be given");
    assert!(engine.call("worksheet.set_points", json!({"id": "nope", "points": false})).is_err());
    // With the setting on again, a new sheet counts points.
    engine.call("settings.set", json!({"key": "worksheet_points", "value": true})).unwrap();
    let out = engine.call("worksheet.create", json!({"worksheet": sheet_json()})).unwrap();
    let text = engine.call("artifact.get", json!({"id": out["id"]})).unwrap()["text"].as_str().unwrap().to_string();
    assert!(!text.contains("\"points\": false"));
}

/// Worksheets: from a block (AIS.chat), validation, editing tasks, checking answers, export as
/// PDF (sheet and solutions) and Word, printing refused in tests, conversion from a document.
#[test]
fn worksheet_flow_end_to_end() {
    let engine = routed_engine();
    engine.call("settings.set", json!({"key": "tools", "value": false})).unwrap();
    let out = engine.call("worksheet.request", json!({"topic": "Bruchrechnung", "grade": "6"})).unwrap();
    assert_eq!(out["created"], true, "{out}");
    let id = out["id"].as_str().unwrap().to_string();
    assert!(engine.state().messages[0].content.contains("```aiscraft-worksheet"));

    // Validate.
    let v = engine.call("worksheet.validate", json!({"content": sheet_json().to_string()})).unwrap();
    assert_eq!(v["ok"], true);
    assert_eq!(v["tasks"], 5);
    let v = engine.call("worksheet.validate", json!({"content": "{kaputt"})).unwrap();
    assert_eq!(v["ok"], false);

    // Check answers.
    let r = engine.call("worksheet.check", json!({"id": id, "answers": {"t1": [0], "t2": false, "t3": ["0.5"], "t4": "0,25", "t5": "weil"}})).unwrap();
    assert_eq!(r["max"], 5.0);
    assert_eq!(r["points"], 4.0, "{r}");
    assert_eq!(r["open"], 1);
    assert_eq!(r["results"][1]["correct"], false);
    assert!(r["results"][4]["correct"].is_null(), "free text is the teacher's");
    assert!(engine.call("worksheet.check", json!({"id": id, "answers": "nope"})).unwrap()["points"] == 0.0);

    // Edit tasks: add, change, move, remove.
    engine.call("worksheet.update_task", json!({"id": id, "task": {"type": "ordering", "prompt": "Sortiere", "items": ["1/4", "1/2", "3/4"]}})).unwrap();
    engine.call("worksheet.update_task", json!({"id": id, "index": 0, "task": {"type": "true_false", "prompt": "Neu", "answer": false}})).unwrap();
    let out = engine.call("worksheet.update_task", json!({"id": id, "index": 5, "move_to": 0})).unwrap();
    assert_eq!(out["tasks"], 6);
    engine.call("worksheet.update_task", json!({"id": id, "index": 1, "remove": true})).unwrap();
    let text = engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string();
    let (ws, problems) = aiscraft_core::worksheet::parse_lenient(&text).unwrap();
    assert!(problems.is_empty(), "{problems:?}");
    assert_eq!(ws.tasks.len(), 5);
    assert_eq!(ws.tasks[0].body.type_name(), "ordering");
    assert!(engine.call("worksheet.update_task", json!({"id": id, "index": 99, "remove": true})).is_err());
    assert!(engine.call("worksheet.update_task", json!({"id": id, "task": {"type": "quatsch"}})).is_err());

    // Export: PDF sheet and solutions, Word.
    let dir = tmp_dir("ws");
    let pdf = dir.join("a.pdf");
    engine.call("worksheet.export", json!({"id": id, "format": "pdf", "path": pdf.display().to_string()})).unwrap();
    let bytes = std::fs::read(&pdf).unwrap();
    // The PDF embeds its font; its text is read the way a PDF reader copies it.
    let a = crate::attach::pdf_text::text(&bytes).unwrap();
    assert!(bytes.starts_with(b"%PDF") && a.contains("Sortiere"), "{a}");
    assert!(!a.contains("Kuerzen mit 2"), "no solutions on the sheet");
    let sol = engine.call("worksheet.export", json!({"id": id, "format": "pdf", "variant": "loesung"})).unwrap();
    use base64::Engine as _;
    let sol = crate::attach::pdf_text::text(&base64::engine::general_purpose::STANDARD.decode(sol["base64"].as_str().unwrap()).unwrap()).unwrap();
    assert!(sol.contains("Kuerzen mit 2"), "solutions on the solution sheet");
    let docx = dir.join("a.docx");
    engine.call("worksheet.export", json!({"id": id, "format": "docx", "path": docx.display().to_string()})).unwrap();
    assert!(std::fs::read(&docx).unwrap().starts_with(b"PK"));
    assert!(engine.call("worksheet.export", json!({"id": id, "format": "html"})).is_err(), "no interactive HTML export for worksheets");
    let via_artifact = engine.call("artifact.export", json!({"id": id, "format": "json"})).unwrap();
    assert!(via_artifact["text"].as_str().unwrap().contains("aiscraft-worksheet"));
    let _ = std::fs::remove_dir_all(dir);
    assert_eq!(engine.call("worksheet.print", json!({"id": id})).unwrap_err().kind, aiscraft_core::ErrorKind::Unsupported);

    // Revise through the model: a new version.
    engine.call("artifact.revise", json!({"id": id, "instruction": "leichter"})).unwrap();
    assert!(engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().contains("Bruchrechnung leicht"));

    // From a document, through a model turn.
    let doc = engine.call("artifact.create", json!({"kind": "document", "content": "# Brüche\n\n1. Was ist größer, 1/2 oder 1/3?"})).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let out = engine.call("worksheet.from_document", json!({"id": doc})).unwrap();
    assert_eq!(out["tasks"], 5);
    assert!(engine.call("worksheet.from_document", json!({"id": id})).is_err(), "only documents");
}

/// Broken JSON from a model: reported, repaired once by the model, never a crash.
#[test]
fn worksheet_blocks_are_parsed_leniently_and_repaired() {
    let engine = routed_engine();
    // Hostile but readable: aliases, unknown fields, one broken task.
    let src = "```aiscraft-worksheet\n{\"titel\":\"Test\",\"aufgaben\":[{\"typ\":\"true_false\",\"frage\":\"Ja?\",\"answer\":\"ja\",\"x\":[1,2]},{\"type\":\"warp\"}]}\n```";
    let out = engine.call("worksheet.create", json!({"content": src})).unwrap();
    assert_eq!(out["tasks"], 1);
    assert!(out["problems"][0].as_str().unwrap().contains("unbekannten Typ"));
    // Not JSON at all: without repair an error, with repair the model fixes it.
    assert!(engine.call("worksheet.create", json!({"content": "{\"tasks\": [ kaputt"})).is_err());
    let out = engine.call("worksheet.create", json!({"content": "{\"tasks\": [ kaputt", "repair": true})).unwrap();
    assert_eq!(out["tasks"], 5);
    // As a tool argument object, and through artifact.create.
    let out = engine.call("worksheet.create", json!({"worksheet": sheet_json()})).unwrap();
    assert_eq!(out["tasks"], 5);
    assert!(engine.call("artifact.create", json!({"kind": "worksheet", "content": sheet_json().to_string()})).is_ok());
    assert!(engine.call("artifact.create", json!({"kind": "app", "content": APP_V2})).is_ok());
    for bad in [json!(null), json!("x"), json!({"content": "ä".repeat(600_000)}), json!({"worksheet": [1, 2]}), json!({"content": "[]"})] {
        assert!(engine.call("worksheet.create", bad).is_err());
    }
}

/// Sorting into groups, hints one after the other, option feedback and word lists through the
/// commands: validated, stored, checked and printed.
#[test]
fn worksheet_groups_hints_feedback_and_word_bank() {
    let engine = routed_engine();
    let sheet = json!({"title": "Tiere", "tasks": [
        {"id": "g", "type": "categorize", "prompt": "Sortiere die Tiere", "points": 4,
         "categories": [{"name": "Saeugetiere", "items": ["Wal", "Fledermaus"]}, {"name": "Fische", "items": ["Hai", "Forelle"]}]},
        {"id": "c", "type": "cloze", "prompt": "Ergaenze", "text": "Der Wal ist ein [[Saeugetier]].", "word_bank": true, "distractors": ["Fisch"],
         "hints": ["Wie atmet er?", "Er hat Lungen."]},
        {"id": "m", "type": "choice", "prompt": "Wer atmet mit Lungen?", "options": [{"text": "Wal", "correct": true}, {"text": "Hai", "feedback": "Haie haben Kiemen"}]}
    ]});
    let v = engine.call("worksheet.validate", json!({"content": sheet.to_string()})).unwrap();
    assert_eq!(v["ok"], true, "{v}");
    let id = engine.call("worksheet.create", json!({"worksheet": sheet})).unwrap()["id"].as_str().unwrap().to_string();
    // Group answers as indices or names; half right gives half the points.
    let r =
        engine.call("worksheet.check", json!({"id": id, "answers": {"g": ["Saeugetiere", 0, "Saeugetiere", null], "c": ["saeugetier"], "m": [0]}})).unwrap();
    assert_eq!(r["results"][0]["points"], 2.0, "{r}");
    assert_eq!(r["results"][0]["parts"], json!([true, true, false, false]));
    assert_eq!(r["results"][1]["correct"], true);
    assert_eq!(r["points"], 4.0);
    // Stored with the new fields.
    let text = engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string();
    assert!(text.contains("\"categorize\"") && text.contains("\"hints\"") && text.contains("Haie haben Kiemen") && text.contains("\"word_bank\": true"));
    // Printed: word list and groups on the sheet, filled groups and option feedback on the solutions.
    use base64::Engine as _;
    let pdf = |variant: &str| {
        let out = engine.call("worksheet.export", json!({"id": id, "format": "pdf", "variant": variant})).unwrap();
        crate::attach::pdf_text::text(&base64::engine::general_purpose::STANDARD.decode(out["base64"].as_str().unwrap()).unwrap()).unwrap()
    };
    let (a, l) = (pdf("arbeitsblatt"), pdf("loesung"));
    assert!(a.contains("Saeugetiere") && a.contains("Fisch") && a.contains("Wie atmet er?") && !a.contains("Er hat Lungen"));
    assert!(l.contains("Haie haben Kiemen") && l.contains("Er hat Lungen"));
    assert!(!a.contains("Haie haben Kiemen"));
}

// ---- H5P (#59) -------------------------------------------------------------------------------

/// Reads a package the way an LMS would start to: the zip, `h5p.json` and `content.json`.
fn unzip_h5p(bytes: &[u8]) -> (Value, Value, Vec<String>) {
    let mut zip = craft_zip::Archive::open(bytes, craft_zip::Limits { max_entries: 1000, max_total_bytes: 50 << 20 }).unwrap();
    assert!(!zip.has_duplicate_names());
    let names: Vec<String> = zip.names().map(|n| n.to_string()).collect();
    let meta: Value = serde_json::from_slice(&zip.read("h5p.json", 1 << 20).unwrap().unwrap()).unwrap();
    let content: Value = serde_json::from_slice(&zip.read("content/content.json", 4 << 20).unwrap().unwrap()).unwrap();
    // What H5P's validator demands of h5p.json.
    let title = meta["title"].as_str().unwrap();
    assert!(!title.is_empty() && title.chars().count() <= 255);
    assert!(meta["language"].as_str().unwrap().chars().all(|c| c.is_ascii_alphabetic() || c == '-'));
    let main = meta["mainLibrary"].as_str().unwrap();
    let deps = meta["preloadedDependencies"].as_array().unwrap();
    assert!(deps.iter().any(|d| d["machineName"] == main), "the main library is a dependency");
    for d in deps {
        assert!(d["machineName"].as_str().unwrap().starts_with("H5P.") || d["machineName"].as_str().unwrap() == "FontAwesome");
        assert!(d["majorVersion"].as_u64().is_some() || d["majorVersion"].as_str().is_some());
    }
    assert!(meta["embedTypes"].as_array().unwrap().iter().all(|e| e == "iframe" || e == "div"));
    // Every sub-content's library is listed.
    for q in content["questions"].as_array().into_iter().flatten() {
        let lib = q["library"].as_str().unwrap();
        let (name, ver) = lib.split_once(' ').unwrap();
        let (major, minor) = ver.split_once('.').unwrap();
        assert!(
            deps.iter().any(|d| d["machineName"] == name
                && d["majorVersion"].to_string().trim_matches('"') == major
                && d["minorVersion"].to_string().trim_matches('"') == minor),
            "{lib} is in preloadedDependencies"
        );
        assert_eq!(q["subContentId"].as_str().unwrap().len(), 36);
    }
    (meta, content, names)
}

fn decode(v: &Value) -> Vec<u8> {
    use base64::Engine as _;
    base64::engine::general_purpose::STANDARD.decode(v["base64"].as_str().unwrap()).unwrap()
}

/// H5P without tools: requested as a block, validated, edited as a task list, saved as a
/// package that has what an LMS needs, revised by the model.
#[test]
fn h5p_from_a_block_edited_and_saved() {
    let engine = routed_engine();
    engine.call("settings.set", json!({"key": "tools", "value": false})).unwrap();
    let out = engine.call("h5p.request", json!({"topic": "Igel", "grade": "3"})).unwrap();
    assert_eq!(out["created"], true, "{out}");
    let id = out["id"].as_str().unwrap().to_string();
    let a = engine.state().artifacts.iter().find(|a| a.id == id).unwrap().clone();
    assert_eq!((a.kind, a.title.as_str()), (aiscraft_core::ArtifactKind::H5p, "Igel"));
    assert!(engine.state().messages[0].content.contains("```aiscraft-h5p"));

    let v = engine.call("h5p.validate", json!({"content": h5p_json().to_string()})).unwrap();
    assert_eq!((v["ok"].clone(), v["tasks"].clone()), (json!(true), json!(4)), "{v}");
    let v = engine.call("h5p.validate", json!({"content": "{\"tasks\": [{\"type\": \"matching\", \"pairs\": []}]}"})).unwrap();
    assert_eq!(v["ok"], false);

    // Saved: a QuestionSet with the four content types.
    let dir = tmp_dir("h5p");
    let path = dir.join("igel.h5p");
    let saved = engine.call("h5p.export", json!({"id": id, "path": path.display().to_string()})).unwrap();
    assert_eq!(saved["path"], path.display().to_string());
    let (meta, content, names) = unzip_h5p(&std::fs::read(&path).unwrap());
    assert_eq!(names, vec!["h5p.json", "content/content.json"]);
    assert_eq!(meta["mainLibrary"], "H5P.QuestionSet");
    assert_eq!(meta["title"], "Igel");
    assert_eq!(content["introPage"]["introduction"], "<p>Teste dein Wissen.</p>");
    let libs: Vec<&str> = content["questions"].as_array().unwrap().iter().map(|q| q["library"].as_str().unwrap()).collect();
    assert_eq!(libs, vec!["H5P.MultiChoice 1.16", "H5P.TrueFalse 1.8", "H5P.Blanks 1.14", "H5P.DragText 1.10"]);
    assert_eq!(content["questions"][2]["params"]["questions"][0], "<p>Der Igel hat *Stacheln*.</p>");
    assert_eq!(content["questions"][3]["params"]["textField"], "Igel sind *nachtaktiv*.");
    // The same through artifact.export, and the editable JSON.
    let again = decode(&engine.call("artifact.export", json!({"id": id, "format": "h5p"})).unwrap());
    assert_eq!(again, std::fs::read(&path).unwrap(), "deterministic packages");
    let as_json = engine.call("artifact.export", json!({"id": id, "format": "json"})).unwrap();
    assert!(as_json["text"].as_str().unwrap().contains("aiscraft-h5p"));
    assert!(engine.call("artifact.export", json!({"id": id, "format": "pdf"})).is_err());

    // Task list: add, change, move, remove; types H5P has not are refused.
    engine.call("h5p.update_task", json!({"id": id, "task": {"type": "true_false", "prompt": "Igel sind Säugetiere.", "answer": true}})).unwrap();
    engine.call("h5p.update_task", json!({"id": id, "index": 1, "task": {"type": "true_false", "prompt": "Igel können fliegen.", "answer": false}})).unwrap();
    let out = engine.call("h5p.update_task", json!({"id": id, "index": 4, "move_to": 0})).unwrap();
    assert_eq!(out["tasks"], 5);
    engine.call("h5p.update_task", json!({"id": id, "index": 2, "remove": true})).unwrap();
    let e = engine.call("h5p.update_task", json!({"id": id, "task": {"type": "ordering", "prompt": "x", "items": ["a", "b"]}})).unwrap_err();
    assert!(e.message.contains("ordering"), "{}", e.message);
    assert!(engine.call("h5p.update_task", json!({"id": id, "index": 99, "remove": true})).is_err());
    let text = engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string();
    let (h, _) = aiscraft_core::h5p::parse_stored(&text).unwrap();
    assert_eq!(h.tasks.len(), 4);
    assert_eq!(h.tasks[0].prompt, "Igel sind Säugetiere.");
    assert!(!h.tasks.iter().any(|t| t.prompt == "Igel halten Winterschlaf."));
    let (_, content, _) = unzip_h5p(&decode(&engine.call("h5p.export", json!({"id": id})).unwrap()));
    assert_eq!(content["questions"].as_array().unwrap().len(), 4);

    // Revised by the model: a new version.
    engine.call("artifact.revise", json!({"id": id, "instruction": "leichter"})).unwrap();
    assert!(engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().contains("Igel leicht"));
    // From an answer into the open artifact, and as a new one through artifact.create.
    let mid = engine.state().messages.iter().find(|m| m.role == aiscraft_core::Role::Assistant && m.content.contains("```aiscraft-h5p")).unwrap().id.clone();
    let out = engine.call("h5p.create", json!({"from_message": mid, "id": id})).unwrap();
    assert_eq!(out["id"], id);
    assert!(engine.call("artifact.create", json!({"kind": "h5p", "content": h5p_json().to_string()})).is_ok());
    for bad in
        [json!({}), json!({"content": "kein json"}), json!({"h5p": {"tasks": [{"type": "free_text", "prompt": "x"}]}}), json!({"content": "{}", "id": "nope"})]
    {
        assert!(engine.call("h5p.create", bad.clone()).is_err(), "{bad}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// With tools, the model calls h5p_create; h5p_update keeps the artifact.
#[test]
fn h5p_with_tools() {
    let engine = routed_engine();
    let out = engine.call("h5p.request", json!({"topic": "Igel", "count": 4})).unwrap();
    assert_eq!(out["created"], true, "{out}");
    let s = engine.state();
    assert!(s.messages.iter().any(|m| m.tool_calls.iter().any(|t| t.name == "h5p_create")));
    let id = s.artifacts.iter().find(|a| a.kind == aiscraft_core::ArtifactKind::H5p).unwrap().id.clone();
    let mut h = h5p_json();
    h["title"] = json!("Igel neu");
    let r = crate::learn::run_tool(engine.ctx(), "h5p_update", &json!({"id": id, "h5p": h})).unwrap().unwrap();
    assert!(r.contains("aktualisiert"));
    assert!(engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().contains("Igel neu"));
    assert!(crate::learn::run_tool(engine.ctx(), "h5p_update", &json!({"id": "nope", "h5p": h})).unwrap().is_err());
    assert!(crate::learn::run_tool(engine.ctx(), "h5p_create", &json!({"h5p": "{\"tasks\": []}"})).unwrap().is_err());
}

fn package(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = craft_zip::Writer::new();
    for (n, d) in entries {
        w.add(n, d, craft_zip::Compression::Deflated).unwrap();
    }
    w.finish().unwrap()
}

/// Opening `.h5p` files: a quiz of known types becomes editable and keeps its pictures and
/// library versions; unchanged it saves byte for byte; other content types are kept and saved
/// unchanged; hostile files are refused. The package lives in the attachments folder.
#[test]
fn h5p_files_open_edit_and_save_back() {
    let engine = routed_engine();
    let dir = tmp_dir("h5p-open");
    let meta = json!({"title": "Vom LMS", "language": "de", "mainLibrary": "H5P.QuestionSet", "embedTypes": ["iframe"], "license": "CC BY",
        "authors": [{"name": "Frau K.", "role": "Author"}],
        "preloadedDependencies": [{"machineName": "H5P.QuestionSet", "majorVersion": "1", "minorVersion": "17"}, {"machineName": "H5P.MultiChoice", "majorVersion": "1", "minorVersion": "14"}, {"machineName": "FontAwesome", "majorVersion": "4", "minorVersion": "5"}]});
    let content = json!({"introPage": {"showIntroPage": true, "introduction": "<p>Los &amp; viel Gl&uuml;ck</p>"}, "questions": [
        {"library": "H5P.MultiChoice 1.14", "params": {"media": {"type": {"library": "H5P.Image 1.1", "params": {"file": {"path": "images/igel.png"}}}}, "question": "<p>Was frisst der Igel?</p>", "answers": [{"text": "<div>Insekten</div>", "correct": true, "tipsAndFeedback": {"chosenFeedback": "<p>Ja!</p>"}}, {"text": "<div>Gras</div>", "correct": false}]}, "subContentId": "x"}
    ]});
    let bytes = package(&[
        ("h5p.json", meta.to_string().as_bytes()),
        ("content/content.json", content.to_string().as_bytes()),
        ("content/images/igel.png", b"\x89PNG bild"),
        ("H5P.MultiChoice-1.14/library.json", b"{}"),
        ("H5P.MultiChoice-1.14/js/multichoice.js", b"/* code */"),
    ]);
    let file = dir.join("vom-lms.h5p");
    std::fs::write(&file, &bytes).unwrap();
    let out = engine.call("h5p.open", json!({"path": file.display().to_string()})).unwrap();
    assert_eq!((out["editable"].clone(), out["tasks"].clone(), out["main_library"].clone()), (json!(true), json!(1), json!("H5P.QuestionSet 1.17")), "{out}");
    let id = out["id"].as_str().unwrap().to_string();
    let a = engine.state().artifacts.iter().find(|a| a.id == id).unwrap().clone();
    assert_eq!((a.kind, a.title.as_str()), (aiscraft_core::ArtifactKind::H5p, "Vom LMS"));
    let text = engine.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string();
    let (h, _) = aiscraft_core::h5p::parse_stored(&text).unwrap();
    assert_eq!(h.intro, "Los & viel Glück");
    assert_eq!(h.tasks[0].prompt, "Was frisst der Igel?");
    let pkg = h.package.clone().unwrap();
    assert!(pkg.notes.iter().any(|n| n.contains("Bilder")), "{:?}", pkg.notes);
    // The bytes are in the attachments folder, not in the database.
    assert!(engine.ctx().0.attachments_dir.join(&pkg.file).is_file());
    assert!(!text.contains("PNG"));

    // Unchanged: saved byte for byte.
    assert_eq!(decode(&engine.call("h5p.export", json!({"id": id})).unwrap()), bytes);
    // Edited: rebuilt, pictures and libraries kept, the package's versions and fields kept.
    engine.call("h5p.update_task", json!({"id": id, "task": {"type": "choice", "prompt": "Wann schläft der Igel?", "options": [{"text": "Im Winter", "correct": true}, {"text": "Im Sommer"}]}})).unwrap();
    let (meta2, content2, names) = unzip_h5p(&decode(&engine.call("h5p.export", json!({"id": id})).unwrap()));
    assert!(names.contains(&"content/images/igel.png".to_string()) && names.contains(&"H5P.MultiChoice-1.14/js/multichoice.js".to_string()), "{names:?}");
    assert_eq!(content2["questions"].as_array().unwrap().len(), 2);
    assert_eq!(content2["questions"][1]["library"], "H5P.MultiChoice 1.14");
    assert_eq!(meta2["authors"][0]["name"], "Frau K.");
    assert_eq!(meta2["license"], "CC BY");
    assert_eq!(meta2["preloadedDependencies"][0]["minorVersion"], 17);

    // Another content type: shown, kept, saved unchanged, not editable.
    let video = package(&[
        ("h5p.json", br#"{"title":"Film","mainLibrary":"H5P.InteractiveVideo","preloadedDependencies":[{"machineName":"H5P.InteractiveVideo","majorVersion":1,"minorVersion":26}]}"#),
        ("content/content.json", br#"{"interactiveVideo":{}}"#),
        ("content/videos/film.mp4", b"mp4"),
    ]);
    let vfile = dir.join("film.h5p");
    std::fs::write(&vfile, &video).unwrap();
    let out = engine.call("h5p.open", json!({"path": vfile.display().to_string()})).unwrap();
    assert_eq!((out["editable"].clone(), out["main_library"].clone()), (json!(false), json!("H5P.InteractiveVideo 1.26")));
    let vid = out["id"].as_str().unwrap().to_string();
    assert_eq!(decode(&engine.call("h5p.export", json!({"id": vid})).unwrap()), video);
    assert_eq!(decode(&engine.call("artifact.export", json!({"id": vid})).unwrap()), video);
    assert_eq!(
        engine.call("h5p.update_task", json!({"id": vid, "task": {"type": "true_false", "prompt": "x", "answer": true}})).unwrap_err().kind,
        aiscraft_core::ErrorKind::Unsupported
    );
    assert!(engine.call("artifact.revise", json!({"id": vid, "instruction": "x"})).is_err());
    assert!(engine.call("h5p.create", json!({"id": vid, "content": h5p_json().to_string()})).is_err());

    // Hostile files.
    let evil = dir.join("evil.h5p");
    for entries in [
        vec![("h5p.json", meta.to_string().into_bytes()), ("content/content.json", content.to_string().into_bytes()), ("../../.bashrc", b"x".to_vec())],
        vec![("h5p.json", meta.to_string().into_bytes()), ("content/content.json", content.to_string().into_bytes()), ("content/x.exe", b"MZ".to_vec())],
        vec![("content/content.json", content.to_string().into_bytes())],
    ] {
        let refs: Vec<(&str, &[u8])> = entries.iter().map(|(n, d)| (*n, d.as_slice())).collect();
        std::fs::write(&evil, package(&refs)).unwrap();
        assert_eq!(engine.call("h5p.open", json!({"path": evil.display().to_string()})).unwrap_err().kind, aiscraft_core::ErrorKind::Invalid);
    }
    std::fs::write(&evil, b"kein zip").unwrap();
    assert!(engine.call("h5p.open", json!({"path": evil.display().to_string()})).is_err());
    assert!(engine.call("h5p.open", json!({"path": dir.join("gibt-es-nicht.h5p").display().to_string()})).is_err());
    assert!(engine.call("h5p.open", json!({"path": dir.display().to_string()})).is_err());
    // A stored package that vanished: a message, no crash.
    std::fs::remove_file(engine.ctx().0.attachments_dir.join(&pkg.file)).unwrap();
    assert_eq!(engine.call("h5p.export", json!({"id": id})).unwrap_err().kind, aiscraft_core::ErrorKind::NotFound);
    let _ = std::fs::remove_dir_all(dir);
}

// ---- H5P player (#62) ------------------------------------------------------------------------

/// A player bundle as `packaging/h5p-player/build.sh` makes it (without the real code).
fn player_bundle(extra: &[(&str, &[u8])]) -> Vec<u8> {
    let manifest =
        json!({"name": "aiscraft-h5p-player", "version": 1, "h5p_standalone": "3.8.2", "libraries": ["H5P.QuestionSet 1.20.31", "FontAwesome 4.5.6"]});
    let mut entries: Vec<(&str, Vec<u8>)> = vec![
        ("manifest.json", manifest.to_string().into_bytes()),
        ("player/main.bundle.js", b"/* h5p-standalone */".to_vec()),
        ("player/frame.bundle.js", b"/* frame */".to_vec()),
        ("player/styles/h5p.css", b"body{}".to_vec()),
        ("libraries/H5P.QuestionSet-1.20/library.json", b"{}".to_vec()),
        ("LICENSES/GPL-3.0.txt", b"GNU GENERAL PUBLIC LICENSE".to_vec()),
    ];
    entries.extend(extra.iter().map(|(n, d)| (*n, d.to_vec())));
    let refs: Vec<(&str, &[u8])> = entries.iter().map(|(n, d)| (*n, d.as_slice())).collect();
    package(&refs)
}

/// The optional H5P player: downloaded only with a yes, checked against the release's
/// SHA256SUMS.txt (and a pinned hash), unpacked as hostile input, shown in the status, removed;
/// „Im Player ansehen“ writes the content for the preview and opens no window in tests.
#[test]
fn h5p_player_install_check_play_and_remove() {
    use aiscraft_core::ErrorKind;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    // What the scripted release serves: (SHA256SUMS.txt, zip).
    let served = std::sync::Arc::new(std::sync::Mutex::new((String::new(), Vec::<u8>::new())));
    let s2 = served.clone();
    let (url, seen) = crate::know_tests::scripted(&engine, move |line, _| {
        let (sums, zip) = s2.lock().unwrap().clone();
        if line.contains("/SHA256SUMS.txt") {
            ("text/plain".into(), sums.into_bytes())
        } else if line.contains("/aiscraft-h5p-player-1.zip") {
            ("application/zip".into(), zip)
        } else {
            ("text/plain".into(), Vec::new())
        }
    });
    let serve =
        |zip: &[u8], hash: &str| *served.lock().unwrap() = (format!("{hash}  aiscraft-h5p-player-1.zip\n{}  anderes.zip\n", "0".repeat(64)), zip.to_vec());
    let good = player_bundle(&[]);
    let good_hash = crate::learn::h5p_player::sha256_hex(&good);

    // Engines in memory download nothing until a test hands them a local server.
    assert_eq!(engine.call("h5p.player_install", json!({"yes": true})).unwrap_err().kind, ErrorKind::Unsupported);
    assert!(engine.set_h5p_player_source("https://example.org/x", None).is_err(), "only local servers");
    engine.set_h5p_player_source(&url, None).unwrap();
    let st = engine.call("h5p.player_status", json!({})).unwrap();
    assert_eq!((st["installed"].clone(), st["can_download"].clone(), st["preview"].clone()), (json!(false), json!(true), json!(false)), "{st}");
    assert!(st["license"].as_str().unwrap().contains("GPL-3.0") && st["source"].as_str().unwrap().contains("h5p-player-v1"));

    // H5P content to look at; without the player „Im Player ansehen“ says how to get it.
    let id = engine.call("h5p.create", json!({"content": h5p_json().to_string()})).unwrap()["id"].as_str().unwrap().to_string();
    let e = engine.call("h5p.play", json!({"id": id})).unwrap_err();
    assert!(e.kind == ErrorKind::NotFound && e.message.contains("H5P-Player laden"), "{}", e.message);

    // No yes, no download.
    serve(&good, &good_hash);
    for p in [json!({}), json!({"yes": false}), json!({"yes": "ja"})] {
        let e = engine.call("h5p.player_install", p).unwrap_err();
        assert!(e.kind == ErrorKind::Refused && e.message.contains("GPL-3.0") && e.message.contains("MB"), "{}", e.message);
    }
    assert!(seen.lock().unwrap().is_empty(), "nothing was requested without a yes");

    // A wrong checksum: refused, nothing installed.
    serve(&good, &"a".repeat(64));
    let e = engine.call("h5p.player_install", json!({"yes": true})).unwrap_err();
    assert!(e.kind == ErrorKind::Refused && e.message.contains("Prüfsumme"), "{}", e.message);
    assert_eq!(engine.call("h5p.player_status", json!({})).unwrap()["installed"], false);
    assert!(!engine.state().h5p_player.installing);
    // A sums file that does not name the bundle.
    *served.lock().unwrap() = (format!("{good_hash}  etwas-anderes.zip\n"), good.clone());
    assert_eq!(engine.call("h5p.player_install", json!({"yes": true})).unwrap_err().kind, ErrorKind::Protocol);
    // A hash pinned in code that differs from the published one: refused before the zip loads.
    engine.set_h5p_player_source(&url, Some(&"b".repeat(64))).unwrap();
    serve(&good, &good_hash);
    seen.lock().unwrap().clear();
    assert_eq!(engine.call("h5p.player_install", json!({"yes": true})).unwrap_err().kind, ErrorKind::Refused);
    assert!(seen.lock().unwrap().iter().all(|s| !s.line.contains(".zip")), "the zip was not loaded");

    // The right checksum (and the matching pin): installed.
    engine.set_h5p_player_source(&url, Some(&good_hash.to_uppercase())).unwrap();
    let out = engine.call("h5p.player_install", json!({"yes": true})).unwrap();
    assert_eq!((out["installed"].clone(), out["sha256"].clone()), (json!(true), json!(good_hash)), "{out}");
    let st = engine.call("h5p.player_status", json!({})).unwrap();
    assert_eq!((st["installed"].clone(), st["version"].clone(), st["libraries"].clone()), (json!(true), json!(1), json!(2)), "{st}");
    assert_eq!(st["bytes"], good.len());
    let dir = std::path::PathBuf::from(st["path"].as_str().unwrap());
    assert!(dir.join("player/main.bundle.js").is_file() && dir.join("LICENSES/GPL-3.0.txt").is_file());

    // A bundle with a file that does not belong, and one without the player: refused, the
    // installed one stays.
    engine.set_h5p_player_source(&url, None).unwrap();
    for bad in [player_bundle(&[("player/run.exe", b"MZ")]), package(&[("manifest.json", b"{\"name\":\"aiscraft-h5p-player\",\"version\":1}")])] {
        serve(&bad, &crate::learn::h5p_player::sha256_hex(&bad));
        assert_eq!(engine.call("h5p.player_install", json!({"yes": true})).unwrap_err().kind, ErrorKind::Invalid);
        assert!(dir.join("player/main.bundle.js").is_file());
    }
    assert!(engine.state().h5p_player.installed);

    // „Im Player ansehen“: the content is written for the preview; tests open no window.
    let e = engine.call("h5p.play", json!({"id": id})).unwrap_err();
    assert_eq!(e.kind, ErrorKind::Unsupported, "{}", e.message);
    let content = crate::learn::h5p_player::content_dir(engine.ctx(), &id);
    let meta: Value = serde_json::from_slice(&std::fs::read(content.join("h5p.json")).unwrap()).unwrap();
    assert_eq!(meta["mainLibrary"], "H5P.QuestionSet");
    assert!(content.join("content/content.json").is_file());
    assert!(engine.call("h5p.play", json!({"id": "nope"})).is_err());
    // An imported package brings its libraries along, under libraries/.
    let pkg = package(&[
        ("h5p.json", br#"{"title":"Mit Bild","mainLibrary":"H5P.TrueFalse","preloadedDependencies":[{"machineName":"H5P.TrueFalse","majorVersion":1,"minorVersion":8}]}"#),
        ("content/content.json", br#"{"question":"<p>Ja?</p>","correct":"true"}"#),
        ("content/images/a.png", b"\x89PNG"),
        ("H5P.TrueFalse-1.8/library.json", b"{}"),
    ]);
    assert_eq!(crate::learn::h5p_player::unpack_content(&pkg, &content).unwrap(), 4);
    assert!(content.join("content/images/a.png").is_file() && content.join("libraries/H5P.TrueFalse-1.8/library.json").is_file());
    assert!(crate::learn::h5p_player::unpack_content(&package(&[("h5p.json", b"{}")]), &content).is_err());

    // Removed; removing again says so.
    assert_eq!(engine.call("h5p.player_remove", json!({})).unwrap()["removed"], true);
    assert!(!dir.exists());
    assert_eq!(engine.call("h5p.player_status", json!({})).unwrap()["installed"], false);
    assert_eq!(engine.call("h5p.player_remove", json!({})).unwrap()["removed"], false);
    let _ = std::fs::remove_dir_all(content);
}

/// A bundle built by `packaging/h5p-player/build.sh` installs: run with
/// `AISCRAFT_H5P_BUNDLE=dist/h5p-player cargo test -p aiscraft-engine -- --ignored real_h5p_player_bundle`
/// (the folder with the zip and SHA256SUMS.txt; served from a local server, no network).
#[test]
#[ignore]
fn real_h5p_player_bundle_installs() {
    let dir = std::path::PathBuf::from(std::env::var("AISCRAFT_H5P_BUNDLE").expect("AISCRAFT_H5P_BUNDLE: Ordner mit dem gebauten H5P-Player"));
    let zip = std::fs::read(dir.join(crate::learn::h5p_player::ASSET)).unwrap();
    let sums = std::fs::read_to_string(dir.join("SHA256SUMS.txt")).unwrap();
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let (url, _) = crate::know_tests::scripted(&engine, move |line, _| {
        if line.contains("/SHA256SUMS.txt") { ("text/plain".into(), sums.clone().into_bytes()) } else { ("application/zip".into(), zip.clone()) }
    });
    engine.set_h5p_player_source(&url, None).unwrap();
    let out = engine.call("h5p.player_install", json!({"yes": true})).unwrap();
    assert_eq!(out["installed"], true, "{out}");
    let st = engine.call("h5p.player_status", json!({})).unwrap();
    assert!(st["libraries"].as_u64().unwrap() >= 5, "{st}");
    let installed = std::path::PathBuf::from(st["path"].as_str().unwrap());
    for lib in ["H5P.QuestionSet-1.20", "H5P.MultiChoice-1.16", "H5P.TrueFalse-1.8", "H5P.Blanks-1.14", "H5P.DragText-1.10"] {
        assert!(installed.join("libraries").join(lib).join("library.json").is_file(), "{lib}");
    }
    engine.call("h5p.player_remove", json!({})).unwrap();
}

/// The published player (release h5p-player-v1) with the pinned checksum, into
/// `AISCRAFT_H5P_DOWNLOAD_DIR` (about 3 MB; only by hand:
/// `AISCRAFT_H5P_DOWNLOAD_DIR=<leerer Ordner> cargo test -p aiscraft-engine -- --ignored real_published`).
#[test]
#[ignore]
fn real_published_h5p_player_installs() {
    let dir = std::path::PathBuf::from(std::env::var("AISCRAFT_H5P_DOWNLOAD_DIR").unwrap());
    let engine = Engine::open(Options { data_dir: Some(dir), secrets: Some(crate::Secrets::memory()) }).unwrap();
    // Test builds never download on their own; this test asks for the real release.
    *engine.ctx().0.h5p_player_source.lock().unwrap() = Some(crate::learn::h5p_player::Source::github());
    let out = engine.call("h5p.player_install", json!({"yes": true})).unwrap();
    assert_eq!(out["installed"], true, "{out}");
    let st = engine.call("h5p.player_status", json!({})).unwrap();
    assert!(st["libraries"].as_u64().unwrap() >= 5, "{st}");
    assert_eq!(st["pinned"], true, "{st}");
}
