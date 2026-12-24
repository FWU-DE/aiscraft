//! The views (#303, `design/ansichten`): the question on a first start, what the short sidebar and
//! the small composer show, and that hiding switches nothing off. Headless, no window.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

mod common;

use std::time::Duration;

use aiscraft_engine::{Engine, Options};
use aiscraft_ui::AisCraftApp;
use aiscraft_ui::theme::OmarchyTheme;
use common::{chosen, click_until, press_until, step_until};
use egui::accesskit::Role;
use egui_kittest::kittest::{By, NodeT, Queryable};
use serde_json::json;

type Harness = egui_kittest::Harness<'static, AisCraftApp>;

fn harness(engine: &Engine) -> Harness {
    let e = engine.clone();
    let mut h = egui_kittest::Harness::builder()
        .with_size(egui::vec2(1280.0, 860.0))
        .allow_missing_glyphs()
        .build_eframe(move |cc| common::app(cc, &e, None, OmarchyTheme::none()));
    h.run_steps(4);
    h
}

/// A profile past the welcome, in `view`.
fn engine(view: &str) -> Engine {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    engine.call("settings.set", json!({"key": "look_chosen", "value": true})).unwrap();
    // A second service: the profile is set up, no welcome opens.
    engine.call("backend.add", json!({"kind": "openai", "name": "Weg", "base_url": "http://127.0.0.1:9/v1"})).unwrap();
    let id = engine.state().backends.iter().find(|b| b.config.name == "Weg").unwrap().config.id.clone();
    engine.call("chat.select_model", json!({"backend": id, "model": "m"})).unwrap();
    engine.call("view.set", json!({"view": view})).unwrap();
    engine
}

fn shows(h: &Harness, label: &str) -> bool {
    h.query_all_by_label(label).next().is_some()
}

fn wait(engine: &Engine, what: &str, done: impl Fn(&aiscraft_engine::State) -> bool) {
    assert!(engine.wait_for(Duration::from_secs(5), done), "{what}");
}

/// After the look: nothing is preselected, „Weiter“ waits for a choice, then come the services.
#[test]
fn a_first_start_asks_what_the_app_is_for() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let mut h = harness(&engine);
    press_until(&mut h, "Weiter", "the question", |h| shows(h, "Wofür nutzt du AIS.ChatCraft vor allem?"));
    let next_off = |h: &Harness| h.query_by_label("Weiter").is_some_and(|n| n.accesskit_node().is_disabled());
    step_until(&mut h, "„Weiter“ waits", next_off);
    for card in ["Für den Büroalltag", "Für den Unterricht", "Für alles"] {
        assert!(!chosen(&h, card), "{card} is not preselected");
    }
    click_until(&mut h, "Für den Unterricht", "the card is chosen", |h| chosen(h, "Für den Unterricht"));
    assert!(!engine.state().settings.view_chosen, "nothing applies before „Weiter“");
    press_until(&mut h, "Weiter", "the services follow", |h| shows(h, "Welche Dienste möchtest du nutzen?"));
    wait(&engine, "teaching", |s| s.settings.view == "teaching" && s.settings.view_chosen);
    // Never again: the welcome (no service yet) goes from the look straight to the services.
    let mut h = harness(&engine);
    click_until(&mut h, "Weiter", "the services", |h| shows(h, "Welche Dienste möchtest du nutzen?"));
    assert_eq!(engine.state().settings.view, "teaching");
}

/// „Büroalltag“ shows no creation; „Mehr Funktionen“ reaches it, and the settings bring it back.
#[test]
fn hidden_areas_stay_one_click_away() {
    let engine = engine("office");
    engine.call("project.create", json!({"name": "Biologie 7b"})).unwrap();
    let mut h = harness(&engine);
    for there in ["Start", "Geplant", "Bots", "Dein Tag"] {
        assert!(shows(&h, there), "{there}");
    }
    for gone in ["Erstellen", "Projekte", "Entdecken", "Biologie 7b", "Arbeitsblatt"] {
        assert!(!shows(&h, gone), "{gone}");
    }
    press_until(&mut h, "Mehr Funktionen", "the menu", |h| shows(h, "Seitenleiste anpassen"));
    press_until(&mut h, "Projekte", "the project shows in the sidebar", |h| shows(h, "Biologie 7b") && !shows(h, "Seitenleiste anpassen"));
    assert!(!engine.state().settings.view_areas.projects, "only for now");
    // Another area takes its place.
    press_until(&mut h, "Bots", "the bots unfold", |h| shows(h, "Neuer Bot") && !shows(h, "Biologie 7b"));
    press_until(&mut h, "Mehr Funktionen", "the menu", |h| shows(h, "Seitenleiste anpassen"));
    press_until(&mut h, "Seitenleiste anpassen", "the settings", |h| shows(h, "Alle Schalter zeigen"));
    assert!(shows(&h, "Erweitert") && !shows(&h, "Tresor"), "few people's parts are folded");
    let switch = By::new().label("Projekte").role(Role::CheckBox);
    h.get(switch).click();
    h.run_steps(4);
    wait(&engine, "projects on", |s| s.settings.view_areas.projects && s.settings.view == "office");
    click_until(&mut h, "Unterricht", "the other view", |h| chosen(h, "Unterricht"));
    wait(&engine, "teaching", |s| s.settings.view == "teaching" && s.settings.view_areas.create && !s.settings.view_areas.schedules);
    click_until(&mut h, "Alles", "everything", |h| shows(h, "Tresor") && !shows(h, "Mehr Funktionen"));
    wait(&engine, "all", |s| s.settings.view == "all" && s.settings.all_controls);
}

/// What the person changed stands as a mark next to the plus; its × takes it back.
#[test]
fn changes_show_as_marks_in_the_small_composer() {
    let engine = engine("teaching");
    let mut h = harness(&engine);
    assert!(!shows(&h, "Quellen") && !shows(&h, "Stil: Knapp"), "nothing changed, no mark");
    engine.call("chat.set_style", json!({"style": "concise"})).unwrap();
    engine.call("chat.set_sources", json!({"tools": false})).unwrap();
    step_until(&mut h, "both marks", |h| shows(h, "Stil: Knapp") && h.query_by_label_contains(" von 4 zurücksetzen").is_some());
    press_until(&mut h, "Stil: Knapp", "its choice opens", |h| shows(h, "Formell"));
    h.key_press(egui::Key::Escape);
    step_until(&mut h, "closed", |h| !shows(h, "Formell"));
    press_until(&mut h, "Stil: Knapp zurücksetzen", "the mark goes", |h| !shows(h, "Stil: Knapp"));
    assert!(engine.state().selection.sources.style.is_none());
    h.get(By::new().label_contains(" von 4 zurücksetzen")).click();
    h.run_steps(4);
    wait(&engine, "sources back", |s| s.selection.sources.tools);
    // A card on the start page asks for the topic; × makes it a normal message again.
    press_until(&mut h, "H5P-Quiz", "the mark", |h| shows(h, "H5P-Quiz zurücksetzen"));
    press_until(&mut h, "H5P-Quiz zurücksetzen", "a normal message again", |h| !shows(h, "H5P-Quiz zurücksetzen"));
    // The menu itself.
    press_until(&mut h, "Anhängen und einstellen", "the menu", |h| shows(h, "Sprachmodus starten"));
    press_until(&mut h, "Etwas erstellen", "its page", |h| shows(h, "Leeres Dokument"));
    press_until(&mut h, "Leeres Dokument", "an empty document", |h| !shows(h, "Leeres Dokument"));
    wait(&engine, "a document", |s| s.artifacts.len() == 1);
    // Every switch in the composer, as in „Alles“, without changing the view.
    engine.call("view.set", json!({"all_controls": true})).unwrap();
    step_until(&mut h, "the switches", |h| shows(h, "Quellen") && !shows(h, "Anhängen und einstellen"));
    assert_eq!(engine.state().settings.view, "teaching");
}

/// What needs the person shows although its area is hidden: a failed schedule, in the sidebar.
#[test]
fn a_failed_schedule_shows_in_a_view_without_schedules() {
    let engine = engine("teaching");
    let id = engine.state().selection.backend_id.clone();
    let s = engine.call("schedule.create", json!({"title": "Wochenbericht", "prompt": "Bericht", "cron": "0 14 * * 5", "backend": id, "model": "m"})).unwrap()
        ["id"]
        .clone();
    let mut h = harness(&engine);
    assert!(!shows(&h, "Geplant"));
    let _ = engine.call("schedule.run", json!({"id": s}));
    assert!(engine.wait_for(Duration::from_secs(30), |s| s.schedules[0].issue.is_some()), "the run failed");
    step_until(&mut h, "the failed run", |h| h.query_by_label_contains("Wochenbericht · ").is_some());
    engine.call("view.set", json!({"view": "office"})).unwrap();
    step_until(&mut h, "and on the start page", |h| h.query_by_label_contains("Wochenbericht, Gescheitert").is_some());
}
