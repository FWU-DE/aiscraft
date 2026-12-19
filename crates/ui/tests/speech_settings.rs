//! #232: Einstellungen › Dienste › Vorlesen. The voices of AIS.chat load on their own, the voice
//! and „Nur Sprache“ start „Wie in AIS.chat“ and change with a click.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use aiscraft_engine::{Engine, Options};
use aiscraft_ui::theme::OmarchyTheme;
use common::step_until;
use egui_kittest::kittest::{By, Queryable};
use serde_json::json;

#[test]
fn voice_and_speech_only_in_the_settings() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let base = common::scripted_ais_lists(&engine, common::filter_catalog());
    engine.call("backend.update", json!({"id": "ais-chat", "base_url": base})).unwrap();
    engine.call("backend.login", json!({"id": "ais-chat", "secret": "demo"})).unwrap();
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 1400.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, None, OmarchyTheme::none()));
    h.run_steps(4);
    for close in ["Später", "Fertig"] {
        if let Some(b) = h.query_by_label(close) {
            b.click();
            h.run_steps(4);
        }
    }
    engine.call("app.settings", json!({"tab": "backends"})).unwrap();
    step_until(&mut h, "the voices", |h| h.query_by_label("Hörprobe").is_some() && h.query_by_label("Nur Sprache").is_some());
    // The two choices are the combo boxes in the rows of „Hörprobe“ and „Nur Sprache“.
    let combo_by = |h: &egui_kittest::Harness<'static, aiscraft_ui::AisCraftApp>, label: &str| {
        let row = h.get_by_label(label).rect();
        h.query_all(By::new().role(egui::accesskit::Role::ComboBox)).map(|n| n.rect()).find(|r| r.center().y > row.min.y && r.center().y < row.max.y)
    };
    let open_and_pick = |h: &mut egui_kittest::Harness<'static, aiscraft_ui::AisCraftApp>, row: &str, choice: &str| {
        for _ in 0..5 {
            if h.query_by_label(choice).is_some() {
                break;
            }
            let r = combo_by(h, row).expect("the combo box in its row");
            h.event(egui::Event::PointerMoved(r.center()));
            h.run_steps(1);
            h.event(egui::Event::PointerButton { pos: r.center(), button: egui::PointerButton::Primary, pressed: true, modifiers: egui::Modifiers::NONE });
            h.event(egui::Event::PointerButton { pos: r.center(), button: egui::PointerButton::Primary, pressed: false, modifiers: egui::Modifiers::NONE });
            h.run_steps(4);
        }
        h.get_by_label(choice).click();
        h.run_steps(4);
    };
    assert!(h.query_by_label("Wie in AIS.chat (Katja)").is_none(), "closed lists show no entries");
    open_and_pick(&mut h, "Hörprobe", "Conrad");
    step_until(&mut h, "Conrad chosen", |_| engine.state().settings.voice == "de-DE-Conrad");
    open_and_pick(&mut h, "Nur Sprache", "An");
    step_until(&mut h, "„Nur Sprache“ on", |_| engine.state().settings.speech_only == Some(true));
    // Back to AIS.chat's choice.
    open_and_pick(&mut h, "Hörprobe", "Wie in AIS.chat (Katja)");
    step_until(&mut h, "AIS.chat's voice again", |_| engine.state().settings.voice.is_empty());
}
