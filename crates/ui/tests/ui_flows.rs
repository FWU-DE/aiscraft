//! UI behaviour, driven headless through egui's accessibility tree (no window, no focus).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use aiscraft_engine::{Engine, Options};
use aiscraft_ui::AisCraftApp;
use aiscraft_ui::theme::OmarchyTheme;
use common::{chosen, click_until, settled, step_until};
use egui_kittest::kittest::{NodeT, Queryable};

fn harness(engine: &Engine) -> egui_kittest::Harness<'static, AisCraftApp> {
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, None, OmarchyTheme::none()));
    h.run_steps(4);
    // Close the welcome dialog a fresh profile shows ("Später"), or the look question a profile
    // that is set up already shows once ("Fertig").
    if let Some(later) = h.query_by_label("Später") {
        later.click();
        h.run_steps(4);
    } else if let Some(done) = h.query_by_label("Fertig") {
        done.click();
        h.run_steps(4);
    }
    h
}

#[test]
fn sources_popup_stays_open_until_closed() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    let before = engine.state().selection.sources.clone();
    h.get_by_label_contains("Quellen").click();
    settled(&mut h, "Gedächtnis (deine Notizen)");
    h.get_by_label("Gedächtnis (deine Notizen)").click();
    h.run_steps(6);
    assert!(h.query_by_label("Gedächtnis (deine Notizen)").is_some(), "the popup stays open after a switch");
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.selection.sources != before), "the switch reached the engine");
    h.get_by_label("Schließen").click();
    h.run_steps(6);
    assert!(h.query_by_label("Gedächtnis (deine Notizen)").is_none(), "Schließen closes it");
}

/// „Erstellen“ with nothing typed: the choice waits in the composer for its topic; „Abbrechen“
/// returns to a normal message. Every entry can be chosen, there is no extra topic field.
#[test]
fn create_menu_asks_for_the_topic_in_the_composer() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    h.get_by_label_contains("Erstellen").click();
    settled(&mut h, "📝 Arbeitsblatt");
    assert!(h.query_by_label("Thema").is_none(), "no second topic field in the menu");
    let entry = h.get_by_label("📝 Arbeitsblatt");
    assert!(!entry.accesskit_node().is_disabled(), "choosable with an empty composer");
    entry.click();
    step_until(&mut h, "the composer asks for the topic", |h| h.query_by_label_contains("Arbeitsblatt erstellen: Thema eingeben").is_some());
    click_until(&mut h, "Abbrechen", "back to a normal message", |h| h.query_by_label_contains("Thema eingeben").is_none());
    assert!(engine.state().messages.is_empty(), "nothing was sent");
}

/// Project instructions are a source only inside a project.
#[test]
fn project_instructions_are_a_source_only_in_a_project() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    h.get_by_label_contains("Quellen").click();
    settled(&mut h, "Projektanweisungen");
    assert!(h.get_by_label("Projektanweisungen").accesskit_node().is_disabled(), "no project, nothing to choose");
    let pid = engine.call("project.create", serde_json::json!({"name": "Mathe", "instructions": "Klasse 7"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("chat.new", serde_json::json!({"project": pid})).unwrap();
    h.run_steps(6);
    if h.query_by_label("Projektanweisungen").is_none() {
        h.get_by_label_contains("Quellen").click();
        settled(&mut h, "Projektanweisungen");
    }
    assert!(!h.get_by_label("Projektanweisungen").accesskit_node().is_disabled(), "in a project it can be chosen");
}

#[test]
fn sidebar_collapse_button_collapses() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    assert!(h.query_by_label("Neuer Chat").is_some() || h.query_by_label_contains("Neuer Chat").is_some());
    // The ☰ button in the sidebar header hides the sidebar (regression: the click was lost).
    h.get_by_label("Seitenleiste ausblenden (Strg+B)").click();
    h.run_steps(30);
    assert!(h.query_by_label_contains("Neuer Chat").is_none(), "sidebar hidden");
}

#[test]
fn handbook_opens_closes_and_follows_settings_links() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    h.key_press(egui::Key::F1);
    h.run_steps(6);
    assert!(h.query_by_label("Erste Schritte").is_some(), "F1 opens the handbook with its chapters");
    // The table of contents scrolls on small windows.
    h.get_by_label("Tresor").scroll_to_me();
    h.run_steps(4);
    h.get_by_label("Tresor").click();
    step_until(&mut h, "a chapter opens", |h| h.query_by_label_contains("{{vault:").is_some());
    h.key_press(egui::Key::F1);
    h.run_steps(6);
    assert!(h.query_by_label("Erste Schritte").is_none(), "F1 closes it again");
    // From the settings: the link opens the chapter of the tab.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    h.run_steps(6);
    h.get_by_label("Handbuch: Dienste").click();
    h.run_steps(6);
    assert!(h.query_by_label("Erste Schritte").is_some(), "settings link opens the handbook");
    assert!(h.query_by_label_contains("Im Browser anmelden").is_some(), "at the sign-in chapter");
}

/// #228 (Nod v0.11.0): Strg+, opens the settings over the work and closes them again; closed
/// with Esc, Strg+, opens them again on the part shown last; `app.settings` opens a named part.
#[test]
fn settings_lie_over_the_work_and_toggle() {
    use egui_kittest::kittest::By;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    let open = |h: &egui_kittest::Harness<'static, AisCraftApp>| h.query(By::new().label("Dienste").role(egui::accesskit::Role::Tab)).is_some();
    let schedules = |h: &egui_kittest::Harness<'static, AisCraftApp>| h.query_by_label("Aufträge, die regelmäßig oder einmal zu einer Zeit laufen.").is_some();
    assert!(!open(&h));
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    step_until(&mut h, "Strg+, opens them", |h| open(h) && engine.state().settings_view.open);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    step_until(&mut h, "Strg+, closes them", |h| !open(h) && !engine.state().settings_view.open);
    assert!(h.query_by_label("Woran arbeiten wir heute?").is_some(), "the view below is as it was");

    // A part named by the command; Esc closes, the engine hears it, Strg+, opens there again.
    engine.call("app.settings", serde_json::json!({"tab": "schedules"})).unwrap();
    step_until(&mut h, "the schedules", schedules);
    h.key_press(egui::Key::Escape);
    step_until(&mut h, "Esc closes them and the engine knows", |h| !open(h) && !engine.state().settings_view.open);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    step_until(&mut h, "open again where they were", |h| open(h) && schedules(h));
}

/// The "Entdecken" page opens from the palette, says what is missing when nobody is signed in to
/// AIS.chat, and Esc brings the chat back.
#[test]
fn explore_page_opens_and_esc_returns() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run_steps(4);
    h.event(egui::Event::Text("entdecken".into()));
    h.run_steps(4);
    h.get_by_label("Assistenten, Dialogpartner & Lernszenarien entdecken").click();
    h.run_steps(6);
    assert!(h.query_by_label("Nicht bei AIS.chat angemeldet").is_some(), "the page explains the missing sign-in");
    assert!(h.query_by_label_contains("Zurück zum Chat").is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(6);
    assert!(h.query_by_label("Nicht bei AIS.chat angemeldet").is_none(), "Esc closes the page");
}

/// A local OpenAI-compatible server whose answers count up: "Antwort 1", "Antwort 2", …
fn counting_backend(engine: &Engine) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    engine.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let n = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let n = n.clone();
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
                    if buf.starts_with(b"GET") {
                        let body = r#"{"data":[{"id":"m"}]}"#;
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    let i = n.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
                    let c = serde_json::json!({"choices":[{"delta":{"content": format!("Antwort {i}")}}]});
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    let _ = sock.write_all(format!("data: {c}\n\ndata: [DONE]\n\n").as_bytes()).await;
                });
            }
        });
        format!("http://{addr}/v1")
    })
}

/// A local OpenAI-compatible server that always answers `answer`; the engine is set up to use it.
fn answering_backend(engine: &Engine, answer: &str) {
    answering_backend_with_key(engine, answer, None);
}

/// Like [`answering_backend`], with an API key for the backend when `key` is given.
fn answering_backend_with_key(engine: &Engine, answer: &str, key: Option<&str>) {
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let answer = answer.to_string();
    let url = engine.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let answer = answer.clone();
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
                    if buf.starts_with(b"GET") {
                        let body = r#"{"data":[{"id":"m"}]}"#;
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    let c = json!({"choices":[{"delta":{"content": answer}}]});
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    let _ = sock.write_all(format!("data: {c}\n\ndata: [DONE]\n\n").as_bytes()).await;
                });
            }
        });
        format!("http://{addr}/v1")
    });
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    if let Some(key) = key {
        engine.call("backend.login", json!({"id": id, "secret": key})).unwrap();
    }
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
}

/// „Vorlesen“ under an answer only where a service can speak (an OpenAI-compatible backend
/// with a key, or AIS.chat with speech); without one the button is not there.
#[test]
fn read_aloud_only_with_a_speech_service() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    answering_backend(&engine, "Ohne Stimme.");
    engine.call("chat.send", serde_json::json!({"text": "Hallo"})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    assert!(h.query_by_label_contains("Ohne Stimme.").is_some(), "the answer is shown");
    assert!(h.query_by_label_contains("Kopieren").is_some(), "the answer's buttons are shown");
    assert!(h.query_by_label_contains("Vorlesen").is_none(), "no speech service, no „Vorlesen“");

    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    answering_backend_with_key(&engine, "Mit Stimme.", Some("sk-test"));
    engine.call("chat.send", serde_json::json!({"text": "Hallo"})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    assert!(h.query_by_label_contains("Mit Stimme.").is_some(), "the answer is shown");
    assert!(h.query_by_label_contains("Vorlesen").is_some(), "with a key, „Vorlesen“ shows");
}

/// An answer with an `aiscraft-board` block (#56) shows a card instead of the JSON; „Whiteboard
/// öffnen“ lays it out next to the chat.
#[test]
fn whiteboard_block_becomes_a_card() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    answering_backend(
        &engine,
        "Hier:\n```aiscraft-board\n{\"title\":\"Wasserkreislauf\",\"layout\":\"cluster\",\"nodes\":[\"Verdunstung\",\"Regen\",\"Grundwasser\"]}\n```",
    );
    engine.call("chat.send", serde_json::json!({"text": "Whiteboard bitte"})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    assert!(h.query_by_label_contains("Whiteboard · 3 Karten, Cluster").is_some(), "the card names the board");
    assert!(h.query_by_label_contains("\"nodes\"").is_none(), "no raw JSON in the chat");
    click_until(&mut h, "Whiteboard öffnen", "a board opens", |_| engine.state().artifacts.iter().any(|a| a.kind == aiscraft_core::ArtifactKind::Board));
    assert_eq!(engine.state().artifacts[0].title, "Wasserkreislauf");
}

/// „Lesbarkeit“ under an answer (#48) shows one discreet line and hides it again.
#[test]
fn readability_line_under_an_answer() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    answering_backend(&engine, "Der Hund ist klein. Er spielt im Garten. Die Sonne scheint.");
    engine.call("chat.send", serde_json::json!({"text": "Leicht bitte"})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    // Behind „⋯“ (Mehr zu dieser Antwort), so the row stays one line.
    click_until(&mut h, "Mehr zu dieser Antwort", "the menu opens", |h| h.query_by_label("Lesbarkeit").is_some());
    click_until(&mut h, "Lesbarkeit", "the line shows", |h| h.query_by_label_contains("11 Wörter · Flesch").is_some());
    click_until(&mut h, "Mehr zu dieser Antwort", "the menu opens", |h| h.query_by_label("Lesbarkeit").is_some());
    click_until(&mut h, "Lesbarkeit", "the line hides", |h| h.query_by_label_contains("11 Wörter · Flesch").is_none());
}

/// „Speichern als“ under an answer (#46) offers Word, PDF and Markdown; Excel only with a table.
/// (The items open a save dialog, so the test only looks.)
#[test]
fn save_as_menu_under_an_answer() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    answering_backend(&engine, "Nur Text.");
    engine.call("chat.send", serde_json::json!({"text": "Hallo"})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    click_until(&mut h, "Speichern als", "the menu opens", |h| h.query_by_label("Word (.docx)").is_some());
    assert!(h.query_by_label("PDF").is_some() && h.query_by_label("Markdown (.md)").is_some());
    use egui_kittest::kittest::NodeT;
    assert!(h.get_by_label("Excel (.xlsx)").accesskit_node().is_disabled(), "no table, no Excel");
}

/// An answer with dates (#51) offers them as a calendar file in „Speichern als“.
#[test]
fn dates_in_an_answer_are_offered_as_a_calendar_file() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    answering_backend(&engine, "| Datum | Was |\n|---|---|\n| 3.12.2026 | Elternabend |\n| 15.6.2027 | Wandertag |");
    engine.call("chat.send", serde_json::json!({"text": "Termine bitte"})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    click_until(&mut h, "Speichern als", "the menu opens", |h| h.query_by_label("Kalenderdatei (.ics), 2 Termine").is_some());
    assert!(h.query_by_label("Excel (.xlsx)").is_some());
}

/// After "Neu erzeugen" the answer shows ‹ 2/2 ›; ‹ brings the first answer back.
#[test]
fn variant_switcher_shows_the_old_answer() {
    use serde_json::json;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let url = counting_backend(&engine);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    engine.call("chat.regenerate", json!({})).unwrap();
    assert_eq!(engine.state().messages[1].content, "Antwort 2");
    let mut h = harness(&engine);
    h.run_steps(6);
    assert!(h.query_by_label("2/2").is_some(), "the switcher shows the version");
    h.get_by_label("‹").click();
    h.run_steps(6);
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.messages.get(1).is_some_and(|m| m.content == "Antwort 1")), "the old answer is back");
    h.run_steps(6);
    assert!(h.query_by_label("1/2").is_some());
    assert!(h.query_by_label_contains("Antwort 1").is_some());
}

/// A format request (#56) shows the teacher's topic; the format spec sits folded under
/// „Formatvorgabe“ and opens with a click.
#[test]
fn format_spec_is_folded_under_the_request() {
    use serde_json::json;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let url = counting_backend(&engine);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    let prompt = aiscraft_engine::learn::worksheet_prompt("Photosynthese (Klasse: 7)", 8, false, true);
    engine.call("chat.send", json!({"text": prompt})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    assert!(h.query_by_label("Photosynthese (Klasse: 7)").is_some(), "the topic stands alone");
    assert!(h.query_by_label_contains("Etwa 8 Aufgaben").is_none(), "the spec is folded away");
    h.get_by_label_contains("Formatvorgabe: Arbeitsblatt").click();
    h.run_steps(6);
    assert!(h.query_by_label_contains("Etwa 8 Aufgaben").is_some(), "a click shows the spec");
}

/// "Chat schließen" in the header's menu and Esc close the chat; the start page shows its cards,
/// a prompt starter fills the composer, and the sidebar's "+" opens a new document.
#[test]
fn close_chat_shows_the_start_page() {
    use serde_json::json;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let url = counting_backend(&engine);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    assert!(h.query_by_label("Woran arbeiten wir heute?").is_none(), "a chat is open, no start page");
    h.get_by_label("Weitere Aktionen").click();
    h.run_steps(4);
    h.get_by_label("Chat schließen (Esc)").click();
    h.run_steps(8);
    // chat.close runs on the engine's runtime; on a slow runner it lands after these frames.
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.current.is_none()), "× closed the chat");
    h.run_steps(4);
    assert!(h.query_by_label("Woran arbeiten wir heute?").is_some() && h.query_by_label("Zeitpläne").is_some(), "the start page shows");
    assert!(
        h.query_by_label("Zuletzt bearbeitet").is_some() && h.get_all_by_label_contains("Hallo").count() >= 2,
        "recent work lists the chat (and the sidebar)"
    );

    // Back into the chat, then Esc with an empty composer closes it again.
    engine.call("chat.open", json!({"id": engine.state().conversations[0].id})).unwrap();
    h.run_steps(8);
    assert!(engine.state().current.is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(8);
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.current.is_none()), "Esc closed the chat");

    // A prompt starter fills the composer; a new document from the sidebar's "+". The start page
    // may need a few more frames on a slow runner.
    step_until(&mut h, "the start page with its starters", |h| h.query_by_label("Stundenentwurf").is_some());
    h.get_by_label("Stundenentwurf").click();
    h.run_steps(4);
    assert!(
        h.query_all(egui_kittest::kittest::By::new().predicate(|n| n.value().is_some_and(|v| v.contains("Stundenentwurf für Klasse 7")))).next().is_some(),
        "the starter's prompt is in the composer"
    );
    h.get_by_label("Neues Dokument oder Whiteboard").click();
    h.run_steps(4);
    h.get_by_label("📄  Neues Dokument").click();
    h.run_steps(8);
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.open_artifact.is_some()), "a new document opens");
}

/// Notifications: the bell shows the unread count and opens the list; "Alle gelesen" marks them.
#[test]
fn bell_lists_notifications() {
    use serde_json::json;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let url = counting_backend(&engine);
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    let sid = engine.call("schedule.create", json!({"title": "Morgenplan", "prompt": "Was steht an?", "cron": "0 7 * * 1-5"})).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    engine.call("schedule.run", json!({"id": sid})).unwrap();
    engine.call("chat.close", json!({})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    assert!(h.query_by_label("Benachrichtigungen (1 neu)").is_some(), "the start page card");
    click_until(&mut h, "Benachrichtigungen: 1 neu", "the popover is open", |h| h.query_by_label("Leeren").is_some());
    h.get_all_by_label("Alle gelesen").next().unwrap().click();
    h.run_steps(6);
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.inbox.iter().all(|i| i.read)), "marked read");
    h.run_steps(6);
    assert!(h.query_by_label("Benachrichtigungen: 1 neu").is_none(), "no count any more");
}

/// A worksheet: edit mode shows the tasks, work mode checks an answer and counts points; a
/// learning app shows its source and the open button.
#[test]
fn worksheet_work_mode_checks_answers_and_app_panel_shows_source() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let sheet = serde_json::json!({"title": "Brüche", "tasks": [
        {"id": "a1", "type": "choice", "prompt": "Welcher Bruch ist am größten?", "options": [{"text": "ein Halb"}, {"text": "drei Viertel", "correct": true}]},
        {"id": "a2", "type": "true_false", "prompt": "Zwei Viertel sind ein Halb.", "answer": true}
    ]});
    engine.call("worksheet.create", serde_json::json!({"worksheet": sheet})).unwrap();
    let mut h = harness(&engine);
    h.run_steps(6);
    assert!(h.query_by_label("+ Aufgabe hinzufügen  ⏷").is_some(), "edit mode first");
    h.get_by_label("Lösen").click();
    settled(&mut h, "drei Viertel");
    h.get_by_label("drei Viertel").click();
    h.run_steps(4);
    h.get_by_label("Prüfen").click();
    h.run_steps(6);
    assert!(h.query_by_label_contains("1 von 2 Punkte").is_some(), "score shown");
    assert!(h.query_by_label("✔ Richtig").is_some());
    h.get_by_label("Zurücksetzen").click();
    h.run_steps(4);
    assert!(h.query_by_label("✔ Richtig").is_none());
    // The print preview shows the rendered pages, for the worksheet and the solution sheet.
    h.get_by_label("Druckvorschau").click();
    h.run_steps(6);
    assert!(h.query_by_label("Seite 1 von 1").is_some(), "preview page shown");
    h.get_by_label("Lösungsblatt").click();
    h.run_steps(6);
    assert!(h.query_by_label("Seite 1 von 1").is_some(), "solution sheet preview");

    engine.call("learning_app.create", serde_json::json!({"html": "<!doctype html><html><head><title>Quiz</title></head><body>Hallo</body></html>"})).unwrap();
    h.run_steps(8);
    assert!(h.query_by_label("▶ Öffnen").is_some());
    assert!(h.query_by_label("Speichern …").is_some());
}

/// A worksheet without points (#72): the switch „Punkte vergeben“ in the editor hides the points
/// fields, the sheet is saved without points, and „Prüfen“ counts right tasks.
#[test]
fn worksheet_points_switch_hides_points() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let sheet = serde_json::json!({"title": "Brüche", "tasks": [
        {"id": "a1", "type": "choice", "prompt": "Welcher Bruch ist am größten?", "points": 2, "options": [{"text": "ein Halb"}, {"text": "drei Viertel", "correct": true}]},
        {"id": "a2", "type": "true_false", "prompt": "Zwei Viertel sind ein Halb.", "answer": true}
    ]});
    let id = engine.call("worksheet.create", serde_json::json!({"worksheet": sheet})).unwrap()["id"].as_str().unwrap().to_string();
    let mut h = harness(&engine);
    step_until(&mut h, "the editor", |h| h.query_by_label("Punkte vergeben").is_some());
    assert!(chosen(&h, "Punkte vergeben"), "on for a sheet with points");
    assert_eq!(h.query_all_by_label("Punkte").count(), 2, "a points field per task");
    click_until(&mut h, "Punkte vergeben", "the points fields hidden", |h| h.query_all_by_label("Punkte").count() == 0);
    assert!(!chosen(&h, "Punkte vergeben"));
    let text = |e: &Engine| e.call("artifact.get", serde_json::json!({"id": id})).unwrap()["text"].as_str().unwrap().to_string();
    step_until(&mut h, "saved without points", |_| text(&engine).contains("\"points\": false"));
    assert!(text(&engine).contains("\"points\": 2"), "task points kept");
    // Lösen: no points next to the task, and „Prüfen“ counts right tasks.
    h.get_by_label("Lösen").click();
    settled(&mut h, "drei Viertel");
    assert!(h.query_by_label("(2 Punkte)").is_none());
    h.get_by_label("drei Viertel").click();
    h.run_steps(4);
    h.get_by_label("Prüfen").click();
    step_until(&mut h, "the count", |h| h.query_by_label_contains("1 von 2 richtig").is_some());
    assert!(h.query_by_label_contains("Punkte").is_none(), "no points anywhere");
    // Switched back on: the fields are back with their points.
    h.get_by_label("Bearbeiten").click();
    click_until(&mut h, "Punkte vergeben", "the points fields back", |h| h.query_all_by_label("Punkte").count() == 2);
}

/// The look question: a fresh profile gets the whole welcome (look, then sign-in), a profile that
/// is set up already gets only the look step, once; with the flag set nothing opens. Picking a
/// look applies it at once. Both say that AIS.ChatCraft is a community experiment.
#[test]
fn welcome_asks_for_the_look_once() {
    use serde_json::json;
    let notice = "kein offizielles Werkzeug des AIS.chat-Teams";
    // Fresh: the full welcome, starting with the look.
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, None, OmarchyTheme::none()));
    h.run_steps(4);
    assert!(h.query_by_label("Willkommen bei AIS.ChatCraft").is_some(), "full welcome");
    assert_eq!(engine.state().settings.theme, "modern", "Modern, like the system, is preselected");
    assert!(chosen(&h, "Wie das System"), "scheme: like the system");
    assert!(h.query_by_label_contains(notice).is_some(), "community notice");
    assert!(h.query_by_label("Weiter").is_some(), "the onboarding assistant follows");
    let e2 = engine.clone();
    click_until(&mut h, "Glas", "the choice applies at once", move |_| e2.state().settings.theme == "glas");
    click_until(&mut h, "Weiter", "the question for the view", |h| h.query_by_label("Wofür nutzt du AIS.ChatCraft vor allem?").is_some());
    click_until(&mut h, "Später entscheiden", "onboarding assistant", |h| h.query_by_label("Welche Dienste möchtest du nutzen?").is_some());
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.settings.look_chosen && s.settings.view_chosen), "asked once");

    // Set up already (two services, one signed in counts as set up), no flag: only the look.
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    engine.call("backend.add", json!({"kind": "openai", "name": "Lokal", "base_url": "http://127.0.0.1:9/v1"})).unwrap();
    engine.call("settings.set", json!({"key": "theme", "value": "dark"})).unwrap();
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, None, OmarchyTheme::none()));
    h.run_steps(4);
    assert!(h.query_by_label("AIS.ChatCraft sieht jetzt neu aus").is_some(), "look step only");
    assert!(h.query_by_label("Willkommen bei AIS.ChatCraft").is_none());
    assert!(h.query_by_label_contains(notice).is_some(), "community notice");
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.settings.theme == "modern"), "starts on Modern, like the system");
    h.run_steps(4);
    assert!(chosen(&h, "Wie das System"), "scheme: like the system");
    assert!(h.query_by_label("Klassisch").is_none(), "Klassisch is gone");
    h.get_by_label("Glas").click();
    h.run_steps(4);
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.settings.theme == "glas"), "a look is one click away");
    h.get_by_label("Fertig").click();
    h.run_steps(4);
    assert!(h.query_by_label("AIS.ChatCraft sieht jetzt neu aus").is_none(), "closed");
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.settings.look_chosen));

    // Flag set: nothing opens.
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, None, OmarchyTheme::none()));
    h.run_steps(4);
    assert!(h.query_by_label("AIS.ChatCraft sieht jetzt neu aus").is_none() && h.query_by_label("Willkommen bei AIS.ChatCraft").is_none());
}

/// The onboarding assistant (after the look): AIS.chat is ticked from the start, the choice
/// decides which services are set up one after the other, a step can be skipped, a service
/// without a key is added with one click, and the summary lists what is there. It starts again
/// from Einstellungen › Dienste.
#[test]
fn onboarding_assistant_sets_up_the_chosen_services() {
    use egui::accesskit::Role;
    use egui_kittest::kittest::By;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, None, OmarchyTheme::none()));
    h.run_steps(4);
    click_until(&mut h, "Weiter", "the question for the view", |h| h.query_by_label("Später entscheiden").is_some());
    click_until(&mut h, "Später entscheiden", "onboarding assistant", |h| h.query_by_label("Welche Dienste möchtest du nutzen?").is_some());
    assert!(
        h.query(By::new().label("AIS.chat").role(Role::CheckBox)).is_some_and(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True)),
        "AIS.chat is ticked from the start"
    );
    // What this computer has may be ticked too; the test wants Claude (API) and Ollama only.
    for (title, want) in [
        ("AIS.chat", false),
        ("Claude (Abo)", false),
        ("Claude (API)", true),
        ("OpenAI", false),
        ("Google Vertex AI", false),
        ("Ollama (lokal)", true),
        ("LM Studio (lokal)", false),
        ("CollabHub", true),
    ] {
        // The label is the service's name; the main window may show it too (AIS.chat).
        let tick = |h: &egui_kittest::Harness<'static, AisCraftApp>| h.query(By::new().label(title).role(Role::CheckBox)).unwrap().accesskit_node().toggled();
        // „Weiter“ reads „Ohne Dienst weiter“ while nothing is ticked.
        settled(&mut h, "Später");
        // A simulated click is now and then not taken under load; try a few times.
        for _ in 0..5 {
            if (tick(&h) == Some(egui::accesskit::Toggled::True)) == want {
                break;
            }
            h.query(By::new().label(title).role(Role::CheckBox)).unwrap().click();
            h.run_steps(3);
        }
        assert_eq!(tick(&h) == Some(egui::accesskit::Toggled::True), want, "{title}");
    }
    click_until(&mut h, "Weiter", "first service", |h| h.query_by_label("Dienst 1 von 3").is_some());
    assert!(h.query_by_label("Claude (API)").is_some());
    assert!(h.query_by_label("Hinzufügen").is_some_and(|n| n.accesskit_node().is_disabled()), "no key, nothing to add");
    let key = || By::new().label("API-Schlüssel").predicate(|n| matches!(n.role(), Role::PasswordInput | Role::TextInput));
    h.get(key()).focus();
    h.run_steps(2);
    h.get(key()).type_text("sk-ant-test");
    h.run_steps(3);
    assert!(h.query_by_label("Hinzufügen").is_some_and(|n| !n.accesskit_node().is_disabled()), "a key can be added");
    // Back to the choice and forward again keeps the choice; the typed key is gone.
    click_until(&mut h, "Zurück", "back to the choice", |h| h.query_by_label("Welche Dienste möchtest du nutzen?").is_some());
    let ticked = |h: &egui_kittest::Harness<'static, AisCraftApp>, title: &str| {
        h.query(By::new().label(title).role(Role::CheckBox)).is_some_and(|n| n.accesskit_node().toggled() == Some(egui::accesskit::Toggled::True))
    };
    assert!(ticked(&h, "Ollama (lokal)") && !ticked(&h, "AIS.chat"));
    click_until(&mut h, "Weiter", "first service again", |h| h.query_by_label("Dienst 1 von 3").is_some());
    assert!(h.query_by_label("Hinzufügen").is_some_and(|n| n.accesskit_node().is_disabled()), "the key was cleared");
    click_until(&mut h, "Überspringen", "second service", |h| h.query_by_label("Dienst 2 von 3").is_some());
    assert!(h.query_by_label("Ollama (lokal)").is_some());
    click_until(&mut h, "Hinzufügen", "CollabHub", |h| h.query_by_label("Dienst 3 von 3").is_some());
    // CollabHub: sign in at an address, the address suggested; here a closed local port.
    let address = || By::new().label("Adresse deiner CollabHub-Instanz").role(Role::TextInput);
    assert_eq!(h.get(address()).accesskit_node().value().as_deref(), Some("https://collabhub.pansophia.de"));
    h.get(address()).focus();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.get(address()).type_text("http://127.0.0.1:9/");
    h.run_steps(3);
    // The sign-in in the browser (#231); tests have no browser, so nothing is kept.
    click_until(&mut h, "Im Browser anmelden", "summary", |h| h.query_by_label("Alles bereit").is_some());
    h.run_steps(20);
    assert!(!engine.state().connectors.iter().any(|c| c.name == "CollabHub"), "a sign-in that did not happen leaves no connector");
    // Set up as the sign-in would have: then it counts as set up.
    engine.call("connector.add", serde_json::json!({"name": "CollabHub", "url": "http://127.0.0.1:9/mcp"})).unwrap();
    assert!(
        engine.wait_for(std::time::Duration::from_secs(5), |s| s.backends.iter().any(|b| b.config.base_url == "http://127.0.0.1:11434/v1")),
        "Ollama was added"
    );
    assert!(!engine.state().backends.iter().any(|b| b.config.kind == aiscraft_core::BackendKind::Anthropic), "the skipped one was not");
    step_until(&mut h, "Ollama in the summary", |h| h.query_by_label("Ollama").is_some());
    assert!(engine.state().settings.look_chosen, "the look counts as chosen");
    click_until(&mut h, "Los geht’s", "closed", |h| h.query_by_label("Alles bereit").is_none());

    // Again from the settings: the added service counts as set up and is ticked.
    let (tx, rx) = std::sync::mpsc::channel::<aiscraft_ui::UiRequest>();
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 900.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, Some(rx), OmarchyTheme::none()));
    h.run_steps(4);
    let (reply, _answer) = std::sync::mpsc::channel();
    tx.send(aiscraft_ui::UiRequest::Show { what: "settings".into(), reply }).unwrap();
    step_until(&mut h, "the services in the settings", |h| h.query_by_label("Einrichtungsassistent starten …").is_some());
    click_until(&mut h, "Einrichtungsassistent starten …", "assistant from the settings", |h| {
        h.query_by_label("Welche Dienste möchtest du nutzen?").is_some()
    });
    assert!(chosen(&h, "Ollama (lokal)") && chosen(&h, "CollabHub"), "what is set up is ticked");
    let (reply, _answer) = std::sync::mpsc::channel();
    tx.send(aiscraft_ui::UiRequest::Show { what: "onboarding".into(), reply }).unwrap();
    step_until(&mut h, "ui.show onboarding", |h| h.query_by_label("Welche Dienste möchtest du nutzen?").is_some());
}

/// Every look renders the main views without trouble, and the look switch in Einstellungen
/// applies live.
#[test]
fn every_look_renders_and_switches_live() {
    use serde_json::json;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    for theme in aiscraft_engine::THEMES {
        engine.call("settings.set", json!({"key": "theme", "value": theme})).unwrap();
        h.run_steps(3);
        engine.call("artifact.create", json!({"kind": "board"})).unwrap();
        h.run_steps(3);
        engine.call("artifact.close", json!({})).unwrap();
    }
    engine.call("settings.set", json!({"key": "transparency", "value": "off"})).unwrap();
    engine.call("settings.set", json!({"key": "theme", "value": "glas-dark"})).unwrap();
    h.run_steps(3);
    let (tx, _rx) = std::sync::mpsc::channel::<aiscraft_ui::UiRequest>();
    drop(tx);
    engine.call("settings.set", json!({"key": "theme", "value": "modern"})).unwrap();
    h.run_steps(3);
    assert!(h.query_by_label("Neuer Chat").is_some(), "Modern's sidebar");
}

/// The Omarchy card shows where an Omarchy theme is there, and choosing it hides the scheme
/// switch (Omarchy follows the desktop). Uses a fake theme directory, never the real one.
#[test]
fn omarchy_card_only_with_an_omarchy_theme() {
    let dir = std::env::temp_dir().join(format!("aiscraft-omarchy-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("colors.toml"), "background = \"#1e1e2e\"\nforeground = \"#cdd6f4\"\naccent = \"#89b4fa\"\n").unwrap();
    let open = |engine: &Engine, omarchy: OmarchyTheme| {
        let e = engine.clone();
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .allow_missing_glyphs()
            .build_eframe(move |cc| common::app(cc, &e, None, omarchy.clone()));
        h.run_steps(4);
        h
    };
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = open(&engine, OmarchyTheme::at(&dir));
    assert!(h.query_by_label("Omarchy").is_some(), "card with an Omarchy theme");
    assert_eq!(engine.state().settings.theme, "modern", "Modern stays the default");
    h.get_by_label("Omarchy").click();
    h.run_steps(4);
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.settings.theme == "omarchy"));
    h.run_steps(4);
    assert!(h.query_by_label("Wie das System").is_none(), "no scheme switch for Omarchy");
    assert!(h.query_by_label_contains("bestimmt das Omarchy-Theme").is_some(), "a hint instead");

    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let h = open(&engine, OmarchyTheme::at(dir.join("fehlt")));
    assert!(h.query_by_label("Omarchy").is_none(), "no card without an Omarchy theme");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Two apps side by side, one with an Omarchy theme and one without: each shows the welcome for
/// its own theme source, also while the other runs. A process-wide theme directory once let one
/// test reshape the welcome dialog under another test's click (#71).
#[test]
fn each_app_reads_its_own_omarchy_theme() {
    let dir = std::env::temp_dir().join(format!("aiscraft-omarchy-own-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("colors.toml"), "background = \"#1e1e2e\"\nforeground = \"#cdd6f4\"\naccent = \"#89b4fa\"\n").unwrap();
    let open = |omarchy: OmarchyTheme| {
        let e = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
        egui_kittest::Harness::builder()
            .with_size(egui::vec2(1280.0, 800.0))
            .allow_missing_glyphs()
            .build_eframe(move |cc| common::app(cc, &e, None, omarchy.clone()))
    };
    let mut with = open(OmarchyTheme::at(&dir));
    let mut without = open(OmarchyTheme::none());
    for _ in 0..4 {
        with.step();
        without.step();
        assert!(with.query_by_label("Omarchy").is_some(), "the card where the app has a theme");
        assert!(without.query_by_label("Omarchy").is_none(), "no card where it has none");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// An expired AIS.chat session offers "Neu anmelden" in Einstellungen › Dienste, not "Abmelden".
#[test]
fn expired_ais_session_offers_sign_in_again() {
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let engine = Engine::open(Options { data_dir: None, secrets: Some(aiscraft_engine::Secrets::memory()) }).unwrap();
    let valid = std::sync::Arc::new(AtomicBool::new(true));
    let v = valid.clone();
    let base = engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let v = v.clone();
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 1 << 16];
                    let n = sock.read(&mut buf).await.unwrap_or(0);
                    let req = String::from_utf8_lossy(&buf[..n]).to_string();
                    let authed = v.load(Ordering::SeqCst) && req.contains("ais-chat-app.authjs.session-token=good");
                    let (status, ctype, body) = if !authed {
                        ("307 Temporary Redirect\r\nlocation: /login", "text/plain", String::new())
                    } else if req.starts_with("GET /api/auth/session") {
                        ("200 OK", "application/json", r#"{"user":{"firstName":"Ada","lastName":"Lehrerin"},"expires":"2030-01-01"}"#.to_string())
                    } else if req.starts_with("GET / ") {
                        let row = r#"3:{"usedBudget":250,"maxBudget":1000,"models":[{"id":"m-uuid","name":"gpt","displayName":"GPT","priceMetadata":{"type":"text"}}]}"#;
                        ("200 OK", "text/html", format!("<script>self.__next_f.push([1,{}])</script>", serde_json::to_string(&format!("{row}\n")).unwrap()))
                    } else {
                        ("200 OK", "application/json", "{}".to_string())
                    };
                    let _ = sock.write_all(format!("HTTP/1.1 {status}\r\ncontent-type: {ctype}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes()).await;
                });
            }
        });
        format!("http://{addr}")
    });
    engine.call("backend.update", serde_json::json!({"id": "ais-chat", "base_url": base})).unwrap();
    engine.call("backend.login", serde_json::json!({"id": "ais-chat", "secret": "good"})).unwrap();
    // The session runs out on the server.
    valid.store(false, Ordering::SeqCst);
    let _ = engine.call("backend.check", serde_json::json!({"id": "ais-chat"}));
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| {
        s.backend("ais-chat").is_some_and(|b| {
            b.has_secret && matches!(b.status, aiscraft_engine::BackendStatus::SignedOut { .. } | aiscraft_engine::BackendStatus::Failed { .. })
        })
    }));
    let mut h = harness(&engine);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    step_until(&mut h, "the Dienste tab", |h| h.query_by_label("Neu anmelden").is_some());
    assert!(h.query_by_label("Abmelden").is_none(), "no sign-out for an expired session");
    // The buttons of the row keep a gap (the settings rail sets none; it must not leak in).
    let (a, b) = (h.get_by_label("Prüfen").rect(), h.get_by_label("Neu anmelden").rect());
    let gap = if a.min.x > b.max.x { a.min.x - b.max.x } else { b.min.x - a.max.x };
    assert!(gap >= 6.0, "buttons touch: gap {gap}");
    h.get_by_label("Neu anmelden").click();
    step_until(&mut h, "the sign-in dialog", |h| h.query_by_label_contains("Im Browser anmelden").is_some());
}

/// Chats from claude.ai or ChatGPT (#42): the palette opens the dialog, which says how to get
/// the export and that names protection does not apply after the fact. (The file picker itself
/// is a system window; tests never open it, `chat.import` is tested in the engine.)
#[test]
fn import_chats_dialog_explains_the_export_and_names_protection() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run_steps(4);
    h.event(egui::Event::Text("chatgpt".into()));
    h.run_steps(4);
    h.get_by_label("Chats aus claude.ai oder ChatGPT übernehmen").click();
    step_until(&mut h, "the import dialog", |h| h.query_by_label("Exportdatei wählen …").is_some());
    assert!(h.query_by_label_contains("wirkt nicht rückwirkend").is_some());
    click_until(&mut h, "Abbrechen", "the dialog closes", |h| h.query_by_label("Exportdatei wählen …").is_none());
    // Also in the settings, under Dienste.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Comma);
    step_until(&mut h, "the Dienste tab", |h| h.query_by_label("Chats aus claude.ai oder ChatGPT übernehmen …").is_some());
}

/// „Neu in Version X“ (#153): from the palette, with the notes of every version up to this one;
/// Esc closes it and counts as seen, so it does not come back by itself; „Alles klar“ too.
#[test]
fn whats_new_opens_from_the_palette_and_closes_as_seen() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run_steps(4);
    h.event(egui::Event::Text("was ist neu".into()));
    h.run_steps(4);
    h.get_by_label("Was ist neu").click();
    step_until(&mut h, "the dialog opens", |h| h.query_by_label_contains("Neu in Version").is_some() && h.query_by_label("Alles klar").is_some());
    assert!(h.query_by_label("Version 0.2.0").is_some(), "older versions are listed too");
    h.key_press(egui::Key::Escape);
    step_until(&mut h, "Esc closes it", |h| h.query_by_label("Alles klar").is_none());
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.whats_new.is_none()), "closing counts as seen");
    h.run_steps(6);
    assert!(h.query_by_label("Alles klar").is_none(), "it does not come back by itself");
    // Opened again (as after an update), „Alles klar“ closes it.
    engine.call("app.whats_new", serde_json::json!({})).unwrap();
    step_until(&mut h, "opens again", |h| h.query_by_label("Alles klar").is_some());
    click_until(&mut h, "Alles klar", "the dialog closes", |h| h.query_by_label("Alles klar").is_none());
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.whats_new.is_none()));
}

/// A quick entry (#35) opens a new chat but keeps a draft typed before.
#[test]
fn quick_entry_keeps_the_draft() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    h.get_by_label("Stundenentwurf").click();
    let has_draft = |h: &egui_kittest::Harness<'static, AisCraftApp>| {
        h.query_all(egui_kittest::kittest::By::new().predicate(|n| n.value().is_some_and(|v| v.contains("Stundenentwurf für Klasse 7")))).next().is_some()
    };
    step_until(&mut h, "the starter fills the composer", has_draft);
    engine.call("chat.quick_ask", serde_json::json!({})).unwrap();
    step_until(&mut h, "the quick entry is taken", |_| engine.state().quick.is_some());
    h.run_steps(6);
    assert!(has_draft(&h), "the draft is still in the composer");
}

/// „Teilen“ (#60) opens a dialog with the two ways. „Gemeinsam bearbeiten“ without KI-CollabHub
/// (#269) points to the connector settings; „Bereitstellen“ lists exactly the files of
/// the artifact's kind.
#[test]
fn share_dialog_has_two_ways_and_the_files_of_the_kind() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let sheet = serde_json::json!({"title": "Brüche", "tasks": [{"type": "true_false", "prompt": "Zwei Viertel sind ein Halb.", "answer": true}]});
    engine.call("worksheet.create", serde_json::json!({"worksheet": sheet})).unwrap();
    let mut h = harness(&engine);
    click_until(&mut h, "Teilen", "the share dialog opens", |h| h.query_by_label("Bereitstellen").is_some());
    assert!(h.query_by_label("Gemeinsam bearbeiten").is_some(), "both ways as cards");
    assert!(h.query_by_label("Beitreten").is_none(), "joining is not part of sharing");
    click_until(&mut h, "Gemeinsam bearbeiten", "the way is chosen", |h| chosen(h, "Gemeinsam bearbeiten"));
    assert!(h.query_by_label("KI-CollabHub verbinden").is_some(), "no CollabHub: a link to the settings");
    assert!(h.query_by_label("Teilen starten").is_none() && h.query_by_label("Server in den Einstellungen eintragen").is_none(), "no relay any more");
    click_until(&mut h, "Bereitstellen", "the files show", |h| h.query_by_label("Arbeitsblatt als PDF").is_some());
    for f in ["Arbeitsblatt als PDF", "Lösungsblatt als PDF", "Arbeitsblatt als Word", "Lösungsblatt als Word"] {
        assert!(h.query_by_label(f).is_some(), "worksheet: {f}");
    }
    for other in ["HTML-Datei", "Word (DOCX)", "Markdown", "H5P-Datei (.h5p)"] {
        assert!(h.query_by_label(other).is_none(), "worksheet: no {other}");
    }
    click_until(&mut h, "Fertig", "the dialog closes", |h| h.query_by_label("Bereitstellen").is_none());

    // A whiteboard: a picture (PNG) and the outline as PDF.
    let board = engine.call("artifact.create", serde_json::json!({"kind": "board", "content": "# Wald\n- Bäume"})).unwrap()["id"].as_str().unwrap().to_string();
    step_until(&mut h, "the whiteboard opens", |_| engine.state().open_artifact.as_deref() == Some(board.as_str()));
    h.run_steps(6);
    click_until(&mut h, "Teilen", "the share dialog opens", |h| h.query_by_label("Bereitstellen").is_some());
    click_until(&mut h, "Bereitstellen", "the files show", |h| h.query_by_label("Bild (PNG)").is_some());
    assert!(h.query_by_label("PDF").is_some(), "whiteboard: the outline as PDF");
    for other in ["Arbeitsblatt als PDF", "Word (DOCX)", "Markdown", "HTML-Datei"] {
        assert!(h.query_by_label(other).is_none(), "whiteboard: no {other}");
    }
    click_until(&mut h, "Fertig", "the dialog closes", |h| h.query_by_label("Bereitstellen").is_none());

    // A document: Word, PDF and Markdown; the settings link leads to the connectors.
    let doc = engine.call("artifact.create", serde_json::json!({"kind": "document", "content": "# Elternbrief"})).unwrap()["id"].as_str().unwrap().to_string();
    step_until(&mut h, "the document opens", |_| engine.state().open_artifact.as_deref() == Some(doc.as_str()));
    h.run_steps(6);
    click_until(&mut h, "Teilen", "the share dialog opens", |h| h.query_by_label("Bereitstellen").is_some());
    click_until(&mut h, "Bereitstellen", "the files show", |h| h.query_by_label("Word (DOCX)").is_some());
    assert!(h.query_by_label("PDF").is_some() && h.query_by_label("Markdown").is_some());
    assert!(h.query_by_label("Arbeitsblatt als PDF").is_none() && h.query_by_label("HTML-Datei").is_none());
    click_until(&mut h, "Gemeinsam bearbeiten", "the way is chosen", |h| h.query_by_label("KI-CollabHub verbinden").is_some());
    click_until(&mut h, "KI-CollabHub verbinden", "the settings open", |h| h.query_by_label("+ Konnektor hinzufügen").is_some());
    assert!(h.query_by_label("Bereitstellen").is_none(), "the share dialog made way for the settings");
}

/// Joining with a code (#60) is reachable without one's own artifact: from the start page and
/// from the command palette; the code goes to `collab.join`.
#[test]
fn joining_is_reachable_from_the_start_page_and_the_palette() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    let dialog = |h: &egui_kittest::Harness<'static, AisCraftApp>| h.query_by_label_contains("Hier einfügen").is_some();
    h.get_by_label("Mit Code beitreten").scroll_to_me();
    h.run_steps(4);
    click_until(&mut h, "Mit Code beitreten", "the join dialog opens from the start page", dialog);
    h.event(egui::Event::Text("ABCDE-FGHJK".into()));
    h.run_steps(4);
    assert!(h.query_by_label_contains("Ein ganzer Link geht auch ohne").is_some(), "no server: says what a code needs");
    click_until(&mut h, "Beitreten", "the code goes to the engine", |_| {
        engine.state().notices.iter().any(|n| n.text.contains("Kein Server für die Zusammenarbeit"))
    });
    step_until(&mut h, "the dialog closes", |h| !dialog(h));

    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
    h.run_steps(4);
    h.event(egui::Event::Text("mit code beitreten".into()));
    h.run_steps(4);
    h.key_press(egui::Key::Enter);
    step_until(&mut h, "the join dialog opens from the palette", dialog);
}

/// A local OpenAI-compatible server that lists one model and never answers a chat request, so
/// the answer stays „on its way“; the engine is set up to use it.
fn waiting_backend(engine: &Engine) {
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let url = engine.block_on(async {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                tokio::spawn(async move {
                    let mut chunk = vec![0u8; 1 << 16];
                    let k = sock.read(&mut chunk).await.unwrap_or(0);
                    if chunk[..k].starts_with(b"GET") {
                        let body = r#"{"data":[{"id":"m"}]}"#;
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(300)).await;
                });
            }
        });
        format!("http://{addr}/v1")
    });
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
}

/// While an answer is on its way the chat shows a waiting animation with „Denkt nach …“; the
/// setting in Einstellungen › Darstellung picks one, and „Schlicht“ shows the spinner instead.
#[test]
fn wait_animation_follows_the_setting() {
    use egui_kittest::kittest::By;
    use serde_json::json;
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    waiting_backend(&engine);
    let (tx, rx) = std::sync::mpsc::channel::<aiscraft_ui::UiRequest>();
    let e = engine.clone();
    let mut rx = Some(rx);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, rx.take(), OmarchyTheme::none()));
    h.run_steps(4);
    if let Some(later) = h.query_by_label("Später") {
        later.click();
        h.run_steps(4);
    }
    engine.dispatch("chat.send", json!({"text": "Hallo"}));
    let animation = |h: &egui_kittest::Harness<'static, AisCraftApp>| h.query_by_label_contains("Warte-Animation:").is_some();
    let spinner = |h: &egui_kittest::Harness<'static, AisCraftApp>| h.query(By::new().role(egui::accesskit::Role::ProgressIndicator)).is_some();
    step_until(&mut h, "a waiting animation (Abwechselnd) shows", |h| animation(h) && h.query_by_label("Denkt nach …").is_some());
    assert!(!spinner(&h), "no spinner with an animation");

    // Einstellungen › Darstellung: pick the pencil.
    let (reply, _r) = std::sync::mpsc::channel();
    tx.send(aiscraft_ui::UiRequest::Show { what: "appearance".into(), reply }).unwrap();
    step_until(&mut h, "the appearance tab opens", |h| h.query_by_label("Warte-Animation").is_some());
    let combo = By::new().role(egui::accesskit::Role::ComboBox);
    step_until(&mut h, "the choice of animation is there", |h| h.query(combo.clone()).is_some());
    h.get(combo.clone()).scroll_to_me();
    h.run_steps(6);
    for _ in 0..5 {
        if h.query_by_label("Bleistift").is_some() {
            break;
        }
        h.get(combo.clone()).click();
        h.run_steps(4);
    }
    click_until(&mut h, "Bleistift", "the pencil is chosen", |_| engine.state().settings.wait_animation == "pencil");
    step_until(&mut h, "the preview and the chat show the pencil", |h| {
        h.query_by_label("Vorschau: Bleistift").is_some() && h.query_by_label("Warte-Animation: Bleistift").is_some()
    });

    // Schlicht: the spinner, no animation, the familiar words.
    engine.call("settings.set", json!({"key": "wait_animation", "value": "plain"})).unwrap();
    step_until(&mut h, "Schlicht shows the spinner", |h| spinner(h) && !animation(h) && h.query_by_label("Denkt nach …").is_some());
}

/// A click at `pos` (press and release), as a person does it.
fn click_at(h: &mut egui_kittest::Harness<'static, AisCraftApp>, pos: egui::Pos2) {
    h.event(egui::Event::PointerMoved(pos));
    h.run_steps(2);
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
    h.run_steps(1);
    h.event(egui::Event::PointerButton { pos, button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
    h.run_steps(4);
}

/// Windows that open close with an X and with a click beside them: every dialog has a „Schließen“
/// X in its corner and closes on a click on the darkened backdrop; the handbook (a window of its
/// own) closes on a click beside it and on Esc, and a click inside keeps it open.
#[test]
fn windows_close_with_an_x_and_a_click_beside_them() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    // An empty spot right of the content, outside every dialog and the handbook.
    let beside = egui::pos2(1272.0, 300.0);
    let open_import = |h: &mut egui_kittest::Harness<'static, AisCraftApp>| {
        h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::K);
        h.run_steps(4);
        h.event(egui::Event::Text("chatgpt".into()));
        h.run_steps(4);
        h.get_by_label("Chats aus claude.ai oder ChatGPT übernehmen").click();
        step_until(h, "the import dialog", |h| h.query_by_label("Exportdatei wählen …").is_some());
    };
    // A dialog: the X in its corner.
    open_import(&mut h);
    let x = h.get_by_label("Schließen").rect();
    let dialog = h.get_by_label("Exportdatei wählen …").rect();
    assert!(x.min.y < dialog.min.y, "the X sits at the top: {x:?}");
    click_until(&mut h, "Schließen", "the X closes the dialog", |h| h.query_by_label("Exportdatei wählen …").is_none());
    // A dialog: a click beside it.
    open_import(&mut h);
    click_at(&mut h, beside);
    step_until(&mut h, "a click beside the dialog closes it", |h| h.query_by_label("Exportdatei wählen …").is_none());
    // The handbook: a click inside keeps it open, a click beside it closes it.
    h.key_press(egui::Key::F1);
    step_until(&mut h, "the handbook", |h| h.query_all_by_label("Erste Schritte").next().is_some());
    let inside = h.query_all_by_label("Erste Schritte").next().map(|n| n.rect().center()).unwrap();
    click_at(&mut h, egui::pos2(inside.x, inside.y));
    assert!(h.query_all_by_label("Erste Schritte").next().is_some(), "a click inside keeps the handbook open");
    click_at(&mut h, beside);
    step_until(&mut h, "a click beside the handbook closes it", |h| h.query_all_by_label("Erste Schritte").next().is_none());
    // Esc closes it too.
    h.key_press(egui::Key::F1);
    step_until(&mut h, "the handbook again", |h| h.query_all_by_label("Erste Schritte").next().is_some());
    h.key_press(egui::Key::Escape);
    step_until(&mut h, "Esc closes the handbook", |h| h.query_all_by_label("Erste Schritte").next().is_none());
}

/// A local OpenAI-compatible server whose first chat request fails with HTTP `status`; later
/// requests are answered „Wieder da.“. The engine is set up to use it.
fn failing_once_backend(engine: &Engine, status: u16) {
    use serde_json::json;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let url = engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let failed = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let failed = failed.clone();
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
                    if buf.starts_with(b"GET") {
                        let body = r#"{"data":[{"id":"m"}]}"#;
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    if !failed.swap(true, std::sync::atomic::Ordering::SeqCst) {
                        let body = r#"{"error":{"message":"Etwas ging schief"}}"#;
                        let head =
                            format!("HTTP/1.1 {status} X\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    let c = json!({"choices":[{"delta":{"content": "Wieder da."}}]});
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    let _ = sock.write_all(format!("data: {c}\n\ndata: [DONE]\n\n").as_bytes()).await;
                });
            }
        });
        format!("http://{addr}/v1")
    });
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
}

/// #147: an answer that failed before anything ran (503) shows „Erneut versuchen“ at the error,
/// which sends the request again; an invalid request (400) shows no button but what to change.
#[test]
fn retry_button_at_an_error_only_when_sending_again_may_help() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    failing_once_backend(&engine, 503);
    assert!(engine.call("chat.send", serde_json::json!({"text": "Hallo"})).is_err());
    let mut h = harness(&engine);
    h.run_steps(6);
    // #195: the cause in one sentence, the service's words under „Details“.
    assert!(h.query_by_label_contains("Das Modell kann gerade nicht antworten.").is_some(), "the cause in one sentence");
    assert!(h.query_by_label_contains("Etwas ging schief").is_none(), "the details stay folded");
    h.get_by_label("Details").click();
    h.run_steps(4);
    assert!(h.query_by_label_contains("Etwas ging schief").is_some(), "the error is shown under Details");
    assert!(h.query_by_label("Anderes Modell wählen").is_none(), "one action only");
    click_until(&mut h, "Erneut versuchen", "the request is sent again", |_| {
        engine.state().messages.last().is_some_and(|m| m.content == "Wieder da." && m.error.is_none())
    });
    h.run_steps(6);
    assert!(h.query_by_label_contains("Wieder da.").is_some());
    assert!(h.query_by_label("Erneut versuchen").is_none(), "no error, no button");

    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    failing_once_backend(&engine, 400);
    assert!(engine.call("chat.send", serde_json::json!({"text": "Hallo"})).is_err());
    let mut h = harness(&engine);
    h.run_steps(6);
    assert!(h.query_by_label_contains("Der Dienst hat die Anfrage so nicht angenommen.").is_some(), "the cause in one sentence");
    assert!(h.query_by_label_contains("Bitte die Anfrage ändern").is_some(), "it says what to change");
    assert!(h.query_by_label("Erneut versuchen").is_none(), "an invalid request is not sent again");
    assert!(h.query_by_label("Anderes Modell wählen").is_some(), "#195: another model is the one action");
}

/// Jan: „mehrere Seitenleisten wie in Buzz“. Two contents are two tabs on top of the panel: a
/// click brings the other one to the front, its X closes it, and with one tab left the row goes.
#[test]
fn contents_in_the_side_panel_are_tabs() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let a = engine.call("artifact.create", serde_json::json!({"kind": "document", "title": "Elternbrief", "content": "Liebe Eltern"})).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    engine.call("artifact.create", serde_json::json!({"kind": "board", "title": "Ideensammlung"})).unwrap();
    let mut h = harness(&engine);
    settled(&mut h, "Elternbrief schließen");
    assert!(h.query_by_label("Ideensammlung schließen").is_some(), "both tabs show");
    h.get_by_label("Tab Elternbrief").click();
    h.run_steps(4);
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.open_artifact.as_deref() == Some(a.as_str())), "the click brings it to the front");
    h.run_steps(4);
    h.get_by_label("Ideensammlung schließen").click();
    h.run_steps(4);
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.panel.tabs.len() == 1), "its X closes the tab");
    h.run_steps(6);
    assert!(h.query_by_label("Elternbrief schließen").is_none(), "one tab: no tab row");
}
