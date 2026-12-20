//! „Dokumente“ (#200): every artifact in one page, driven headless through egui's accessibility
//! tree (no window, no focus, no file dialog).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use aiscraft_engine::{Engine, Options};
use aiscraft_ui::AisCraftApp;
use aiscraft_ui::theme::OmarchyTheme;
use common::{click_until, step_until};
use egui_kittest::kittest::Queryable;
use serde_json::json;

type Harness = egui_kittest::Harness<'static, AisCraftApp>;

fn harness(engine: &Engine) -> Harness {
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 800.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, None, OmarchyTheme::none()));
    h.run_steps(4);
    for close in ["Später", "Fertig"] {
        if let Some(b) = h.query_by_label(close) {
            b.click();
            h.run_steps(4);
        }
    }
    h
}

/// The page is open: its kind filter is there.
fn page(h: &Harness) -> bool {
    h.query_by_label_contains("Alle (").is_some()
}

fn count(h: &Harness, label: &str) -> usize {
    h.query_all_by_label(label).count()
}

#[test]
fn documents_page_lists_filters_and_opens() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    engine.call("settings.set", json!({"key": "look_chosen", "value": true})).unwrap();
    let mut ids = Vec::new();
    for (kind, title) in [
        ("document", "Elternbrief zur Klassenfahrt der 7b nach Berlin mit Kostenaufstellung, Packliste und Notfallnummern"),
        ("board", "Wald & Wiese: „Ökosystem“ <Klasse 5>"),
        ("document", "Arbeitsplan Brüche"),
    ] {
        let v = engine.call("artifact.create", json!({"kind": kind, "title": title, "content": "Inhalt"})).unwrap();
        ids.push(v["id"].as_str().unwrap().to_string());
    }
    // Each one opened as a tab of the side panel; all of them close.
    while !engine.state().panel.tabs.is_empty() {
        engine.call("panel.close", json!({})).unwrap();
    }
    let mut h = harness(&engine);

    // The sidebar shows the way to all of them.
    click_until(&mut h, "Alle Dokumente (3)", "the page opens", page);
    step_until(&mut h, "three entries", |h| count(h, "Öffnen") == 3);
    assert!(h.query_by_label("Alle (3)").is_some());
    assert!(h.query_by_label("Dokumente (2)").is_some());
    assert!(h.query_by_label("Whiteboards (1)").is_some());
    // No kind without entries in the filter.
    assert!(h.query_by_label("Arbeitsblätter (0)").is_none());
    // The long title is there whole (cut on screen, whole in the tooltip and the tree).
    // (The sidebar lists it too.)
    assert_eq!(h.query_all_by_label_contains("Notfallnummern").count(), 2);

    // One kind.
    click_until(&mut h, "Whiteboards (1)", "only the board", |h| count(h, "Öffnen") == 1);
    assert_eq!(h.query_all_by_label("Wald & Wiese: „Ökosystem“ <Klasse 5>").count(), 2);
    assert_eq!(h.query_all_by_label("Arbeitsplan Brüche").count(), 1, "only in the sidebar");
    click_until(&mut h, "Alle (3)", "all again", |h| count(h, "Öffnen") == 3);

    // A new document shows up without reopening the page.
    engine.call("artifact.create", json!({"kind": "document", "title": "Wochenplan", "content": "Mo"})).unwrap();
    engine.call("artifact.close", json!({})).unwrap();
    step_until(&mut h, "the new entry", |h| count(h, "Öffnen") == 4 && h.query_all_by_label("Wochenplan").count() == 2);

    // „Öffnen“ shows it next to the chat and closes the page.
    h.query_all_by_label("Öffnen").next().unwrap().click();
    step_until(&mut h, "the document is open", |h| !page(h));
    assert!(engine.state().open_artifact.is_some());

    // Esc closes the page.
    h.query_by_label_contains("Alle Dokumente").unwrap().click();
    step_until(&mut h, "the page again", page);
    h.key_press(egui::Key::Escape);
    step_until(&mut h, "closed with Esc", |h| !page(h));
}
