//! Running in the background (#149): closing the window keeps AIS.ChatCraft in the system tray
//! (Infobereich), so schedules, page watches, check-ins and background tasks keep working. Quitting
//! first says what would stop. Optional: start when the person signs in, and keep the computer
//! awake while it is plugged in and something is planned.
//!
//! The tray icon, the autostart entry and the wake lock belong to the desktop app
//! (`apps/aiscraft`); it hands the engine a [`System`]. Engines without one (tests, the CLI)
//! keep the settings but touch nothing on the computer.

use std::sync::{Arc, PoisonError};

use aiscraft_core::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Ctx, JobKind, State, now_ms};

/// Schedules due within this time count as „stops soon“ when quitting.
pub const SOON_MS: i64 = 24 * 60 * 60 * 1000;
/// At most this many lines in the quit warning; the rest are counted.
const MAX_LINES: usize = 8;

/// What the desktop app can do on this computer. Tests hand the engine a fake.
pub trait System: Send + Sync {
    /// Start AIS.ChatCraft (in the tray, without a window) when the person signs in, or not.
    /// `Err` with a German message a person can act on.
    fn set_autostart(&self, on: bool) -> std::result::Result<(), String>;
}

/// What the app offers here, set by the app with [`crate::Engine::set_system`].
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackgroundState {
    /// The app has a tray icon: closing the window keeps it running (when `settings.tray`).
    pub tray: bool,
    /// „Beim Anmelden starten“ can be set on this computer.
    pub autostart_available: bool,
    /// „Rechner wach halten“ works on this system.
    pub keep_awake_available: bool,
    /// The computer is kept awake right now.
    pub awake: bool,
    /// Increases with every `app.quit` that went through: the window closes for real.
    pub quit: u64,
}

/// Lines for the quit warning: what stops when AIS.ChatCraft ends now. Empty: nothing.
pub fn what_stops(state: &State, now: i64) -> Vec<String> {
    let mut lines = Vec::new();
    for job in &state.running {
        let what = match job.kind {
            JobKind::Task => "Hintergrundaufgabe",
            JobKind::Schedule => "Zeitplan",
            JobKind::Watch => "Beobachtung",
        };
        lines.push(format!("{what} „{}“ läuft gerade und bricht ab", job.title));
    }
    let answers = state.generating.iter().filter(|id| !state.running.iter().any(|j| &j.id == *id)).count();
    match answers {
        0 => {}
        1 => lines.push("Eine Antwort wird gerade geschrieben und bricht ab".to_string()),
        n => lines.push(format!("{n} Antworten werden gerade geschrieben und brechen ab")),
    }
    for run in state.research.runs.iter().filter(|r| r.status == "running") {
        lines.push(format!("Recherche „{}“ läuft gerade und bricht ab", run.question.chars().take(80).collect::<String>()));
    }
    let mut soon: Vec<(i64, &crate::schedules::Schedule)> =
        state.schedules.iter().filter_map(|s| crate::schedules::next_run(s, now).filter(|t| *t <= now.saturating_add(SOON_MS)).map(|t| (t, s))).collect();
    soon.sort_by_key(|(t, _)| *t);
    for (t, s) in soon {
        let what = if s.watch {
            "Beobachtung"
        } else if s.run_at.is_some() {
            "Nachfrage"
        } else {
            "Zeitplan"
        };
        lines.push(format!("{what} „{}“ läuft nicht ({})", s.title, crate::friendly_time(t, now)));
    }
    if lines.len() > MAX_LINES {
        let more = lines.len() - (MAX_LINES - 1);
        lines.truncate(MAX_LINES - 1);
        lines.push(format!("und {more} weitere"));
    }
    lines
}

/// Keep the computer awake now? Only when the person switched it on and something is planned or
/// running: an active schedule (watches and check-ins are schedules too), a task, a research.
pub fn keep_awake_wanted(state: &State) -> bool {
    state.settings.keep_awake
        && (state.schedules.iter().any(|s| s.enabled && crate::schedules::next_run(s, now_ms()).is_some())
            || !state.running.is_empty()
            || state.research.runs.iter().any(|r| r.status == "running"))
}

/// `app.quit_check`: what would stop.
pub(crate) async fn quit_check(c: Ctx) -> Result<Value> {
    Ok(json!({"stops": what_stops(&c.state(), now_ms())}))
}

/// `app.quit`: end AIS.ChatCraft. With something that would stop and no `confirm`, nothing
/// happens and the answer lists it, so the person can decide.
pub(crate) async fn quit(c: Ctx, p: Value) -> Result<Value> {
    let stops = what_stops(&c.state(), now_ms());
    let confirm = p.get("confirm").and_then(Value::as_bool).unwrap_or(false);
    if !stops.is_empty() && !confirm {
        return Ok(json!({"quit": false, "stops": stops}));
    }
    let seq = c.update(|s| {
        s.background.quit = s.background.quit.wrapping_add(1);
        s.background.quit
    });
    Ok(json!({"quit": true, "seq": seq, "stops": stops}))
}

/// `app.window_closed`: the window went into the tray. The first time, a desktop notification
/// says where AIS.ChatCraft is now.
pub(crate) async fn window_closed(c: Ctx) -> Result<Value> {
    let state = c.state();
    if !(state.background.tray && state.settings.tray) {
        return Ok(json!({"tray": false, "hint": false}));
    }
    let hint = !state.settings.tray_hint_shown;
    if hint {
        save_setting(&c, |s| s.tray_hint_shown = true)?;
        if c.desktop_allowed() {
            crate::schedules::desktop_notify("AIS.ChatCraft", TRAY_HINT);
        }
    }
    Ok(json!({"tray": true, "hint": hint}))
}

/// The one-time hint after the first close.
pub const TRAY_HINT: &str =
    "AIS.ChatCraft läuft im Infobereich weiter, damit Zeitpläne, Beobachtungen und Aufgaben weiterlaufen. Beenden kannst du es über das Symbol im Infobereich.";

/// `app.autostart`: „Beim Anmelden starten“ on or off.
pub(crate) async fn autostart(c: Ctx, p: Value) -> Result<Value> {
    let on = p.get("on").and_then(Value::as_bool).ok_or_else(|| Error::invalid("Parameter on (ja/nein) fehlt"))?;
    let system = c.0.system.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Some(system) = system else {
        return Err(Error::refused("„Beim Anmelden starten“ gibt es nur in der Desktop-App"));
    };
    system.set_autostart(on).map_err(|e| Error::invalid(format!("Beim Anmelden starten: {e}")))?;
    save_setting(&c, |s| s.autostart = on)?;
    Ok(json!({"on": on}))
}

/// `app.keep_awake`: „Rechner wach halten, solange er am Strom hängt“ on or off.
pub(crate) async fn keep_awake(c: Ctx, p: Value) -> Result<Value> {
    let on = p.get("on").and_then(Value::as_bool).ok_or_else(|| Error::invalid("Parameter on (ja/nein) fehlt"))?;
    save_setting(&c, |s| s.keep_awake = on)?;
    let state = c.state();
    Ok(json!({"on": on, "available": state.background.keep_awake_available, "wanted": keep_awake_wanted(&state)}))
}

fn save_setting(c: &Ctx, f: impl FnOnce(&mut crate::Settings)) -> Result<()> {
    let _one = c.settings_lock();
    let mut settings = c.state().settings.clone();
    f(&mut settings);
    c.store(|st| st.set_setting("settings", &serde_json::to_value(&settings)?))?;
    c.update(|s| s.settings = settings);
    Ok(())
}

/// Called by [`crate::Engine::set_system`].
pub(crate) fn install(c: &Ctx, system: Option<Arc<dyn System>>, tray: bool, keep_awake_available: bool) {
    let autostart_available = system.is_some();
    *c.0.system.lock().unwrap_or_else(PoisonError::into_inner) = system;
    c.update(|s| {
        s.background.tray = tray;
        s.background.autostart_available = autostart_available;
        s.background.keep_awake_available = keep_awake_available;
    });
}

/// `background.model` (#198, Nod 0.10.12 „One model for background work“): one model for
/// schedules, check-ins and tasks, whoever starts them. Empty backend and model: each takes the
/// model of the chat it comes from, as before.
pub(crate) async fn set_model(c: Ctx, p: Value) -> Result<Value> {
    let backend: String = p.get("backend").and_then(Value::as_str).unwrap_or("").trim().chars().take(200).collect();
    let model: String = p.get("model").and_then(Value::as_str).unwrap_or("").trim().chars().take(200).collect();
    if backend.is_empty() != model.is_empty() {
        return Err(Error::invalid("Dienst und Modell gehören zusammen (beide leer: wie der Chat)"));
    }
    if !backend.is_empty() && c.state().backend(&backend).is_none() {
        return Err(Error::not_found(format!("Dienst {} nicht gefunden", backend.chars().take(40).collect::<String>())));
    }
    let _one = c.settings_lock();
    let mut settings = c.state().settings.clone();
    settings.background_backend = backend;
    settings.background_model = model;
    c.store(|st| st.set_setting("settings", &serde_json::to_value(&settings)?))?;
    let out = json!({"backend": settings.background_backend, "model": settings.background_model});
    c.update(|s| s.settings = settings);
    Ok(out)
}
