//! Chat features after Claude's apps, driven headless (no window, no focus): thinking (#30),
//! answer styles (#31), temporary chats (#34), citations (#39), finding in the chat (#41).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use aiscraft_engine::{Engine, Options};
use aiscraft_ui::AisCraftApp;
use aiscraft_ui::theme::OmarchyTheme;
use common::{click_until, settled, step_until};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::{Value, json};

fn harness(engine: &Engine) -> egui_kittest::Harness<'static, AisCraftApp> {
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, None, OmarchyTheme::none()));
    h.run_steps(4);
    if let Some(later) = h.query_by_label("Später") {
        later.click();
        h.run_steps(4);
    } else if let Some(done) = h.query_by_label("Fertig") {
        done.click();
        h.run_steps(4);
    }
    h
}

/// A local OpenAI-compatible server streaming the chunks `answer` makes from the request.
fn backend(engine: &Engine, answer: fn(&str) -> Vec<Value>) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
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
                        let body = r#"{"data":[{"id":"m"},{"id":"claude-opus-5-5"}]}"#;
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    for c in answer(&req) {
                        let _ = sock.write_all(format!("data: {c}\n\n").as_bytes()).await;
                    }
                    let _ = sock.write_all(b"data: [DONE]\n\n").await;
                });
            }
        });
        format!("http://{addr}/v1")
    })
}

fn engine_with(answer: fn(&str) -> Vec<Value>) -> Engine {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let url = backend(&engine, answer);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine
}

/// #30: the thinking sits folded above the answer as „Nachgedacht“ and opens with a click.
#[test]
fn thinking_is_folded_above_the_answer() {
    fn thinks(_: &str) -> Vec<Value> {
        vec![
            json!({"choices":[{"delta":{"reasoning_content":"Erst die Einheiten prüfen."}}]}),
            json!({"choices":[{"delta":{"content":"Es sind zwölf Meter."}}]}),
        ]
    }
    let engine = engine_with(thinks);
    engine.call("chat.send", json!({"text": "Wie lang?"})).unwrap();
    let mut h = harness(&engine);
    step_until(&mut h, "the answer shows", |h| h.query_by_label_contains("zwölf Meter").is_some());
    assert!(h.query_by_label("Nachgedacht").is_some(), "the thinking has its fold");
    assert!(h.query_by_label_contains("Einheiten prüfen").is_none(), "folded at first");
    click_until(&mut h, "Nachgedacht", "the thinking opens", |h| h.query_by_label_contains("Einheiten prüfen").is_some());
    settled(&mut h, "Nachgedacht");
}

/// #31: the style is chosen in the composer; „Knapp“ reaches the chat.
#[test]
fn style_is_chosen_in_the_composer() {
    let engine = engine_with(|_| vec![json!({"choices":[{"delta":{"content":"Ok."}}]})]);
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let mut h = harness(&engine);
    step_until(&mut h, "the chat shows", |h| h.query_by_label("Stil").is_some());
    click_until(&mut h, "Stil", "the style menu opens", |h| h.query_by_label("Knapp").is_some());
    let e = engine.clone();
    click_until(&mut h, "Knapp", "the style reaches the engine", move |_| e.state().selection.sources.style.as_deref() == Some("concise"));
    step_until(&mut h, "the composer names the style", |h| h.query_by_label("Stil: Knapp").is_some());
}

/// #34: „Temporärer Chat“ on the start page starts one; it is not listed in the sidebar and
/// says that it is not kept.
#[test]
fn temporary_chat_from_the_start_page() {
    let engine = engine_with(|_| vec![json!({"choices":[{"delta":{"content":"Ok."}}]})]);
    let mut h = harness(&engine);
    click_until(&mut h, "Temporärer Chat", "the next chat is temporary", |h| h.query_by_label("Temporär: an").is_some());
    assert!(engine.state().selection.temporary);
    engine.call("chat.send", json!({"text": "Streng geheimer Plan"})).unwrap();
    step_until(&mut h, "the chat shows", |h| h.query_by_label_contains("wird nicht gespeichert").is_some());
    assert!(h.query_all_by_label_contains("Streng geheimer Plan").count() <= 1, "only the message, not a sidebar entry");
}

/// #41: Strg+F opens the search in the chat; Enter jumps to the next hit, Esc closes it.
#[test]
fn ctrl_f_finds_in_the_chat() {
    let engine = engine_with(|_| vec![json!({"choices":[{"delta":{"content":"Der Igel schläft. Igel fressen Käfer."}}]})]);
    engine.call("chat.send", json!({"text": "Erzähl vom Igel"})).unwrap();
    let mut h = harness(&engine);
    step_until(&mut h, "the answer shows", |h| h.query_by_label_contains("fressen Käfer").is_some());
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    step_until(&mut h, "the search field opens", |h| h.query_by_label("Im Chat suchen").is_some());
    h.run_steps(2);
    h.event(egui::Event::Text("igel".into()));
    step_until(&mut h, "three hits", |h| h.query_by_label("1 von 3").is_some());
    h.key_press(egui::Key::Enter);
    step_until(&mut h, "the next hit", |h| h.query_by_label("2 von 3").is_some());
    assert_eq!(engine.state().find.as_ref().map(|f| f.current), Some(1));
    click_until(&mut h, "‹", "back to the first hit", |h| h.query_by_label("1 von 3").is_some());
    h.key_press(egui::Key::Escape);
    step_until(&mut h, "Esc closes the search", |h| h.query_by_label("Im Chat suchen").is_none());
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.find.is_none()));
    assert!(engine.state().current.is_some(), "Esc closed only the search, not the chat");
}

/// #39: under a Claude answer the passages that back it; a click shows the passage marked in
/// the attached file.
#[test]
fn citations_show_under_the_answer_and_open_at_the_passage() {
    fn cites(req: &str) -> Vec<Value> {
        if !req.contains("\"type\":\"document\"") {
            return vec![json!({"type": "message_stop"})];
        }
        vec![
            json!({"type": "content_block_start", "index": 0, "content_block": {"type": "text", "text": ""}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "citations_delta", "citation": {
                "type": "char_location", "cited_text": "Im Winter halten sie Winterschlaf.", "document_index": 0,
                "document_title": "igel.txt", "start_char_index": 23, "end_char_index": 57}}}),
            json!({"type": "content_block_delta", "index": 0, "delta": {"type": "text_delta", "text": "Igel schlafen im Winter."}}),
            json!({"type": "content_block_stop", "index": 0}),
            json!({"type": "message_stop"}),
        ]
    }
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let url = backend(&engine, cites);
    let id = engine
        .call("backend.add", json!({"kind": "anthropic", "base_url": url.trim_end_matches("/v1"), "name": "Claude", "secret": "sk-ant-test"}))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    engine.call("chat.select_model", json!({"backend": id, "model": "claude-opus-5-5"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    let dir = std::env::temp_dir().join(format!("aiscraft-ui-cite-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("igel.txt");
    std::fs::write(&file, "Igel fressen Insekten. Im Winter halten sie Winterschlaf. Sie sind nachtaktiv.").unwrap();
    engine.call("chat.send", json!({"text": "Was machen Igel im Winter?", "files": [file.display().to_string()]})).unwrap();
    let mut h = harness(&engine);
    step_until(&mut h, "the citation shows under the answer", |h| h.query_by_label("Belege:").is_some());
    let e = engine.clone();
    click_until(&mut h, "[1] igel.txt", "the citation opens", move |_| e.state().citation.is_some());
    step_until(&mut h, "the passage shows in its window", |h| {
        h.query_by_label("Beleg").is_some() && h.query_by_label_contains("Igel fressen Insekten. Im Winter halten sie Winterschlaf.").is_some()
    });
    assert_eq!(engine.state().citation.as_ref().map(|c| c.passage.as_str()), Some("Im Winter halten sie Winterschlaf."));
    // The original file can be opened from the window (a text file: no page).
    assert!(h.query_by_label("Datei öffnen").is_some(), "the window offers the original");
    engine.call("message.citation", json!({"close": true})).unwrap();
    step_until(&mut h, "the window closes", |h| h.query_by_label("Beleg").is_none());
    // The [1] marker after the cited sentence in the answer opens the same citation, and no
    // browser is asked to open its address.
    step_until(&mut h, "the marker shows in the answer", |h| h.query_by_label("[1]").is_some());
    let e = engine.clone();
    click_until(&mut h, "[1]", "the marker opens the citation", move |_| e.state().citation.as_ref().is_some_and(|c| c.index == 0));
    let opened = h.output().platform_output.commands.iter().any(|c| matches!(c, egui::OutputCommand::OpenUrl(u) if u.url.starts_with("aiscraft-beleg:")));
    assert!(!opened, "the marker stays in the app");
    let _ = std::fs::remove_dir_all(dir);
}

/// #75: „In eigenem Fenster“ closes the panel; what is typed in the window goes along as context
/// with the next message; closing the window („Zurück ins Panel“) puts the document back. kittest
/// hosts no second native window, so the window's content is drawn as the whole screen
/// (`show_as_window`) and the main window again afterwards.
#[test]
fn a_detached_document_closes_the_panel_and_its_edits_go_along_as_context() {
    fn echo(req: &str) -> Vec<Value> {
        let answer = if req.contains("Satz aus dem Fenster") { "Kontext angekommen." } else { "Ohne Kontext." };
        vec![json!({"choices":[{"delta":{"content": answer}}]})]
    }
    use egui::accesskit::Role;
    use egui_kittest::kittest::By;
    let engine = engine_with(echo);
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let id = engine.call("artifact.create", json!({"kind": "document", "title": "Plan"})).unwrap()["id"].as_str().unwrap().to_string();
    let mut h = harness(&engine);
    step_until(&mut h, "the document in the panel", |h| h.state().panel_layout().artifact.is_some() && h.query_by_label("In eigenem Fenster").is_some());

    // Lifted out: the panel is closed, the chat has the whole width.
    click_until(&mut h, "In eigenem Fenster", "the panel closes", |h| h.state().panel_layout().artifact.is_none());
    assert_eq!(engine.state().detached.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(), [id.as_str()]);
    h.run_steps(6);
    assert!(h.state().panel_layout().artifact.is_none(), "stays closed");
    assert!(h.query_by_label("In eigenem Fenster").is_none(), "no panel toolbar in the main window");

    // The window: same toolbar, typing there saves the document.
    h.state_mut().show_as_window(Some(id.clone()));
    step_until(&mut h, "the window's toolbar", |h| h.query_by_label("Zurück ins Panel").is_some() && h.query_by_label("Im Chat").is_some());
    assert!(h.query_by_label("Exportieren").is_some() && h.query_by_label_contains("Überarbeiten").is_some(), "the same toolbar as the panel");
    let editor = || By::new().role(Role::MultilineTextInput);
    h.get(editor()).click();
    h.run_steps(2);
    h.get(editor()).type_text("Neuer Satz aus dem Fenster.");
    let text = |e: &Engine| e.call("artifact.get", json!({"id": id})).unwrap()["text"].as_str().unwrap_or("").to_string();
    step_until(&mut h, "saved from the window", |_| text(&engine).contains("Satz aus dem Fenster"));
    settled(&mut h, "Im Chat");
    h.get_by_label("Im Chat").click();
    h.run_steps(2);

    // Back in the main window: the composer says it goes along, and the model gets it.
    h.state_mut().show_as_window(None);
    step_until(&mut h, "the hint in the composer", |h| h.query_by_label_contains("Plan geht als Kontext mit").is_some());
    assert!(h.state().panel_layout().artifact.is_none(), "the panel is still closed");
    h.get(editor()).click();
    h.run_steps(2);
    h.get(editor()).type_text("Was steht im Plan?");
    h.key_press(egui::Key::Enter);
    step_until(&mut h, "the answer with the context", |h| h.query_by_label_contains("Kontext angekommen").is_some());

    // „Zurück ins Panel“ in the window: the document is in the panel again, its chat being open.
    h.state_mut().show_as_window(Some(id.clone()));
    click_until(&mut h, "Zurück ins Panel", "taken back", |_| engine.state().detached.is_empty());
    h.state_mut().show_as_window(None);
    step_until(&mut h, "the document back in the panel", |h| h.state().panel_layout().artifact.is_some());
    assert_eq!(engine.state().open_artifact.as_deref(), Some(id.as_str()));
}

/// #150: answer cards. A choice card offers its options as buttons; a click sends the option as
/// the owner's message, and the card stays, answered and read-only. A bad link is plain text.
#[test]
fn a_choice_card_is_answered_with_a_click() {
    fn cards(req: &str) -> Vec<Value> {
        if req.matches("\"role\":\"user\"").count() <= 1 {
            let text = "Zwei Wege:\n\n```aiscraft-card\n{\"type\":\"list\",\"title\":\"Material\",\"items\":[{\"title\":\"Lehrplan\",\"link\":\"https://schule.example/plan\"},{\"title\":\"Vorlage\",\"link\":\"javascript:alert(1)\"}]}\n```\n\n```aiscraft-card\n{\"type\":\"choice\",\"title\":\"Welche Niveaustufe?\",\"options\":[{\"label\":\"Grundlegend\"},{\"label\":\"Erweitert\",\"detail\":\"mit Transfer\"}]}\n```\n\n```aiscraft-card\n{\"type\":\"choice\",\"options\":[]}\n```";
            vec![json!({"choices":[{"delta":{"content": text}}]})]
        } else {
            vec![json!({"choices":[{"delta":{"content":"Gut, dann grundlegend."}}]})]
        }
    }
    let engine = engine_with(cards);
    engine.call("chat.send", json!({"text": "Arbeitsblatt Brüche"})).unwrap();
    let mut h = harness(&engine);
    step_until(&mut h, "the cards show", |h| h.query_by_label("Welche Niveaustufe?").is_some() && h.query_by_label("Grundlegend").is_some());
    assert!(h.query_by_label("https://schule.example/plan").is_some(), "a web address is a link");
    let bad = h.get_by_label("javascript:alert(1)");
    assert_ne!(bad.accesskit_node().role(), egui::accesskit::Role::Link, "anything else is plain text");
    assert!(shows(&h, "\"options\":[]"), "an invalid card stays a code block");
    assert!(shows(&h, "Antippen sendet"), "an open choice says what a click does");

    let e = engine.clone();
    click_until(&mut h, "Grundlegend", "the pick is sent", move |_| {
        e.state().messages.iter().any(|m| m.role == aiscraft_core::Role::User && m.content == "Grundlegend")
    });
    step_until(&mut h, "the card is answered", |h| shows(h, "Beantwortet: „Grundlegend“") && shows(h, "dann grundlegend"));
    assert!(h.get_by_label("Erweitert\nmit Transfer").accesskit_node().is_disabled(), "an answered card is read-only");
    assert_eq!(engine.state().messages.iter().filter(|m| m.role == aiscraft_core::Role::User).count(), 2, "one click, one message");
}

/// #225 (Nod 0.10.17): a card with `multiple` ticks options; „Auswahl senden“ sends the ticked ones as
/// one message, one per line, and the card is answered with all of them.
#[test]
fn several_options_are_ticked_and_sent() {
    fn cards(req: &str) -> Vec<Value> {
        if req.matches("\"role\":\"user\"").count() <= 1 {
            let text = "Wähle alle, die passen:\n\n```aiscraft-card\n{\"type\":\"choice\",\"title\":\"Welche Fächer?\",\"multiple\":true,\"options\":[{\"label\":\"Mathe\"},{\"label\":\"Deutsch\"},{\"label\":\"Kunst\"}]}\n```";
            vec![json!({"choices":[{"delta":{"content": text}}]})]
        } else {
            vec![json!({"choices":[{"delta":{"content":"Notiert."}}]})]
        }
    }
    let engine = engine_with(cards);
    engine.call("chat.send", json!({"text": "Welche Fächer planen wir?"})).unwrap();
    let mut h = harness(&engine);
    step_until(&mut h, "the card shows", |h| h.query_by_label("Welche Fächer?").is_some() && h.query_by_label("Auswahl senden").is_some());
    assert!(shows(&h, "Wähle alle, die passen, dann"), "it says how it works");
    assert!(h.get_by_label("Auswahl senden").accesskit_node().is_disabled(), "nothing ticked, nothing to send");
    click_until(&mut h, "Kunst", "Kunst ticked", |h| h.query_by_label("Auswahl senden (1)").is_some());
    let users = |e: &Engine| e.state().messages.iter().filter(|m| m.role == aiscraft_core::Role::User).count();
    assert_eq!(users(&engine), 1, "ticking sends nothing");
    click_until(&mut h, "Mathe", "Mathe ticked", |h| h.query_by_label("Auswahl senden (2)").is_some());
    let e = engine.clone();
    click_until(&mut h, "Auswahl senden (2)", "both are sent", move |_| {
        e.state().messages.iter().any(|m| m.role == aiscraft_core::Role::User && m.content == "Mathe\nKunst")
    });
    step_until(&mut h, "the card is answered", |h| shows(h, "Beantwortet: „Mathe“, „Kunst“") && shows(h, "Notiert."));
    assert!(h.get_by_label("Deutsch").accesskit_node().is_disabled(), "answered, read-only");
}

/// #321: an interactive answer. The slider's number follows, a form says what is missing, and a
/// click sends button text and fields as a visible message; a web address asks first.
#[test]
fn an_interactive_answer_is_used_in_the_chat() {
    fn program(req: &str) -> Vec<Value> {
        let text = if req.matches("\"role\":\"user\"").count() <= 1 {
            "Bitte:\n\n```openui\nroot = Card([k, w, f, b])\n$n = 24\nk = CardHeader(\"Klassenfahrt\")\nw = Metric(\"Gesamt\", @Number(100 * $n) + \" Euro\")\nf = Form(\"fahrt\", Buttons([Button(\"Planen\")]), [FormControl(\"Ziel\", Input(\"ziel\", null, \"text\", {required: true})), FormControl(\"Haus\", RadioGroup(\"haus\", [RadioItem(\"Herberge\", \"\", \"h1\")]))])\nb = Buttons([Button(\"Mehr Kinder\", @Set($n, $n + 1)), Button(\"Karte\", @OpenUrl(\"https://schule.example/karte\")), Button(\"Falle\", @OpenUrl(\"javascript:alert(1)\"))])\n```"
        } else {
            "Geplant."
        };
        vec![json!({"choices":[{"delta":{"content": text}}]})]
    }
    let engine = engine_with(program);
    engine.call("chat.send", json!({"text": "Fahrt"})).unwrap();
    let mut h = harness(&engine);
    // Off by default: text to read, no fields.
    step_until(&mut h, "the answer as text", |h| shows(h, "2400 Euro"));
    assert!(h.query_by_label("Planen").is_none(), "no buttons while the beta is off");
    engine.call("settings.set", json!({"key": "openui", "value": true})).unwrap();
    step_until(&mut h, "the program is drawn", |h| h.query_by_label("Planen").is_some());

    click_until(&mut h, "Mehr Kinder", "the number follows", |h| shows(h, "2500 Euro"));
    let users = |e: &Engine| e.state().messages.iter().filter(|m| m.role == aiscraft_core::Role::User).count();
    click_until(&mut h, "Planen", "the form says what is missing", |h| shows(h, "Bitte ausfüllen"));
    assert_eq!(users(&engine), 1, "nothing was sent");

    click_until(&mut h, "Karte", "the address is shown before it opens", |h| shows(h, "https://schule.example/karte") && h.query_by_label("Öffnen").is_some());
    click_until(&mut h, "Abbrechen", "not opened", |h| h.query_by_label("Öffnen").is_none());
    h.get_by_label("Falle").click();
    h.run_steps(3);
    assert!(h.query_by_label("Öffnen").is_none(), "only web and mail addresses");

    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Ziel").focus();
    h.run_steps(2);
    h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Ziel").type_text("Harz");
    h.run_steps(2);
    h.get_by_label("Herberge").click();
    h.run_steps(2);
    let e = engine.clone();
    click_until(&mut h, "Planen", "the form is sent", move |_| users(&e) == 2);
    let sent = engine.state().messages.iter().rev().find(|m| m.role == aiscraft_core::Role::User).unwrap().content.clone();
    assert_eq!(sent, "Planen\n\nZiel: Harz\nHaus: Herberge");
    step_until(&mut h, "the message says where it came from", |h| shows(h, "Per Klick in einer interaktiven Antwort gesendet") && shows(h, "Geplant."));
}

/// Whether some node shows `text` as its name or its text.
fn shows(h: &egui_kittest::Harness<'static, AisCraftApp>, text: &str) -> bool {
    h.query_all(egui_kittest::kittest::By::new()).any(|n| {
        let a = n.accesskit_node();
        a.label().is_some_and(|l| l.contains(text)) || a.value().is_some_and(|v| v.contains(text))
    })
}

/// #289 (as Nod): each chat keeps what is typed in it, the start page too; a message sent from
/// the start page takes what is typed meanwhile into its new chat.
#[test]
fn each_chat_keeps_its_own_draft() {
    use egui_kittest::kittest::By;
    let field = || By::new().role(egui::accesskit::Role::MultilineTextInput);
    let typed = |h: &egui_kittest::Harness<'static, AisCraftApp>| h.get(field()).accesskit_node().value().map(|v| v.to_string()).unwrap_or_default();
    let write = |h: &mut egui_kittest::Harness<'static, AisCraftApp>, text: &str| {
        h.get(field()).focus();
        h.run_steps(2);
        h.get(field()).type_text(text);
        let want = text.to_string();
        step_until(h, "the text is typed", move |h| typed(h).contains(&want));
    };
    let engine = engine_with(|_| vec![json!({"choices":[{"delta":{"content":"Ok."}}]})]);
    let chat = |text: &str| {
        engine.call("chat.new", json!({})).unwrap();
        engine.call("chat.send", json!({"text": text})).unwrap();
        engine.state().current.clone().unwrap()
    };
    let (a, b) = (chat("Elternabend"), chat("Wandertag"));
    let mut h = harness(&engine);
    let open = |h: &mut egui_kittest::Harness<'static, AisCraftApp>, id: &str| {
        engine.call("chat.open", json!({"id": id})).unwrap();
        h.run_steps(4);
    };
    write(&mut h, "Bus für den Wandertag");
    open(&mut h, &a);
    assert_eq!(typed(&h), "", "nothing of the other chat");
    write(&mut h, "Einladung zum Elternabend");
    open(&mut h, &b);
    assert_eq!(typed(&h), "Bus für den Wandertag");
    // The start page has a draft of its own; it is still there after a look into a chat.
    engine.call("chat.new", json!({})).unwrap();
    h.run_steps(4);
    assert_eq!(typed(&h), "");
    write(&mut h, "Neue Idee");
    open(&mut h, &a);
    assert_eq!(typed(&h), "Einladung zum Elternabend");
    engine.call("chat.new", json!({})).unwrap();
    h.run_steps(4);
    assert_eq!(typed(&h), "Neue Idee");

    // Sent from the start page: the composer is empty and goes along into the new chat.
    h.key_press(egui::Key::Enter);
    let e = engine.clone();
    step_until(&mut h, "the message made a chat", move |_| e.state().current.is_some());
    h.run_steps(4);
    assert_eq!(typed(&h), "");
    // A chat deleted for good takes its draft along, the others keep theirs.
    engine.call("chat.delete", json!({"id": b})).unwrap();
    engine.call("chat.purge", json!({"id": b})).unwrap();
    open(&mut h, &a);
    assert_eq!(typed(&h), "Einladung zum Elternabend");
}
