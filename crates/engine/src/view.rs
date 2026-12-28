//! Ansichten (#303): what the window shows first. „Büroalltag“, „Unterricht“ or „Alles“ set which
//! areas stand in the sidebar and whether the composer shows every switch; each can be changed on
//! its own. Only what is shown changes: commands, tools, search and schedules stay the same.

use futures::future::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use aiscraft_core::{Error, Result};

use crate::commands::CommandSpec;
use crate::{Ctx, Settings};

/// Accepted values of the `view` setting: Büroalltag, Unterricht, Alles.
pub const VIEWS: &[&str] = &["office", "teaching", "all"];

/// The areas the sidebar shows; a hidden one stays reachable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ViewAreas {
    /// Geplant: schedules and background tasks.
    pub schedules: bool,
    pub bots: bool,
    pub projects: bool,
    /// Erstellen: documents, worksheets, quizzes, learning apps, pictures.
    pub create: bool,
    /// Entdecken: assistants and learning scenarios from AIS.chat.
    pub explore: bool,
}

impl Default for ViewAreas {
    fn default() -> Self {
        Self { schedules: true, bots: true, projects: true, create: true, explore: true }
    }
}

impl ViewAreas {
    /// What a view shows before the person changes anything.
    pub fn of(view: &str) -> Self {
        match view {
            "office" => Self { schedules: true, bots: true, projects: false, create: false, explore: false },
            "teaching" => Self { schedules: false, bots: false, projects: true, create: true, explore: true },
            _ => Self::default(),
        }
    }

    fn area(&mut self, name: &str) -> Option<&mut bool> {
        match name {
            "schedules" => Some(&mut self.schedules),
            "bots" => Some(&mut self.bots),
            "projects" => Some(&mut self.projects),
            "create" => Some(&mut self.create),
            "explore" => Some(&mut self.explore),
            _ => None,
        }
    }
}

/// People who used the app before there were views keep „Alles“ and are not asked: their stored
/// settings lack the key, or (nothing stored) they have chats.
pub(crate) fn keep_for_existing(settings: &mut Settings, stored: Option<&Value>, has_chats: bool) {
    let known = stored.is_some_and(|v| v.get("view_chosen").is_some());
    if !known && (stored.is_some() || has_chats) {
        settings.view_chosen = true;
    }
}

/// `view.set`: a view brings its own areas and composer; areas and switches named along with it
/// (or alone) are changed on top.
async fn set(c: Ctx, p: Value) -> Result<Value> {
    let _one = c.settings_lock();
    let mut settings = c.state().settings.clone();
    let (view, areas, all) = (p.get("view"), p.get("areas"), p.get("all_controls"));
    if view.is_none() && areas.is_none() && all.is_none() {
        return Err(Error::invalid("view, areas oder all_controls angeben"));
    }
    if let Some(v) = view {
        let v = v.as_str().filter(|v| VIEWS.contains(v)).ok_or_else(|| Error::invalid(format!("view: möglich sind {}", VIEWS.join(", "))))?;
        settings.view = v.into();
        settings.view_areas = ViewAreas::of(v);
        settings.all_controls = v == "all";
        settings.view_chosen = true;
    }
    if let Some(v) = areas {
        let map = v.as_object().ok_or_else(|| Error::invalid("areas muss ein Objekt sein, z. B. {\"bots\": true}"))?;
        for (name, on) in map {
            let area = settings.view_areas.area(name).ok_or_else(|| Error::invalid(format!("Unbekannter Bereich {name}")))?;
            *area = on.as_bool().ok_or_else(|| Error::invalid(format!("{name} muss true oder false sein")))?;
        }
    }
    if let Some(v) = all {
        settings.all_controls = v.as_bool().ok_or_else(|| Error::invalid("all_controls muss true oder false sein"))?;
    }
    c.store(|st| st.set_setting("settings", &serde_json::to_value(&settings)?))?;
    let out = json!({"view": settings.view, "areas": settings.view_areas, "all_controls": settings.all_controls});
    c.update(|s| s.settings = settings);
    Ok(out)
}

fn run_set(c: Ctx, p: Value) -> BoxFuture<'static, Result<Value>> {
    Box::pin(set(c, p))
}

pub(crate) const COMMANDS: &[CommandSpec] = &[CommandSpec {
    id: "view.set",
    label: "Ansicht ändern",
    group: "Einstellungen",
    shortcut: None,
    params: "view?: office|teaching|all (Büroalltag, Unterricht, Alles; setzt Bereiche und Eingabefeld passend), areas?: {schedules?, bots?, projects?, create?, explore?: bool}, all_controls?: bool (alle Schalter im Eingabefeld zeigen)",
    palette: false,
    run: run_set,
}];
