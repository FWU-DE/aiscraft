//! Quality gate (layout), AGENTS.md §6: the main views, headless, at 100 % (1280×800) and 150 %
//! (1333×889 points, a 2000×1333 laptop), in Modern, Glas and Omarchy (from a fake theme
//! directory, never the real one). For every view:
//!
//! - no panel grows from frame to frame (a row that overflows widens its panel a little every
//!   frame; at 150 % that once made the artifact panel cover the chat),
//! - the sidebar and the artifact panel keep their default width,
//! - no control lies outside the window or reaches into a neighbouring panel.
//!
//! The gate waits for conditions (the layout settles, a label shows up), not for a fixed number of
//! frames, so it holds under load (issue #71). Each app reads Omarchy's colours from its own
//! directory (`OmarchyTheme`), never the desktop's.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use aiscraft_engine::{Engine, Options};
use aiscraft_ui::theme::OmarchyTheme;
use aiscraft_ui::{PanelLayout, UiRequest};
use common::Harness;
use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use serde_json::{Value, json};

/// 100 % and 150 %: window size in points and pixels per point.
const SCREENS: [(f32, f32, f32); 2] = [(1280.0, 800.0, 1.0), (1333.0, 889.0, 1.5)];

/// How many frames a settled view must stay put.
const STAY_FRAMES: usize = 40;

/// An answer that tests wrapping: a wide table, a long code line, a long word and a long URL.
const LONG_ANSWER: &str = "## Photosynthese im Überblick\n\nPflanzen bauen aus Licht, Wasser und Kohlenstoffdioxid Traubenzucker auf. Ein sehr langes Wort: Donaudampfschifffahrtsgesellschaftskapitänsmützenabzeichenherstellungsbetrieb. Eine lange Adresse: https://example.org/unterricht/biologie/klasse-7/photosynthese/arbeitsmaterialien/versuche/blattfarbstoffe-chromatographie-anleitung-fuer-schuelerinnen-und-schueler.html\n\n| Stoff | Rolle | Wo | Wann | Menge | Hinweis für den Unterricht |\n|---|---|---|---|---|---|\n| Chlorophyll | fängt das Licht ein | Chloroplasten | tagsüber | viel | grüner Blattfarbstoff, mit Chromatographie sichtbar machen |\n| Wasser | liefert Elektronen | Wurzeln, Leitbündel | immer | sehr viel | Versuch mit gefärbtem Wasser und Selleriestangen |\n\n```python\n# Eine absichtlich sehr lange Codezeile, die nicht umbrochen werden darf und seitlich scrollen muss\nsauerstoff_pro_stunde = blaetter * flaeche_pro_blatt_in_quadratzentimetern * lichtstaerke_in_lux * wirkungsgrad / 1000\n```\n\n1. Blätter nehmen **Kohlenstoffdioxid** auf.\n2. Die Wurzeln liefern **Wasser**.\n\n> 6 CO2 + 6 H2O → C6H12O6 + 6 O2\n\nSoll ich daraus ein Arbeitsblatt machen?";

/// Answer cards (#150) with long texts: a schedule, a comparison with four columns, a list with
/// a long link and a choice.
const CARD_ANSWER: &str = "Vorschlag:\n\n```aiscraft-card\n{\"type\":\"schedule\",\"title\":\"Photosynthese in der Klasse 7b, Doppelstunde mit Versuch und Sicherung\",\"items\":[{\"time\":\"08:00–08:10 Uhr (Einstieg)\",\"title\":\"Einstieg mit einem Foto einer Pflanze im Dunkeln und im Licht\",\"detail\":\"Die Klasse stellt Vermutungen an; die Vermutungen kommen an die Tafel und werden am Ende der Stunde mit dem Ergebnis verglichen.\"},{\"time\":\"08:10\",\"title\":\"Versuch\"}]}\n```\n\n```aiscraft-card\n{\"type\":\"comparison\",\"title\":\"Vier Varianten\",\"columns\":[\"Grundlegend mit Wortspeicher\",\"Erweitert\",\"Donaudampfschifffahrtsgesellschaft\",\"Förderung\"],\"rows\":[{\"label\":\"Aufgabenarten und Umfang\",\"values\":[\"5 Lückentexte mit Wortspeicher und Bildern\",\"3 Lückentexte, 2 Transferfragen\",\"Kapitänsmützenabzeichenherstellungsbetrieb\",\"\"]}]}\n```\n\n```aiscraft-card\n{\"type\":\"list\",\"items\":[{\"title\":\"Lehrplan\",\"detail\":\"Der Lehrplan für Biologie in der Sekundarstufe I, Abschnitt Stoffwechsel der Pflanzen\",\"link\":\"https://example.org/unterricht/biologie/klasse-7/photosynthese/arbeitsmaterialien/versuche/blattfarbstoffe-chromatographie.html\"}]}\n```\n\n```aiscraft-card\n{\"type\":\"choice\",\"title\":\"Welche Variante soll ich als Arbeitsblatt ausarbeiten, mit Lösungen und Hinweisen?\",\"options\":[{\"label\":\"Grundlegend mit Wortspeicher und Bildern zu jeder Aufgabe\",\"detail\":\"Für Kinder, die noch Hilfe beim Lesen brauchen, mit kurzen Sätzen und einem Wortspeicher am Rand\"},{\"label\":\"Erweitert\"}]}\n```";

/// An interactive answer (#321) with long words, wide tables and every kind of part.
const OPENUI_ANSWER: &str = r##"Vorschlag:

```openui
root = Card([kopf, werte, a, b, c, tabelle, schritte, tags, liste, form])
kopf = CardHeader("Donaudampfschifffahrtsgesellschaftskapitänsmütze", "Ein langer Untertitel, der in jedem Fenster umbrechen muss, auch neben einem offenen Dokument")
werte = Stack([Metric("Durchschnittliche Kosten je Kind", "1.234.567,89 €", "gerundet"), Metric("B", "2"), Metric("C", "3"), Metric("D", "4"), Metric("E", "5")], "row")
a = BarChart(["Verkehrsinfrastruktur", "Unterbringung", "Verpflegung", "Eintritt", "Reserve"], [Series("Jahrgang 2025 der Gesamtschule", [1200000, -300000, 90, 4, 5]), Series("2026", [900000, 100000, 80, 5, null])], "Posten der Rechnung", "Euro")
b = LineChart(["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August"], [Series("Anmeldungen", [1, 2, 3, 5, 8, 13, 21, 34])])
c = PieChart(["Bundesausbildungsförderungsgesetz", "B", "C", "D", "E", "F", "G"], [5, 4, 3, 2, 1, 1, 1])
tabelle = Table([Col("Rechtsschutzversicherungsgesellschaft", ["Kapitänsmützenabzeichenherstellungsbetrieb", "b"]), Col("B", [1, 2]), Col("C", ["c", "d"]), Col("D", ["e", "f"]), Col("E", ["g", "h"]), Col("F", ["i", "j"])])
schritte = Steps([StepsItem("Termin mit der Schulleitung und der Jugendherberge abstimmen", "vier Wochen vorher, schriftlich, mit allen Unterlagen für die Eltern")])
tags = TagBlock(["Klasse 7", "Rindfleischetikettierungsüberwachungsaufgabe", "Harz", "Bus"])
liste = ListBlock([ListItem("Lehrplan ansehen und die passenden Abschnitte für die Fahrt heraussuchen", "Biologie", @OpenUrl("https://example.org/plan"))])
form = Form("f", Buttons([Button("Elternbrief mit allen Angaben entwerfen und Termin nennen"), Button("Zurück", @Reset($x), "secondary")]), [FormControl("Abfahrt und Treffpunkt der Klasse am ersten Tag", Input("abfahrt", "z. B. 7:30 Uhr am Haupteingang der Schule")), FormControl("Kinder", Slider("n", 1, 100000, 1)), FormControl("Haus", Select("h", [SelectItem("a", "Jugendherberge Goslar am Rammelsberg mit Vollpension und Bettwäsche")], "Bitte ein Haus aus der Liste wählen")), FormControl("Wahl", RadioGroup("r", [RadioItem("Mit dem Bus ab Schulhof", "Kostet pauschal und fährt nur bei genug Anmeldungen wirklich los", "bus")]))])
```"##;

/// A local OpenAI-compatible server that always streams `answer`; a request that says „langsam“
/// never gets one (a task that keeps running, #69).
fn answer_backend(engine: &Engine, answer: &'static str) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    engine.block_on(async {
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
                    if buf.starts_with(b"GET") {
                        let body = r#"{"data":[{"id":"m"}]}"#;
                        let head = format!("HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n", body.len());
                        let _ = sock.write_all(format!("{head}{body}").as_bytes()).await;
                        return;
                    }
                    if String::from_utf8_lossy(&buf).contains("langsam") {
                        tokio::time::sleep(std::time::Duration::from_secs(3600)).await;
                        return;
                    }
                    // A request for the week's dates calls the connector tool with a view (#74).
                    let text = String::from_utf8_lossy(&buf).to_string();
                    let board = text.split('"').find(|w| w.ends_with("__board") && w.len() < 64).map(str::to_string);
                    if let Some(board) = board.filter(|_| text.contains("Termine der Woche") && !text.contains(r#""role":"tool""#)) {
                        let c = json!({"choices":[{"delta":{"tool_calls": [{"index": 0, "id": "c0", "function": {"name": board, "arguments": "{}"}}]}}]});
                        let done = json!({"choices":[{"delta":{}, "finish_reason": "tool_calls"}]});
                        let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                        let _ = sock.write_all(format!("data: {c}\n\ndata: {done}\n\ndata: [DONE]\n\n").as_bytes()).await;
                        return;
                    }
                    let answer = if text.contains("Fahrtenrechner") {
                        OPENUI_ANSWER
                    } else if text.contains("Stundenablauf") {
                        CARD_ANSWER
                    } else {
                        answer
                    };
                    let c = json!({"choices":[{"delta":{"content": answer}}]});
                    let _ = sock.write_all(b"HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n").await;
                    let _ = sock.write_all(format!("data: {c}\n\ndata: [DONE]\n\n").as_bytes()).await;
                });
            }
        });
        format!("http://{addr}/v1")
    })
}

/// Opens the app on `engine` at a size and scale, with a control channel for `UiRequest::Show`.
fn open(engine: &Engine, (w, h, ppp): (f32, f32, f32), omarchy: &OmarchyTheme) -> (Harness, std::sync::mpsc::Sender<UiRequest>) {
    let (tx, rx) = std::sync::mpsc::channel();
    let e = engine.clone();
    let mut rx = Some(rx);
    let omarchy = omarchy.clone();
    let mut harness = egui_kittest::Harness::builder()
        .with_size(egui::vec2(w, h))
        .with_pixels_per_point(ppp)
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, rx.take(), omarchy.clone()));
    harness.run_steps(2);
    (harness, tx)
}

fn show(h: &mut Harness, tx: &std::sync::mpsc::Sender<UiRequest>, what: &str) {
    let (reply, _r) = std::sync::mpsc::channel();
    tx.send(UiRequest::Show { what: what.into(), reply }).unwrap();
    h.step();
}

/// The controls a person can operate (buttons, fields, tabs …).
fn interactive(role: Role) -> bool {
    matches!(
        role,
        Role::Button
            | Role::Link
            | Role::TextInput
            | Role::MultilineTextInput
            | Role::SearchInput
            | Role::CheckBox
            | Role::RadioButton
            | Role::Switch
            | Role::Tab
            | Role::ComboBox
            | Role::Slider
            | Role::SpinButton
            | Role::MenuItem
    )
}

#[derive(Debug, PartialEq)]
struct Control {
    label: String,
    rect: egui::Rect,
    /// An empty text field: its accessibility rect is as wide as its hint text, also where the
    /// field shows the hint shortened, so it does not count for overlaps.
    empty_field: bool,
}

/// The panels plus every control's name and rect: what must not move once a view has settled.
fn snapshot(h: &Harness) -> (PanelLayout, Vec<Control>) {
    // Sidebar rows the list's scrolling hides lie under the bar below the list: no control there.
    let hidden = aiscraft_ui::hidden_side_rows(&h.ctx);
    let controls = h
        .query_all(By::new().predicate(|n| interactive(n.role())))
        .filter(|n| !hidden.iter().any(|row| row.expand(0.5).contains_rect(n.rect())))
        .map(|n| {
            let a = n.accesskit_node();
            let field = matches!(a.role(), Role::TextInput | Role::MultilineTextInput | Role::SearchInput);
            Control { label: a.label().unwrap_or_default(), rect: n.rect(), empty_field: field && a.value().is_none_or(|v| v.is_empty()) }
        })
        .collect();
    (h.state().panel_layout(), controls)
}

/// Waits until the view is there (`ready`) and the layout stops changing; a panel that keeps
/// growing never settles, so this fails with the widths it went through.
fn settle(h: &mut Harness, what: &str, ready: impl Fn(&Harness) -> bool) {
    let mut last = None;
    let mut same = 0;
    let mut widths = Vec::new();
    for _ in 0..500 {
        h.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
        if !ready(h) {
            same = 0;
            last = None;
            continue;
        }
        let now = snapshot(h);
        widths.push((now.0.sidebar.map(|r| r.width()), now.0.artifact.map(|r| r.width())));
        if last.as_ref() == Some(&now) {
            same += 1;
            if same >= 5 {
                return;
            }
        } else {
            same = 0;
        }
        last = Some(now);
    }
    let tail: Vec<_> = widths.iter().rev().take(8).rev().collect();
    panic!("{what}: the layout never settled (sidebar, artifact widths, last frames: {tail:?})");
}

/// The checks of the gate for the view on screen.
fn check(h: &mut Harness, what: &str) {
    let (before, _) = snapshot(h);
    for _ in 0..STAY_FRAMES {
        h.step();
    }
    let (layout, controls) = snapshot(h);
    let grew = |a: Option<egui::Rect>, b: Option<egui::Rect>| match (a, b) {
        (Some(a), Some(b)) => (a.width() - b.width()).abs() > 0.5 || (a.left() - b.left()).abs() > 0.5,
        (a, b) => a.is_some() != b.is_some(),
    };
    assert!(!grew(before.sidebar, layout.sidebar), "{what}: the sidebar changed within {STAY_FRAMES} frames: {:?} → {:?}", before.sidebar, layout.sidebar);
    assert!(
        !grew(before.artifact, layout.artifact),
        "{what}: the artifact panel changed within {STAY_FRAMES} frames: {:?} → {:?}",
        before.artifact,
        layout.artifact
    );
    if let Some(s) = layout.sidebar {
        assert!(
            (s.width() - layout.sidebar_default).abs() <= 2.0,
            "{what}: the sidebar is {:.0} wide, its default is {:.0}",
            s.width(),
            layout.sidebar_default
        );
    }
    if let Some(a) = layout.artifact {
        assert!(
            (a.width() - layout.artifact_default).abs() <= 2.0,
            "{what}: the artifact panel is {:.0} wide, its default is {:.0} (a row inside overflows)",
            a.width(),
            layout.artifact_default
        );
    }
    assert!(!controls.is_empty(), "{what}: no controls found");
    let win = layout.window;
    // An open menu lies on the page like a dialog: its rows only have to stay in the window.
    let overlay = layout.overlay || egui::Popup::is_any_open(&h.ctx);
    for Control { label, rect: r, empty_field } in &controls {
        // Scrolled content may sit above or below the window; sideways nothing may stick out.
        assert!(r.left() >= win.left() - 0.5 && r.right() <= win.right() + 0.5, "{what}: „{label}“ at {r:?} lies outside the window {win:?}");
        // Two controls of one row on top of each other: a field that took the buttons' room.
        // Only the same row (scrolled content may pass under a bar, clipped, and that is fine),
        // and not under a dialog (the panels behind it keep their controls).
        if !overlay && !empty_field && win.y_range().contains(r.center().y) {
            for Control { label: other, rect: o, .. } in controls.iter().filter(|c| !c.empty_field) {
                let both = r.intersect(*o);
                let nested = r.contains_rect(*o) || o.contains_rect(*r);
                assert!(
                    nested || both.width() <= 4.0 || both.height() <= 4.0 || (r.center().y - o.center().y).abs() > 2.0,
                    "{what}: „{label}“ at {r:?} lies on „{other}“ at {o:?}"
                );
            }
        }
        if overlay {
            continue;
        }
        // A control belongs to the panel its centre is in and must stay inside it.
        for panel in [layout.sidebar, layout.artifact].into_iter().flatten() {
            let inside = panel.x_range().contains(r.center().x);
            let crosses = if inside {
                r.left() < panel.left() - 0.5 || r.right() > panel.right() + 0.5
            } else {
                r.x_range().intersects(panel.shrink2(egui::vec2(0.5, 0.0)).x_range())
            };
            assert!(!crosses, "{what}: „{label}“ at {r:?} reaches across the edge of the panel at {panel:?}");
        }
    }
}

fn label(h: &Harness, l: &str) -> bool {
    h.query_by_label(l).is_some()
}

fn call(engine: &Engine, cmd: &str, params: Value) -> Value {
    engine.call(cmd, params).unwrap_or_else(|e| panic!("{cmd}: {}", e.message))
}

/// All views of one look at one screen size.
fn gate(theme: &str, screen: (f32, f32, f32), omarchy: &OmarchyTheme) {
    let at = |view: &str| format!("{theme} {}×{} @{}: {view}", screen.0, screen.1, screen.2);
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    call(&engine, "settings.set", json!({"key": "theme", "value": theme}));
    call(&engine, "settings.set", json!({"key": "look_chosen", "value": true}));
    let url = answer_backend(&engine, LONG_ANSWER);
    let id = call(&engine, "backend.add", json!({"kind": "openai", "base_url": url, "name": "Test", "secret": "sk-test"}))["id"].as_str().unwrap().to_string();
    call(&engine, "backend.check", json!({"id": id}));
    call(&engine, "chat.select_model", json!({"backend": id, "model": "m"}));
    call(&engine, "chat.new", json!({}));
    call(&engine, "chat.send", json!({"text": "Erkläre Photosynthese ausführlich"}));
    assert!(engine.wait_for(std::time::Duration::from_secs(10), |s| s.messages.iter().any(|m| m.content.contains("Donaudampf"))), "the answer arrived");
    let chat = engine.state().current.clone().unwrap();
    let (mut h, tx) = open(&engine, screen, omarchy);

    // Start page.
    call(&engine, "chat.close", json!({}));
    settle(&mut h, &at("Startseite"), |h| label(h, "Stundenentwurf"));
    check(&mut h, &at("Startseite"));

    // Chat with a long Markdown answer, and a long title: in the sidebar it is shortened before
    // the open chat's „…“ (#123), which stays inside its row, 20 px and more from the edge.
    let long_title = "Photosynthese ausführlich erklärt für die Klasse 7b mit Versuch und Arbeitsblatt";
    call(&engine, "chat.rename", json!({"id": chat, "title": long_title}));
    call(&engine, "chat.open", json!({"id": chat}));
    settle(&mut h, &at("Chat"), |h| label(h, "Kopieren") && label(h, "Chat-Aktionen"));
    check(&mut h, &at("Chat"));
    let more = h.get_by_label("Chat-Aktionen").rect();
    let sidebar = h.state().panel_layout().sidebar.unwrap();
    assert!(
        h.query_all_by_label(long_title).any(|n| n.rect().contains_rect(more) && n.rect().right() - more.right() >= 4.0),
        "{}: „…“ at {more:?} lies inside its row",
        at("Chat")
    );
    assert!(sidebar.right() - more.right() >= 20.0, "{}: „…“ at {more:?} keeps 20 px from the sidebar's edge {sidebar:?}", at("Chat"));

    // The browser taken over (#107): the live picture under the messages, the way back.
    let mut png = std::io::Cursor::new(Vec::new());
    image::RgbaImage::from_pixel(288, 180, image::Rgba([236, 240, 244, 255])).write_to(&mut png, image::ImageFormat::Png).unwrap();
    engine
        .show_browser_takeover(
            &chat,
            "Bitte melde dich mit deinem Schulkonto bei der Lernplattform an und bestätige die Anmeldung auf deinem Telefon.",
            "https://lernen.example.org/login?weiter=%2Fkurse%2Fbiologie-7b%2Faufgaben%2Fphotosynthese-wochenplan",
            png.into_inner(),
        )
        .unwrap();
    settle(&mut h, &at("Chat, Browser übernommen"), |h| label(h, "Zurück an AIS.ChatCraft"));
    check(&mut h, &at("Chat, Browser übernommen"));
    call(&engine, "browser.return", json!({}));
    settle(&mut h, &at("Browser zurückgegeben"), |h| !label(h, "Zurück an AIS.ChatCraft"));

    // Background work (#69): a finished task's card in the chat, a running one in the status line.
    call(&engine, "task.start", json!({"title": "Elternbrief für die Klassenfahrt der 7b prüfen", "instructions": "Prüfe den Elternbrief"}));
    assert!(
        engine.wait_for(std::time::Duration::from_secs(10), |s| s.messages.iter().any(|m| m.activity.iter().any(|a| a.label == aiscraft_engine::TASK_RESULT))),
        "the task's card arrived"
    );
    call(&engine, "task.start", json!({"title": "Noten der Klassenarbeit in die Liste eintragen und Durchschnitt berechnen", "instructions": "langsam"}));
    settle(&mut h, &at("Chat, Aufgaben"), |h| {
        label(h, "Details") && label(h, "Noten der Klassenarbeit in die Liste eintragen und Durchschnitt berechnen · arbeitet …")
    });
    check(&mut h, &at("Chat, Aufgaben"));
    // Research in the background (#37, this one finds nothing) and the voice mode (#40) above
    // the composer.
    call(&engine, "research.set_search", json!({"url": url.trim_end_matches("/v1")}));
    call(&engine, "research.start", json!({"question": "Wie leben Igel im Winter und was fressen sie im Herbst, bevor sie schlafen gehen?"}));
    assert!(engine.wait_for(std::time::Duration::from_secs(20), |s| s.research.runs.iter().all(|r| r.status != "running")), "the research ends");
    engine.use_test_audio().unwrap();
    call(&engine, "voice.mode", json!({}));
    settle(&mut h, &at("Chat, Recherche und Sprachmodus"), |h| label(h, "Fertig gesprochen") && label(h, "×"));
    check(&mut h, &at("Chat, Recherche und Sprachmodus"));
    call(&engine, "voice.mode", json!({"on": false}));
    let run = engine.state().research.runs[0].id.clone();
    call(&engine, "research.dismiss", json!({"id": run}));
    settle(&mut h, &at("Recherche ausgeblendet"), |h| !label(h, "×") && !label(h, "Fertig gesprochen"));

    // The same chat with the search open (Strg+F, #41) and a hit marked.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::F);
    settle(&mut h, &at("Chat, Suche"), |h| label(h, "Im Chat suchen"));
    call(&engine, "chat.find", json!({"query": "Photosynthese"}));
    settle(&mut h, &at("Chat, Suche"), |h| h.query_by_label_contains(" von ").is_some());
    check(&mut h, &at("Chat, Suche"));
    h.key_press(egui::Key::Escape);
    settle(&mut h, &at("Chat, Suche geschlossen"), |h| !label(h, "Im Chat suchen"));

    // Answer cards (#150): schedule, comparison, list with a link and an open choice.
    call(&engine, "chat.new", json!({}));
    call(&engine, "chat.send", json!({"text": "Stundenablauf Photosynthese"}));
    settle(&mut h, &at("Chat mit Antwortkarten"), |h| h.query_all_by_label("Erweitert").count() >= 2 && label(h, "Kopieren"));
    check(&mut h, &at("Chat mit Antwortkarten"));

    // An interactive answer (#321, beta).
    call(&engine, "settings.set", json!({"key": "openui", "value": true}));
    call(&engine, "chat.new", json!({}));
    call(&engine, "chat.send", json!({"text": "Fahrtenrechner bauen"}));
    settle(&mut h, &at("Chat mit Oberfläche"), |h| label(h, "Zurück") && label(h, "Kopieren"));
    check(&mut h, &at("Chat mit Oberfläche"));
    call(&engine, "settings.set", json!({"key": "openui", "value": false}));
    call(&engine, "chat.open", json!({"id": chat}));

    // A connector tool's result with a view (#74): the card under it.
    let fake = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/examples/fake_server");
    if fake.is_file() {
        call(
            &engine,
            "connector.add",
            json!({"name": "Kalender der Gesamtschule am Stadtpark", "command": fake.display().to_string(), "env": "FAKE_MCP_MODE=apps"}),
        );
        call(&engine, "chat.new", json!({}));
        call(&engine, "chat.send", json!({"text": "Zeig mir die Termine der Woche"}));
        settle(&mut h, &at("Chat mit Ansicht"), |h| label(h, "Neben dem Chat öffnen"));
        check(&mut h, &at("Chat mit Ansicht"));
        call(&engine, "chat.open", json!({"id": chat}));
        settle(&mut h, &at("Chat"), |h| label(h, "Kopieren"));
    } else {
        eprintln!("skipped the view card: build it with `cargo build -p aiscraft-mcp --example fake_server`");
    }

    // Chat next to each kind of panel.
    let panels: [(&str, &str, Value); 6] = [
        ("Dokument", "artifact.create", json!({"kind": "document", "content": LONG_ANSWER})),
        (
            "H5P",
            "h5p.create",
            json!({"h5p": {"format": "aiscraft-h5p", "version": 1, "title": "Igel – was weißt du über die stacheligen Nachtschwärmer im Garten?", "intro": "Teste dein Wissen.", "tasks": [
                {"type": "choice", "prompt": "Was frisst der Igel am liebsten, wenn er nachts durch den Garten streift?", "options": [{"text": "Insekten, Würmer und Schnecken", "correct": true}, {"text": "Gras"}]},
                {"type": "true_false", "prompt": "Igel halten Winterschlaf.", "answer": true},
                {"type": "cloze", "prompt": "Ergänze.", "text": "Der Igel hat [[Stacheln]]."}
            ]}}),
        ),
        (
            "Lern-App",
            "learning_app.create",
            json!({"html": "<!doctype html><html lang=\"de\"><head><meta charset=\"utf-8\"><title>Bruch-Trainer für die Klasse 6 mit vielen Aufgaben</title></head><body><h1>Bruch-Trainer</h1><button>Neue Aufgabe</button></body></html>"}),
        ),
        ("Whiteboard", "artifact.create", json!({"kind": "board"})),
        (
            "Arbeitsblatt",
            "worksheet.create",
            json!({"worksheet": {"title": "Photosynthese – So stellen Pflanzen Nahrung her", "tasks": [
                {"type": "choice", "prompt": "Welche Zellbestandteile führen die Photosynthese durch?", "options": [{"text": "Chloroplasten", "correct": true}, {"text": "Mitochondrien"}]},
                {"type": "true_false", "prompt": "Pflanzen nehmen Sauerstoff auf.", "answer": false, "hints": ["Welches Gas geben Pflanzen ab?"]},
                {"type": "categorize", "prompt": "Sortiere", "categories": [{"name": "Säugetiere", "items": ["Wal"]}, {"name": "Fische", "items": ["Hai"]}]}
            ]}}),
        ),
        (
            "Arbeitsblatt ohne Punkte",
            "worksheet.create",
            json!({"worksheet": {"title": "Übungsblatt Brüche", "points": false, "tasks": [
                {"type": "choice", "prompt": "Welcher Bruch ist größer?", "options": [{"text": "drei Viertel", "correct": true}, {"text": "zwei Drittel"}]},
                {"type": "cloze", "prompt": "Ergänze.", "text": "Ein Halb sind [[zwei Viertel]].", "word_bank": true}
            ]}}),
        ),
    ];
    for (view, cmd, params) in panels {
        call(&engine, cmd, params);
        let artifact = engine.state().open_artifact.clone();
        assert!(artifact.is_some(), "{}: opened", at(view));
        let what = at(&format!("Chat + {view}"));
        settle(&mut h, &what, |h| label(h, "Im Chat") && h.state().panel_layout().artifact.is_some() && !h.state().panel_layout().overlay);
        check(&mut h, &what);
        if view == "Dokument" {
            // The link field in the composer, narrow next to the panel.
            let what = at("Chat + Dokument, Link-Feld offen");
            let globe = "Webseite anhängen (bis zu 5 Links)";
            common::click_until(&mut h, globe, "the link field opens", |h| label(h, "Abbrechen"));
            settle(&mut h, &what, |h| label(h, "Abbrechen"));
            check(&mut h, &what);
            common::click_until(&mut h, "Abbrechen", "the link field closes", |h| !label(h, "Abbrechen"));
        }
        // „Teilen“ (#60): the dialog with both ways, then the files this kind is provided as.
        let what = at(&format!("Teilen › {view}"));
        show(&mut h, &tx, "share");
        settle(&mut h, &what, |h| label(h, "Bereitstellen") && label(h, "Gemeinsam bearbeiten"));
        check(&mut h, &what);
        common::click_until(&mut h, "Bereitstellen", "the files show", |h| h.query_by_label_contains("Das Original bleibt bei dir;").is_some());
        let what = at(&format!("Teilen › Bereitstellen › {view}"));
        settle(&mut h, &what, |h| label(h, "Fertig"));
        check(&mut h, &what);
        common::click_until(&mut h, "Gemeinsam bearbeiten", "the way to work together shows", |h| label(h, "KI-CollabHub verbinden"));
        let what = at(&format!("Teilen › Gemeinsam bearbeiten › {view}"));
        settle(&mut h, &what, |h| label(h, "KI-CollabHub verbinden"));
        check(&mut h, &what);
        show(&mut h, &tx, "none");
        settle(&mut h, &at("Teilen geschlossen"), |h| !h.state().panel_layout().overlay);
        // The same content in its own window (#75), drawn as the whole screen (kittest hosts no
        // second native window): as wide as the window, nothing sticking out. Learning apps stay
        // in the preview window.
        if view != "Lern-App" {
            let id = artifact.clone().unwrap_or_default();
            call(&engine, "artifact.detach", json!({"id": id}));
            h.state_mut().show_as_window(Some(id.clone()));
            let what = at(&format!("{view} im eigenen Fenster"));
            settle(&mut h, &what, |h| label(h, "Zurück ins Panel") && h.state().panel_layout().artifact.is_some() && !h.state().panel_layout().overlay);
            check(&mut h, &what);
            h.state_mut().show_as_window(None);
            call(&engine, "artifact.attach", json!({"id": id}));
            settle(&mut h, &at("zurück im Panel"), |h| h.state().panel_layout().artifact.is_some() && label(h, "In eigenem Fenster"));
        }
        call(&engine, "artifact.close", json!({}));
        settle(&mut h, &at("Panel geschlossen"), |h| h.state().panel_layout().artifact.is_none());
    }

    // What the settings show once used (#20, #66, #68): a style note, a backup model, a schedule
    // idea from a request made on three earlier weeks.
    call(
        &engine,
        "memory.add",
        json!({"text": "Kurze Sätze, duzt Kolleginnen, grüßt mit „Viele Grüße“, keine Emojis, neue Absätze nach zwei oder drei Sätzen", "area": "style"}),
    );
    // A long note, and one the owner has to decide about (#290; with the memory off no model may compare).
    call(&engine, "settings.set", json!({"key": "memory", "value": false}));
    for text in [
        "Eva macht die Rechnungen",
        "Bob macht jetzt die Rechnungen, und zwar immer am letzten Freitag im Monat zusammen mit dem Sekretariat, damit alles vor den Ferien fertig ist",
    ] {
        call(&engine, "memory.add", json!({"text": text}));
    }
    assert!(engine.wait_for(std::time::Duration::from_secs(5), |s| s.memory.iter().any(|n| n.maybe_replaces.is_some())), "a note in question");
    call(&engine, "settings.set", json!({"key": "memory", "value": true}));
    call(&engine, "fallback.set", json!({"models": [{"backend": id, "model": "m"}]}));
    for weeks in 1..=3 {
        call(&engine, "chat.new", json!({}));
        call(&engine, "chat.send", json!({"text": "Fass mir die Mails der Schulleitung von dieser Woche zusammen"}));
        let user = engine.state().messages.iter().find(|m| m.role == aiscraft_core::Role::User).map(|m| m.id.clone()).unwrap();
        engine.backdate_message(&user, aiscraft_engine::now_ms() - weeks * 7 * 86_400_000).unwrap();
    }
    assert_eq!(call(&engine, "schedule.ideas", json!({})).as_array().map(Vec::len), Some(1), "a schedule idea to show");
    call(&engine, "chat.open", json!({"id": chat}));

    // Settings, every tab.
    show(&mut h, &tx, "settings");
    settle(&mut h, &at("Einstellungen"), |h| h.query(By::new().label("Dienste").role(Role::Tab)).is_some());
    for tab in ["Dienste", "Konnektoren", "Zeitpläne", "Fähigkeiten", "Tresor", "Namen schützen", "Nutzung", "Gedächtnis", "Darstellung", "Über"] {
        let what = at(&format!("Einstellungen › {tab}"));
        let on = |h: &Harness| h.query(By::new().label(tab).role(Role::Tab).predicate(|n| n.toggled() == Some(egui::accesskit::Toggled::True))).is_some();
        for _ in 0..5 {
            if on(&h) {
                break;
            }
            h.get(By::new().label(tab).role(Role::Tab)).click();
            for _ in 0..50 {
                h.step();
                if on(&h) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        settle(&mut h, &what, on);
        check(&mut h, &what);
    }
    show(&mut h, &tx, "none");

    // „Frühere Fassungen“ of a skill (#148), with a long title and long steps.
    let skill = call(
        &engine,
        "skill.create",
        json!({"title": "Elternbrief zum Wandertag der Klassen 5 bis 7 mit Rücklaufzettel und Kostenaufstellung", "when": "Wenn ein Elternbrief gebraucht wird", "steps": "1. Anlass klären"}),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    for i in 1..=3 {
        let steps = (1..=8)
            .map(|n| format!("{n}. Schritt {n} der Fassung {i}, mit einer recht langen Beschreibung, was dabei zu beachten ist"))
            .collect::<Vec<_>>()
            .join("\n");
        call(&engine, "skill.update", json!({"id": skill, "steps": steps}));
    }
    let what = at("Frühere Fassungen eines Vorgehens");
    show(&mut h, &tx, &format!("skill_history:{skill}"));
    settle(&mut h, &what, |h| label(h, "Frühere Fassungen") && h.query_all(By::new().label("Wiederherstellen")).count() == 3);
    check(&mut h, &what);
    show(&mut h, &tx, "none");
    call(&engine, "skill.delete", json!({"id": skill}));

    // The setup of „Namen schützen“ (#73), every step, with a class list with a long name.
    let list = call(
        &engine,
        "privacy.list_add",
        json!({"name": "Klasse 7b der Gesamtschule am Stadtpark, Schuljahr 2026/27, Biologie", "text": "Lea Müller\nSchmidt, Jonas"}),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    for (step, title) in
        ["So schützt AIS.ChatCraft Namen", "Klassenlisten (freiwillig)", "Namenserkennung (freiwillig)", "Weitere Einstellungen", "Zusammenfassung"]
            .iter()
            .enumerate()
    {
        let what = at(&format!("Namen schützen einrichten › {title}"));
        show(&mut h, &tx, &format!("privacy_setup:{step}"));
        settle(&mut h, &what, |h| label(h, title) && label(h, "Einrichtung abbrechen"));
        check(&mut h, &what);
    }
    show(&mut h, &tx, "none");
    call(&engine, "privacy.list_remove", json!({"id": list}));

    // Installing a connector package (#43): what it may do and its settings, before it runs.
    let pkg = std::env::temp_dir().join(format!("aiscraft-gate-paket-{}-{}", std::process::id(), theme));
    std::fs::create_dir_all(pkg.join("server")).unwrap();
    std::fs::write(pkg.join("server/index.js"), "// leer").unwrap();
    let manifest = json!({
        "manifest_version": "0.3", "name": "stundenplan", "display_name": "Stundenplan und Vertretungen der Gesamtschule am Stadtpark",
        "version": "1.2.0", "description": "Liest Stundenplan und Vertretungsplan aus dem Schulverwaltungsprogramm und trägt Termine ein.",
        "author": {"name": "Beispiel-Schulträger"},
        "server": {"type": "node", "entry_point": "server/index.js", "mcp_config": {"command": "node", "args": ["${__dirname}/server/index.js", "${user_config.folders}"], "env": {"TOKEN": "${user_config.token}"}}},
        "user_config": {
            "token": {"type": "string", "title": "Zugangsschlüssel des Schulverwaltungsprogramms", "sensitive": true, "required": true},
            "folders": {"type": "directory", "title": "Ordner", "multiple": true},
            "limit": {"type": "number", "title": "Höchstzahl", "default": 5},
            "read_only": {"type": "boolean", "title": "Nur lesen", "default": true}
        }
    });
    std::fs::write(pkg.join("manifest.json"), manifest.to_string()).unwrap();
    call(&engine, "extension.inspect", json!({"path": pkg.display().to_string()}));
    settle(&mut h, &at("Paket installieren"), |h| label(h, "Installieren und starten"));
    check(&mut h, &at("Paket installieren"));
    call(&engine, "extension.cancel", json!({}));
    settle(&mut h, &at("Paket abgebrochen"), |h| !label(h, "Installieren und starten"));
    show(&mut h, &tx, "none");
    let _ = std::fs::remove_dir_all(&pkg);

    // Templates, connector results, research, project knowledge (#54, #53, #37, #32).
    let pid = call(&engine, "project.create", json!({"name": "Biologie 7b mit einem recht langen Namen"}))["id"].as_str().unwrap().to_string();
    let file = std::env::temp_dir().join(format!("aiscraft-gate-lehrplan-{}-{}.md", std::process::id(), theme));
    std::fs::write(
        &file,
        "# Lehrplan Biologie Klasse 7

Igel, Winterschlaf und Fotosynthese.",
    )
    .unwrap();
    call(&engine, "project.file_add", json!({"project": pid, "path": file.display().to_string()}));
    // Class lists of the project (#146): one imported for it, one of another project it names,
    // one it could name.
    call(
        &engine,
        "privacy.list_add",
        json!({"name": "Klasse 7b mit einem recht langen Namen für die Liste", "text": "Lea Müller\nJonas Schmidt", "project": pid}),
    );
    let other = call(&engine, "project.create", json!({"name": "Förderkurs Deutsch"}))["id"].as_str().unwrap().to_string();
    let named = call(&engine, "privacy.list_add", json!({"name": "Förderkurs", "text": "Mia Wagner", "project": other}))["id"].as_str().unwrap().to_string();
    call(&engine, "privacy.list_add", json!({"name": "AG Robotik", "text": "Emre Yilmaz", "project": other}));
    call(&engine, "privacy.project_lists", json!({"project": pid, "lists": [named]}));
    // A bot with a long name and instructions (#199): its dialog, and its row under „Bots“.
    let bot = call(
        &engine,
        "bot.create",
        json!({"name": "Elternbriefe und Einladungen zum Elternabend", "instructions": "Schreibe freundlich und kurz in der Sie-Form, mit Datum, Betreff und Unterschriftszeile."}),
    )["id"]
        .as_str()
        .unwrap()
        .to_string();
    let tpl = engine.state().templates.iter().find(|t| t.title == "Unterrichtsstunde planen").map(|t| t.id.clone()).unwrap();
    for (view, what, ready) in [
        ("Vorlage ausfüllen", format!("template:{tpl}"), "Ins Eingabefeld"),
        ("Neue Vorlage", "template_new".to_string(), "Speichern"),
        ("Recherche", "research".to_string(), "Recherche starten"),
        ("Konnektor-Ergebnis", "connector_insert".to_string(), "Konnektor-Ergebnis einfügen"),
        // Apps verbinden (#26): the setup of a catalog entry, with the sign-in and with a password.
        ("App verbinden (Microsoft 365)", "app_connect:outlook-calendar".to_string(), "Im Browser anmelden"),
        ("App verbinden (CalDAV)", "app_connect:caldav".to_string(), "App-Passwort *"),
        ("Projekt mit Projektwissen und Klassenlisten", format!("project:{pid}"), "AG Robotik (1 Name)"),
        ("Bot bearbeiten", format!("bot:{bot}"), "Anweisungen"),
        ("Neuer Bot", "bot_new".to_string(), "Anweisungen"),
        ("Chats übernehmen", "import_chats".to_string(), "Exportdatei wählen …"),
    ] {
        show(&mut h, &tx, &what);
        settle(&mut h, &at(view), |h| label(h, ready));
        check(&mut h, &at(view));
        show(&mut h, &tx, "none");
    }
    let _ = std::fs::remove_file(&file);

    // The sidebar groups chats by project (#146): a chat with a long title in the project, its
    // group unfolded.
    call(&engine, "chat.new", json!({"project": pid}));
    call(&engine, "chat.send", json!({"text": "Stundenentwurf Fotosynthese mit Versuch zur Stärkebildung und Arbeitsblatt für die Gruppenarbeit"}));
    settle(&mut h, &at("Projekt in der Seitenleiste"), |h| label(h, "Neuer Chat im Projekt"));
    check(&mut h, &at("Projekt in der Seitenleiste"));
    // „Neu in Version X“ (#153), opened from the menu: every version's notes, scrolled.
    call(&engine, "app.whats_new", json!({}));
    settle(&mut h, &at("Was ist neu"), |h| label(h, "Alles klar") && h.query_by_label_contains("Neu in Version").is_some());
    check(&mut h, &at("Was ist neu"));
    call(&engine, "app.whats_new_seen", json!({}));
    show(&mut h, &tx, "none");
    settle(&mut h, &at("Was ist neu geschlossen"), |h| !label(h, "Alles klar"));

    // Archive and trash (#77), with long titles and the entries at the bottom of the sidebar.
    for (text, cmd) in [
        ("Elternbrief zur Klassenfahrt der 7b nach Berlin mit Kostenaufstellung, Packliste und Notfallnummern", "chat.archive"),
        ("Vertretungsplan für die Projektwoche vor den Herbstferien mit allen Aufsichten und Raumänderungen", "chat.delete"),
    ] {
        call(&engine, "chat.new", json!({}));
        call(&engine, "chat.send", json!({"text": text}));
        let id = engine.state().current.clone().unwrap();
        call(&engine, cmd, json!({"id": id}));
    }
    // The „Gelöscht – Rückgängig“ toast is not part of the page.
    for n in engine.state().notices.clone() {
        call(&engine, "notice.dismiss", json!({"id": n.id}));
    }
    call(&engine, "chat.open", json!({"id": chat}));
    for (view, what, ready) in [("Archiv", "archive", "Öffnen"), ("Papierkorb", "trash", "Papierkorb leeren")] {
        show(&mut h, &tx, what);
        settle(&mut h, &at(view), |h| label(h, ready) && label(h, "Wiederherstellen"));
        check(&mut h, &at(view));
    }

    // „Dokumente“ (#200): every artifact made above, with long titles, the filter and the sort.
    show(&mut h, &tx, "documents");
    settle(&mut h, &at("Dokumente"), |h| h.query_by_label_contains("Alle (").is_some() && h.query_all_by_label("Herunterladen").count() > 0);
    check(&mut h, &at("Dokumente"));

    // Entdecken (nobody signed in to AIS.chat: the page explains it).
    show(&mut h, &tx, "personas");
    settle(&mut h, &at("Entdecken"), |h| label(h, "Nicht bei AIS.chat angemeldet"));
    check(&mut h, &at("Entdecken"));

    // Entdecken signed in to AIS.chat (a profile of its own), with „Filter und Sortierung“
    // open, values chosen and their chips.
    {
        let signed_in = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
        call(&signed_in, "settings.set", json!({"key": "theme", "value": theme}));
        call(&signed_in, "settings.set", json!({"key": "look_chosen", "value": true}));
        let ais = common::scripted_ais_lists(&signed_in, common::filter_catalog());
        call(&signed_in, "backend.update", json!({"id": "ais-chat", "base_url": ais}));
        call(&signed_in, "backend.login", json!({"id": "ais-chat", "secret": "demo"}));
        call(&signed_in, "explore.filter", json!({"group": "school_types", "values": ["grammar-school", "secondary-school"]}));
        call(&signed_in, "explore.filter", json!({"group": "subjects", "values": ["german", "mathematics"]}));
        call(&signed_in, "explore.sort", json!({"by": "popularity"}));
        let (mut h, tx) = open(&signed_in, screen, omarchy);
        for close in ["Später", "Fertig"] {
            if let Some(b) = h.query_by_label(close) {
                b.click();
                h.run_steps(2);
            }
        }
        show(&mut h, &tx, "personas");
        settle(&mut h, &at("Entdecken, Filter"), |h| label(h, "Mathe-Coach") && h.query_by_label_contains("Filter und Sortierung").is_some());
        h.query_by_label_contains("Filter und Sortierung").unwrap().click();
        settle(&mut h, &at("Entdecken, Filter"), |h| label(h, "Schulform (2)") && label(h, "2 Treffer") && label(h, "Zurücksetzen"));
        check(&mut h, &at("Entdecken, Filter"));
    }

    // The welcome a fresh profile gets.
    let fresh = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    call(&fresh, "settings.set", json!({"key": "theme", "value": theme}));
    let (mut h, _tx) = open(&fresh, screen, omarchy);
    settle(&mut h, &at("Willkommen"), |h| label(h, "Willkommen bei AIS.ChatCraft"));
    check(&mut h, &at("Willkommen"));
}

/// The views „Büroalltag“ and „Unterricht“ (#303): both start pages, the folded-out areas, the
/// composer's menu and marks, the narrow window, the question on a first start, and the settings.
fn gate_views(theme: &str, screen: (f32, f32, f32), omarchy: &OmarchyTheme) {
    let at = |view: &str| format!("{theme} {}×{} @{}: {view}", screen.0, screen.1, screen.2);
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    call(&engine, "settings.set", json!({"key": "theme", "value": theme}));
    call(&engine, "settings.set", json!({"key": "look_chosen", "value": true}));
    let url = answer_backend(&engine, CARD_ANSWER);
    let id =
        call(&engine, "backend.add", json!({"kind": "openai", "base_url": url, "name": "Schulserver der Gesamtschule", "secret": "sk-test"}))["id"].clone();
    call(&engine, "backend.check", json!({"id": id}));
    call(&engine, "chat.select_model", json!({"backend": id, "model": "m"}));
    call(&engine, "project.create", json!({"name": "Biologie in der Klasse 7b mit allen Unterlagen des Schuljahrs", "instructions": ""}));
    call(&engine, "view.set", json!({"view": "office"}));
    let day = call(
        &engine,
        "schedule.create",
        json!({"title": "Tagesüberblick mit Terminen, Mails und Aufgaben", "prompt": "Mein Tag", "cron": "0 7 * * 1-5"}),
    )["id"]
        .clone();
    for title in ["Wochenbericht für die Schulleitung und das Kollegium der Gesamtschule", "Pressespiegel", "Protokolle"] {
        call(&engine, "schedule.create", json!({"title": title, "prompt": "x", "cron": "0 14 * * 5"}));
    }
    call(&engine, "schedule.run", json!({"id": day}));
    assert!(engine.wait_for(std::time::Duration::from_secs(20), |s| s.schedules.iter().any(|x| x.last_result.is_some())), "the overview ran");
    call(&engine, "chat.close", json!({}));
    let (mut h, tx) = open(&engine, screen, omarchy);
    settle(&mut h, &at("Büroalltag"), |h| label(h, "Dein Tag") && label(h, "Mehr Funktionen") && label(h, "08:10"));
    check(&mut h, &at("Büroalltag"));

    common::press_until(&mut h, "Geplant", "the area unfolds", |h| label(h, "Neuer Zeitplan"));
    settle(&mut h, &at("Büroalltag, Geplant offen"), |h| label(h, "Neuer Zeitplan"));
    check(&mut h, &at("Büroalltag, Geplant offen"));
    common::press_until(&mut h, "Mehr Funktionen", "the menu opens", |h| label(h, "Seitenleiste anpassen"));
    settle(&mut h, &at("Mehr Funktionen"), |h| label(h, "Archiv und Papierkorb"));
    check(&mut h, &at("Mehr Funktionen"));
    h.key_press(egui::Key::Escape);
    settle(&mut h, &at("Mehr Funktionen zu"), |h| !label(h, "Seitenleiste anpassen"));

    // The composer with every mark, then its menu; the voice mode in place of model and send.
    call(&engine, "chat.set_sources", json!({"tools": false, "web": false}));
    call(&engine, "chat.set_style", json!({"style": "explanatory"}));
    settle(&mut h, &at("Marken"), |h| label(h, "Quellen 3 von 4") && label(h, "Stil: Erklärend"));
    check(&mut h, &at("Marken"));
    common::press_until(&mut h, "Anhängen und einstellen", "the menu opens", |h| label(h, "Webseite anhängen"));
    settle(&mut h, &at("Plus-Menü"), |h| label(h, "Etwas erstellen"));
    check(&mut h, &at("Plus-Menü"));
    for (row, inside) in [("Quellen", "Was dieser Chat nutzen darf"), ("Antwortstil", "Formell"), ("Etwas erstellen", "Leeres Dokument")] {
        common::press_until(&mut h, row, "its page opens", |h| label(h, inside));
        settle(&mut h, &at(row), |h| label(h, inside));
        check(&mut h, &at(&format!("Plus-Menü › {row}")));
        common::press_until(&mut h, row, "back", |h| label(h, "Webseite anhängen"));
    }
    h.key_press(egui::Key::Escape);
    settle(&mut h, &at("Plus-Menü zu"), |h| !label(h, "Webseite anhängen"));
    engine.use_test_audio().unwrap();
    call(&engine, "voice.mode", json!({}));
    settle(&mut h, &at("Büroalltag, Sprachmodus"), |h| label(h, "Sprachmodus beenden") && label(h, "Fertig gesprochen"));
    check(&mut h, &at("Büroalltag, Sprachmodus"));
    call(&engine, "voice.mode", json!({"on": false}));

    // A chat next to a panel: the marks get a row of their own.
    call(&engine, "view.set", json!({"view": "teaching"}));
    call(&engine, "chat.send", json!({"text": "Stundenablauf Photosynthese"}));
    call(&engine, "artifact.create", json!({"kind": "document", "content": "# Elternbrief\n\nLiebe Eltern"}));
    settle(&mut h, &at("Unterricht, Chat + Dokument"), |h| label(h, "Im Chat") && label(h, "Stil: Erklärend") && h.state().panel_layout().artifact.is_some());
    check(&mut h, &at("Unterricht, Chat + Dokument"));
    call(&engine, "artifact.close", json!({}));
    call(&engine, "chat.close", json!({}));
    settle(&mut h, &at("Unterricht"), |h| label(h, "Lern-App") && label(h, "Zuletzt bearbeitet") && h.state().panel_layout().artifact.is_none());
    check(&mut h, &at("Unterricht"));
    for (area, inside) in [("Projekte", "Neues Projekt"), ("Erstellen", "Mit KI erstellen")] {
        common::press_until(&mut h, area, "the area unfolds", |h| label(h, inside));
        settle(&mut h, &at(area), |h| label(h, inside));
        check(&mut h, &at(&format!("Unterricht, {area} offen")));
    }
    show(&mut h, &tx, "view");
    settle(&mut h, &at("Einstellungen › Ansicht"), |h| label(h, "Im Eingabefeld"));
    check(&mut h, &at("Einstellungen › Ansicht"));
    show(&mut h, &tx, "view_question");
    settle(&mut h, &at("Frage nach der Ansicht"), |h| label(h, "Für den Büroalltag"));
    check(&mut h, &at("Frage nach der Ansicht"));
    drop(h);

    // Half a window: the sidebar is folded, cards stack.
    for view in ["office", "teaching"] {
        call(&engine, "view.set", json!({"view": view}));
        call(&engine, "chat.set_style", json!({"style": "explanatory"}));
        let (mut h, tx) = open(&engine, (640.0, screen.1, screen.2), omarchy);
        let what = at(&format!("schmal, {view}"));
        settle(&mut h, &what, |h| label(h, "Stil: Erklärend"));
        check(&mut h, &what);
        show(&mut h, &tx, "view_question");
        settle(&mut h, &what, |h| label(h, "Später entscheiden"));
        check(&mut h, &format!("{what}, Frage"));
    }
}

#[test]
fn layout_gate_views_modern() {
    for screen in SCREENS {
        gate_views("modern-light", screen, &OmarchyTheme::none());
    }
}

#[test]
fn layout_gate_views_glas() {
    for screen in SCREENS {
        gate_views("glas-dark", screen, &OmarchyTheme::none());
    }
}

#[test]
fn layout_gate_modern() {
    for screen in SCREENS {
        gate("modern-light", screen, &OmarchyTheme::none());
    }
}

#[test]
fn layout_gate_glas() {
    for screen in SCREENS {
        gate("glas-dark", screen, &OmarchyTheme::none());
    }
}

#[test]
fn layout_gate_omarchy() {
    let dir = std::env::temp_dir().join(format!("aiscraft-layout-gate-omarchy-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("colors.toml"), "background = \"#1e1e2e\"\nforeground = \"#cdd6f4\"\naccent = \"#89b4fa\"\n").unwrap();
    for screen in SCREENS {
        gate("omarchy", screen, &OmarchyTheme::at(&dir));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
