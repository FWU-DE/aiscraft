//! UI behaviour of features taken from Nod (AGENTS.md §5), driven headless through egui's
//! accessibility tree (no window, no focus).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use aiscraft_engine::{Engine, Options};
use aiscraft_ui::AisCraftApp;
use aiscraft_ui::theme::OmarchyTheme;
use common::{click_until, step_until};
use egui_kittest::kittest::{NodeT, Queryable};
use serde_json::json;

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

/// A local OpenAI-compatible server: answers to the task's prompt („Prüfe den Elternbrief“) wait for `release`, the rest come
/// at once.
fn gated_backend(engine: &Engine, release: Arc<AtomicBool>) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let release = release.clone();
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
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    let text = if req.contains("Prüfe den Elternbrief") {
                        while !release.load(Ordering::SeqCst) {
                            tokio::time::sleep(std::time::Duration::from_millis(5)).await;
                        }
                        "Der Elternbrief ist geprüft, zwei Tippfehler sind korrigiert."
                    } else {
                        "Gern."
                    };
                    let c = json!({"choices":[{"delta":{"content": text}}]});
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    let _ = sock.write_all(format!("data: {c}\n\ndata: [DONE]\n\n").as_bytes()).await;
                });
            }
        });
        format!("http://{addr}/v1")
    })
}

/// #69: a started task shows in the status line above the composer (a click opens its chat) and
/// leaves it when it ends; its result is a compact card whose „Details“ opens the task's chat.
#[test]
fn running_task_in_the_status_line_and_result_card() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let release = Arc::new(AtomicBool::new(false));
    let url = gated_backend(&engine, release.clone());
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let origin = engine.state().current.clone().unwrap();
    let mut h = harness(&engine);

    let task =
        engine.call("task.start", json!({"title": "Elternbrief prüfen", "instructions": "Prüfe den Elternbrief"})).unwrap()["id"].as_str().unwrap().to_string();
    // #224: the open task with what it does right now (here nothing known yet).
    let line = "Elternbrief prüfen · arbeitet …";
    step_until(&mut h, "the task shows in the status line", |h| h.query_by_label(line).is_some());
    assert!(h.query_by_label("+1").is_none(), "no count for a single task");
    // #196: under „Aufgaben“ in the sidebar with where it stands.
    step_until(&mut h, "the task in the sidebar", |h| h.query_by_label("Elternbrief prüfen · arbeitet").is_some());
    let t = task.clone();
    click_until(&mut h, line, "the status line opens the task's chat", |_| engine.state().current.as_deref() == Some(t.as_str()));
    engine.call("chat.open", json!({"id": origin})).unwrap();

    release.store(true, Ordering::SeqCst);
    step_until(&mut h, "the task leaves the status line", |h| h.query_by_label(line).is_none() && engine.state().running.is_empty());
    step_until(&mut h, "the result card", |h| h.query_by_label("Aufgabe „Elternbrief prüfen“ ist fertig").is_some() && h.query_by_label("Details").is_some());
    assert!(h.query_by_label_contains("zwei Tippfehler").is_some(), "one line of the result");
    let t = task.clone();
    click_until(&mut h, "Details", "Details opens the task's chat", |_| engine.state().current.as_deref() == Some(t.as_str()));

    // #196: finished, it is folded up under „Erledigt“; a click jumps to its result in the chat it came from.
    step_until(&mut h, "finished tasks folded up", |h| h.query_by_label("Erledigt (1)").is_some() && h.query_by_label("Elternbrief prüfen · fertig").is_none());
    click_until(&mut h, "Erledigt (1)", "the finished tasks unfold", |h| h.query_by_label("Elternbrief prüfen · fertig").is_some());
    let o = origin.clone();
    click_until(&mut h, "Elternbrief prüfen · fertig", "a finished task opens its result", |_| {
        let s = engine.state();
        s.current.as_deref() == Some(o.as_str()) && s.focus_message.is_some()
    });
}

/// #224 (Nod 0.10.17): with two open tasks the newest comes first and „+1“ counts the other;
/// the count opens the list of all, and a click there opens that task's chat.
#[test]
fn open_tasks_count_and_list() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let release = Arc::new(AtomicBool::new(false));
    let url = gated_backend(&engine, release.clone());
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    let mut h = harness(&engine);
    let first =
        engine.call("task.start", json!({"title": "Elternbrief prüfen", "instructions": "Prüfe den Elternbrief"})).unwrap()["id"].as_str().unwrap().to_string();
    std::thread::sleep(std::time::Duration::from_millis(5));
    engine.call("task.start", json!({"title": "Noten eintragen", "instructions": "Prüfe den Elternbrief und trage die Noten ein"})).unwrap();
    let (older, newer) = ("Elternbrief prüfen · arbeitet …", "Noten eintragen · arbeitet …");
    step_until(&mut h, "the newest task first, with a count", |h| {
        h.query_by_label(newer).is_some() && h.query_by_label("+1").is_some() && h.query_by_label(older).is_none()
    });
    click_until(&mut h, "+1", "the list of all open tasks", |h| h.query_by_label(older).is_some());
    click_until(&mut h, older, "a task in the list opens its chat", |_| engine.state().current.as_deref() == Some(first.as_str()));
    release.store(true, Ordering::SeqCst);
    step_until(&mut h, "the line goes with the tasks", |h| h.query_by_label("+1").is_none() && engine.state().running.is_empty());
}

/// #148: a skill's card on „Fähigkeiten“ opens „Frühere Fassungen“; „Wiederherstellen“ brings an
/// earlier version back and keeps the one it replaced, „Zurück“ returns to the list.
#[test]
fn skill_history_restores_an_earlier_version() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let id = engine.call("skill.create", json!({"title": "Elternbrief schreiben", "when": "Elternbrief", "steps": "1. Entwurf"})).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    engine.call("skill.update", json!({"id": id, "steps": "1. Anlass klären\n2. Entwurf als Dokument"})).unwrap();
    engine.call("settings.set", json!({"key": "look_chosen", "value": true})).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let e = engine.clone();
    let mut rx = Some(rx);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, rx.take(), OmarchyTheme::none()));
    h.run_steps(4);
    let (reply, _r) = std::sync::mpsc::channel();
    tx.send(aiscraft_ui::UiRequest::Show { what: "skills".into(), reply }).unwrap();
    step_until(&mut h, "the skill's card", |h| h.query_by_label("Elternbrief schreiben").is_some());
    // The list of skills is at the end of the tab: scroll it into view.
    h.event(egui::Event::PointerMoved(egui::pos2(700.0, 400.0)));
    for _ in 0..10 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -400.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
    step_until(&mut h, "the skill's card in view", |h| h.query_by_label("Frühere Fassungen").is_some_and(|n| n.rect().bottom() < 780.0));
    click_until(&mut h, "Frühere Fassungen", "the history opens", |h| h.query_by_label("Wiederherstellen").is_some());
    assert!(h.query_by_label_contains("1. Entwurf").is_some(), "the earlier steps are shown");
    assert!(h.query_by_label("Von dir bearbeitet").is_some(), "who made it");
    let current = |e: &Engine| e.state().skills.iter().find(|s| s.id == id).map(|s| s.steps.clone()).unwrap_or_default();
    click_until(&mut h, "Wiederherstellen", "the earlier version is back", |_| current(&engine) == "1. Entwurf");
    step_until(&mut h, "the replaced version stays in the list", |h| h.query_all_by_label("Wiederherstellen").count() == 2);
    assert!(h.query_by_label("Wiederhergestellt").is_none(), "the current version is not in the list");
    click_until(&mut h, "Zurück", "back on „Fähigkeiten“", |h| h.query_by_label("+ Vorgehen anlegen").is_some());
}

/// #193: „Vorgehen einfügen“ on „Fähigkeiten“ reads a pasted skill (here a SKILL.md written for
/// another assistant), shows how it will be kept, and saves it only on „Speichern“, as the
/// person's own.
#[test]
fn a_pasted_skill_is_shown_before_it_is_saved() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    engine.call("settings.set", json!({"key": "look_chosen", "value": true})).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let e = engine.clone();
    let mut rx = Some(rx);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, rx.take(), OmarchyTheme::none()));
    h.run_steps(4);
    let (reply, _r) = std::sync::mpsc::channel();
    tx.send(aiscraft_ui::UiRequest::Show { what: "skills".into(), reply }).unwrap();
    step_until(&mut h, "the skills tab", |h| h.query_by_label("Vorgehen einfügen").is_some());
    h.event(egui::Event::PointerMoved(egui::pos2(700.0, 400.0)));
    for _ in 0..10 {
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -400.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(2);
    }
    click_until(&mut h, "Vorgehen einfügen", "the paste dialog", |h| h.query_by_label("Vorschau").is_some());
    let md = "---\nname: elternbrief\ndescription: Wenn ein Elternbrief gebraucht wird\n---\n1. Anlass klären\n2. Entwurf";
    let field = || egui_kittest::kittest::By::new().role(egui::accesskit::Role::MultilineTextInput);
    // The paste dialog's field is the one right above its „Vorschau“ (the composer is one too).
    let in_dialog = |h: &egui_kittest::Harness<'static, AisCraftApp>| {
        let button = h.get_by_label("Vorschau").rect();
        h.query_all(field()).map(|n| n.rect()).find(|r| r.bottom() <= button.top() && (r.left() - button.left()).abs() < 12.0).unwrap()
    };
    let r = in_dialog(&h);
    h.query_all(field()).find(|n| n.rect() == r).unwrap().focus();
    h.run_steps(2);
    let r = in_dialog(&h);
    h.query_all(field()).find(|n| n.rect() == r).unwrap().type_text(md);
    h.run_steps(3);
    click_until(&mut h, "Vorschau", "the preview", |h| h.query_by_label("So wird das Vorgehen gespeichert").is_some());
    assert!(h.query_by_label("Wann: Wenn ein Elternbrief gebraucht wird").is_some(), "„when“ from the description");
    assert!(engine.state().skills.is_empty(), "nothing saved before „Speichern“");
    click_until(&mut h, "Speichern", "saved", |_| !engine.state().skills.is_empty());
    let sk = engine.state().skills[0].clone();
    assert_eq!((sk.title.as_str(), sk.steps.as_str()), ("elternbrief", "1. Anlass klären\n2. Entwurf"));
    assert!(sk.own(), "a pasted skill is the person's own");
}

/// #199: a bot made in its dialog shows under „Bots“; „Senden an“ under an answer passes the
/// answer to it while the chat stays open, „Gesendet an …“ then opens the bot's chat, whose
/// header carries the bot's chip.
#[test]
fn a_bot_takes_an_answer_from_another_chat() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let url = gated_backend(&engine, Arc::new(AtomicBool::new(true)));
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let origin = engine.state().current.clone().unwrap();
    engine.call("settings.set", json!({"key": "look_chosen", "value": true})).unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    let e = engine.clone();
    let mut rx = Some(rx);
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, rx.take(), OmarchyTheme::none()));
    h.run_steps(4);

    // The dialog: a name, the open chat's model is chosen already.
    let (reply, _r) = std::sync::mpsc::channel();
    tx.send(aiscraft_ui::UiRequest::Show { what: "bot_new".into(), reply }).unwrap();
    step_until(&mut h, "the bot dialog", |h| h.query_by_label("Neuer Bot").is_some() && h.query_by_label("Anweisungen").is_some());
    let field = || egui_kittest::kittest::By::new().role(egui::accesskit::Role::TextInput);
    let below_name = |h: &egui_kittest::Harness<'static, AisCraftApp>| {
        let name = h.get_by_label("Name").rect();
        h.query_all(field()).map(|n| n.rect()).filter(|r| r.top() >= name.bottom() - 1.0).min_by(|a, b| a.top().total_cmp(&b.top())).unwrap()
    };
    let r = below_name(&h);
    h.query_all(field()).find(|n| n.rect() == r).unwrap().focus();
    h.run_steps(2);
    let r = below_name(&h);
    h.query_all(field()).find(|n| n.rect() == r).unwrap().type_text("Klassenfahrt");
    h.run_steps(3);
    click_until(&mut h, "Speichern", "the bot is made", |_| engine.state().bots.len() == 1);
    let bot = engine.state().bots[0].clone();
    assert_eq!((bot.name.as_str(), bot.model_id.as_str()), ("Klassenfahrt", "m"));
    step_until(&mut h, "the bot under „Bots“", |h| h.query_by_label("Klassenfahrt").is_some());

    // „Senden an“ under the answer in the other chat.
    engine.call("chat.open", json!({"id": origin})).unwrap();
    click_until(&mut h, "Senden an", "the bots to send to", |h| h.query_all_by_label("Klassenfahrt").count() >= 2);
    // The menu's entry is drawn last, above the sidebar's row.
    h.query_all_by_label("Klassenfahrt").last().unwrap().click();
    let conv = bot.conversation_id.clone();
    step_until(&mut h, "sent", |h| {
        h.query_by_label("Gesendet an Klassenfahrt").is_some()
            && engine.state().conversation(&conv).is_some_and(|c| c.updated_at > 0)
            && !engine.state().is_generating(&conv)
    });
    assert_eq!(engine.state().current.as_deref(), Some(origin.as_str()), "the chat stays open");
    let c = conv.clone();
    click_until(&mut h, "Gesendet an Klassenfahrt", "the bot's chat opens", |_| engine.state().current.as_deref() == Some(c.as_str()));
    step_until(&mut h, "the bot's chip and both messages", |h| h.query_by_label("Bot: Klassenfahrt").is_some() && engine.state().messages.len() == 2);
    assert_eq!(engine.state().messages[1].content, "Gern.");

    // #226 (Nod v0.11.1): „Entfernen“ at the bottom of its settings says what happens first;
    // its schedule goes, its chat stays.
    engine.call("schedule.create", json!({"title": "Packliste", "prompt": "Erinnern", "cron": "0 7 * * 1"})).unwrap();
    let (reply, _r) = std::sync::mpsc::channel();
    tx.send(aiscraft_ui::UiRequest::Show { what: format!("bot:{}", bot.id), reply }).unwrap();
    step_until(&mut h, "the bot's settings", |h| h.query_by_label("Entfernen").is_some());
    click_until(&mut h, "Entfernen", "what removing does", |h| h.query_by_label_contains("Sein Zeitplan „Packliste“ wird gelöscht").is_some());
    let node = h.get_by_label_contains("entfernen?");
    let a = node.accesskit_node();
    let text = a.label().or_else(|| a.value()).unwrap_or_default().to_string();
    assert!(text.contains("Bot „Klassenfahrt“ entfernen?") && text.contains("Chat und seine Dateien bleiben"), "{text}");
    assert!(engine.state().bots.len() == 1, "nothing happens before the confirmation");
    click_until(&mut h, "Entfernen", "the bot is removed", |_| engine.state().bots.is_empty());
    assert!(engine.state().schedules.is_empty(), "its schedule is deleted");
    assert!(engine.state().conversation(&conv).is_some(), "its chat stays");
}

/// #293 (as Nod v0.11.2): „@“ offers the bots, the composer says where the message goes, the
/// bot's result stands in this chat under its name, and „Antworten“ writes to it again.
#[test]
fn a_bot_is_asked_from_any_chat() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let release = Arc::new(AtomicBool::new(false));
    let url = gated_backend(&engine, release.clone());
    let id = engine.call("backend.add", json!({"kind": "openai", "base_url": url, "name": "Test"})).unwrap()["id"].as_str().unwrap().to_string();
    engine.call("backend.check", json!({"id": id})).unwrap();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("bot.create", json!({"name": "Eltern Briefe"})).unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Hallo"})).unwrap();
    let here = engine.state().current.clone().unwrap();
    let mut h = harness(&engine);

    let composer = |h: &egui_kittest::Harness<'static, AisCraftApp>| {
        let r = h.query_all_by_role(egui::accesskit::Role::MultilineTextInput).last().unwrap().rect();
        h.query_all_by_role(egui::accesskit::Role::MultilineTextInput).find(|n| n.rect() == r).unwrap().focus();
    };
    composer(&h);
    h.run_steps(2);
    h.event(egui::Event::Text("@el".into()));
    step_until(&mut h, "the bot is offered", |h| h.query_by_label("@Eltern Briefe").is_some());
    let goes = "Geht an Eltern Briefe (Test · m), mit den letzten Nachrichten dieses Chats.";
    click_until(&mut h, "@Eltern Briefe", "where the message goes", |h| h.query_by_label(goes).is_some());
    h.run_steps(3);
    h.event(egui::Event::Text("Prüfe den Elternbrief".into()));
    h.run_steps(2);
    let enter = |h: &mut egui_kittest::Harness<'static, AisCraftApp>| {
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
    };
    enter(&mut h);
    step_until(&mut h, "handed over", |h| engine.state().messages.len() == 3 && h.query_by_label(goes).is_none());

    // While the bot works nothing more goes to it: the text stays, with the reason.
    h.event(egui::Event::Text("@Eltern Briefe und noch etwas".into()));
    step_until(&mut h, "why not now", |h| h.query_by_label_contains("arbeitet noch").is_some());
    enter(&mut h);
    assert_eq!(engine.state().messages.len(), 3, "not sent");
    assert!(h.query_by_label_contains("arbeitet noch").is_some(), "the text is still there");
    release.store(true, Ordering::SeqCst);
    step_until(&mut h, "the result under the bot's name", |h| {
        engine.state().messages.len() == 4 && h.query_by_label("Antworten").is_some() && h.query_by_label_contains("zwei Tippfehler").is_some()
    });
    step_until(&mut h, "free again", |h| h.query_by_label(goes).is_some());
    enter(&mut h);
    step_until(&mut h, "the second result", |_| engine.state().messages.len() == 6 && engine.state().running.is_empty());
    assert_eq!(engine.state().current.as_deref(), Some(here.as_str()));

    // „Antworten“ puts the name into the field.
    step_until(&mut h, "both results", |h| h.query_all_by_label("Antworten").count() == 2);
    // While the chat still scrolls to its end the button lies below the visible part, and a click
    // there would hit the composer's „Erstellen“: click only where the button can be seen.
    let reply = |h: &egui_kittest::Harness<'static, AisCraftApp>| h.query_all_by_label("Antworten").last().map(|n| n.rect());
    let mut last = None;
    for _ in 0..500 {
        let field = h.query_all_by_role(egui::accesskit::Role::MultilineTextInput).last().unwrap().rect();
        let now = reply(&h).filter(|r| r.bottom() < field.top());
        if now.is_some() && now == last {
            break;
        }
        last = now;
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert!(last.is_some(), "the answer scrolls into view: {}", common::screen(&h));
    h.query_all_by_label("Antworten").last().unwrap().click();
    step_until(&mut h, "the bot is addressed", |h| h.query_by_label(goes).is_some());
    assert!(h.query_by_label("Neu erzeugen (Strg+R)").is_none(), "this chat's model does not answer for the bot");
}

/// #290 (as Nod v0.11.3): a note the app is not sure of waits in Einstellungen › Gedächtnis until
/// the owner decides, and the search narrows the list.
#[test]
fn an_unsure_note_is_decided_in_the_settings() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    engine.call("settings.set", json!({"key": "look_chosen", "value": true})).unwrap();
    // No service is chosen, so no model may compare the notes: the owner is asked.
    for text in ["Eva macht die Rechnungen", "Bob macht jetzt die Rechnungen", "Die 7b hat dienstags Sport"] {
        engine.call("memory.add", json!({"text": text})).unwrap();
    }
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.memory.iter().any(|n| n.maybe_replaces.is_some())));
    let (tx, rx) = std::sync::mpsc::channel();
    let (e, mut rx) = (engine.clone(), Some(rx));
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, rx.take(), OmarchyTheme::none()));
    h.run_steps(4);
    let (reply, _r) = std::sync::mpsc::channel();
    tx.send(aiscraft_ui::UiRequest::Show { what: "memory".into(), reply }).unwrap();
    step_until(&mut h, "the question", |h| h.query_by_label("Nein, beide behalten").is_some());
    click_until(&mut h, "Nein, beide behalten", "the question is gone", |h| h.query_by_label("Nein, beide behalten").is_none());
    assert!(engine.state().memory.iter().all(|n| n.maybe_replaces.is_none() && !n.archived));
    assert!(h.query_by_label("•  Eva macht die Rechnungen").is_some());

    h.get_all_by_role(egui::accesskit::Role::TextInput).last().unwrap().focus();
    h.run_steps(2);
    h.get_all_by_role(egui::accesskit::Role::TextInput).last().unwrap().type_text("7b");
    step_until(&mut h, "only the fitting note", |h| {
        h.query_by_label("•  Die 7b hat dienstags Sport").is_some() && h.query_by_label("•  Eva macht die Rechnungen").is_none()
    });
}
