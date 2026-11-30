//! Running in the background (#149): tray, quit warning, autostart, keeping the computer awake.
//! No test creates a tray icon, an autostart entry or a wake lock: the app's [`System`] is a fake.

use std::sync::{Arc, Mutex};

use serde_json::json;

use crate::background::System;
use crate::tests::engine_with_recording;
use crate::{Engine, JobKind, Options};

/// Records what the app was asked to do; fails when told to.
#[derive(Default)]
struct FakeSystem {
    autostart: Mutex<Vec<bool>>,
    fail: bool,
}

impl System for FakeSystem {
    fn set_autostart(&self, on: bool) -> Result<(), String> {
        if self.fail {
            return Err("Der Autostart-Eintrag ließ sich nicht schreiben".into());
        }
        self.autostart.lock().unwrap().push(on);
        Ok(())
    }
}

/// Defaults (owner's decision 2026-11-30): the tray on, keeping awake and autostart off; the first
/// close into the tray gives the hint once; without a tray icon closing quits as before.
#[test]
fn closing_the_window_keeps_the_engine_in_the_tray_and_hints_once() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let s = engine.state().settings.clone();
    assert!(s.tray, "the tray is on by default");
    assert!(!s.keep_awake && !s.autostart && !s.tray_hint_shown);
    // No tray icon (tests, the CLI, a desktop without one): the window close quits.
    assert_eq!(engine.call("app.window_closed", json!({})).unwrap(), json!({"tray": false, "hint": false}));
    engine.set_system(None, true, false);
    assert_eq!(engine.call("app.window_closed", json!({})).unwrap(), json!({"tray": true, "hint": true}));
    assert!(engine.state().settings.tray_hint_shown);
    assert_eq!(engine.call("app.window_closed", json!({})).unwrap(), json!({"tray": true, "hint": false}), "the hint comes once");
    // The engine still runs commands after the window went into the tray.
    assert!(engine.call("app.quit_check", json!({})).is_ok());
    // Switched off: closing quits again.
    engine.call("settings.set", json!({"key": "tray", "value": false})).unwrap();
    assert_eq!(engine.call("app.window_closed", json!({})).unwrap()["tray"], false);
}

/// Quitting says what stops: a running task, an answer being written, schedules, watches and
/// check-ins due within a day; with nothing of that it quits at once, otherwise only on `confirm`.
#[test]
fn quitting_lists_what_stops_and_needs_a_confirm() {
    let (engine, _) = engine_with_recording("ok");
    let out = engine.call("app.quit", json!({})).unwrap();
    assert_eq!(out["quit"], true, "nothing stops: quit at once");
    assert_eq!(engine.state().background.quit, 1);

    engine.call("schedule.create", json!({"title": "Morgenplan", "prompt": "Was steht an?", "cron": "*/30 * * * *"})).unwrap();
    engine.call("schedule.create", json!({"title": "Vertretungsplan", "prompt": "Prüfe", "cron": "*/30 * * * *", "watch": true})).unwrap();
    engine.call("schedule.create", json!({"title": "Antwort von Frau Yilmaz", "prompt": "Nachfragen", "at": "in 2 Stunden"})).unwrap();
    engine.call("schedule.create", json!({"title": "Jahresrückblick", "prompt": "Rückblick", "at": "in 20 Tagen"})).unwrap();
    let paused = engine.call("schedule.create", json!({"title": "Pausiert", "prompt": "x", "cron": "*/30 * * * *"})).unwrap();
    engine.call("schedule.update", json!({"id": paused["id"], "enabled": false})).unwrap();
    let job = crate::tasks::Running::start(engine.ctx(), "task-chat", JobKind::Task, "Elternbrief prüfen");

    let stops: Vec<String> = serde_json::from_value(engine.call("app.quit_check", json!({})).unwrap()["stops"].clone()).unwrap();
    let all = stops.join("\n");
    assert!(all.contains("Hintergrundaufgabe „Elternbrief prüfen“ läuft gerade"), "{all}");
    assert!(all.contains("Zeitplan „Morgenplan“ läuft nicht"), "{all}");
    assert!(all.contains("Beobachtung „Vertretungsplan“"), "{all}");
    assert!(all.contains("Nachfrage „Antwort von Frau Yilmaz“"), "{all}");
    assert!(!all.contains("Jahresrückblick"), "only what is due within a day: {all}");
    assert!(!all.contains("Pausiert"), "paused schedules do not stop: {all}");

    let out = engine.call("app.quit", json!({})).unwrap();
    assert_eq!(out["quit"], false, "without confirm nothing happens");
    assert_eq!(out["stops"].as_array().unwrap().len(), stops.len());
    assert_eq!(engine.state().background.quit, 1);
    let out = engine.call("app.quit", json!({"confirm": true})).unwrap();
    assert_eq!(out["quit"], true);
    assert_eq!(engine.state().background.quit, 2, "the window closes for real");
    drop(job);
    assert!(!crate::what_stops(&engine.state(), crate::now_ms()).iter().any(|l| l.contains("Elternbrief")));

    // Many things: at most eight lines, the rest counted.
    let _jobs: Vec<_> = (0..12).map(|i| crate::tasks::Running::start(engine.ctx(), &format!("c{i}"), JobKind::Task, &format!("Aufgabe {i}"))).collect();
    let stops = crate::what_stops(&engine.state(), crate::now_ms());
    assert_eq!(stops.len(), 8);
    assert!(stops.last().unwrap().starts_with("und "), "{stops:?}");
}

/// „Beim Anmelden starten“ goes through the app; without one (CLI, tests) it is refused and the
/// setting stays; a failure is named and changes nothing. `settings.set` cannot switch it.
#[test]
fn autostart_goes_through_the_app_and_is_off_by_default() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    assert!(engine.call("app.autostart", json!({"on": true})).is_err(), "no app: nothing to switch");
    assert!(!engine.state().settings.autostart);
    assert!(!engine.state().background.autostart_available);
    assert!(engine.call("settings.set", json!({"key": "autostart", "value": true})).is_err());
    assert!(engine.call("app.autostart", json!({})).is_err(), "on is required");

    let fake = Arc::new(FakeSystem::default());
    engine.set_system(Some(fake.clone()), true, true);
    assert!(engine.state().background.autostart_available);
    assert_eq!(engine.call("app.autostart", json!({"on": true})).unwrap()["on"], true);
    assert!(engine.state().settings.autostart);
    engine.call("app.autostart", json!({"on": false})).unwrap();
    assert!(!engine.state().settings.autostart);
    assert_eq!(*fake.autostart.lock().unwrap(), vec![true, false]);

    let broken = Arc::new(FakeSystem { fail: true, ..Default::default() });
    engine.set_system(Some(broken), true, true);
    let err = engine.call("app.autostart", json!({"on": true})).unwrap_err();
    assert!(err.message.contains("Beim Anmelden starten"), "{}", err.message);
    assert!(!engine.state().settings.autostart, "a failure changes nothing");
}

/// „Rechner wach halten“ is off by default; on, it is wanted only while a schedule is active or
/// work runs.
#[test]
fn keep_awake_only_when_on_and_something_is_planned() {
    let (engine, _) = engine_with_recording("ok");
    let wanted = |e: &Engine| crate::keep_awake_wanted(&e.state());
    assert!(!engine.state().settings.keep_awake);
    let sched = engine.call("schedule.create", json!({"title": "Morgenplan", "prompt": "x", "cron": "0 7 * * *"})).unwrap();
    assert!(!wanted(&engine), "off by default, even with a schedule");

    engine.set_system(None, true, true);
    let out = engine.call("app.keep_awake", json!({"on": true})).unwrap();
    assert_eq!(out, json!({"on": true, "available": true, "wanted": true}));
    assert!(engine.state().settings.keep_awake);
    engine.call("schedule.update", json!({"id": sched["id"], "enabled": false})).unwrap();
    assert!(!wanted(&engine), "nothing planned: the computer may sleep");
    let job = crate::tasks::Running::start(engine.ctx(), "t", JobKind::Task, "Recherche");
    assert!(wanted(&engine), "a running task keeps it awake");
    drop(job);
    assert!(!wanted(&engine));
    engine.set_awake(true);
    assert!(engine.state().background.awake);

    engine.call("settings.set", json!({"key": "keep_awake", "value": false})).unwrap();
    assert!(!engine.call("app.keep_awake", json!({"on": false})).unwrap()["wanted"].as_bool().unwrap());
    assert!(engine.call("app.keep_awake", json!({"on": "ja"})).is_err());
}
