//! The tabs of the side panel (Jan: „mehrere Seitenleisten wie in Buzz“). Contents (documents,
//! whiteboards, worksheets) and connector views (MCP Apps, #74) sit side by side as tabs; one is
//! in front. Tabs behind it keep their state: a content stays loaded in the window, a view keeps
//! running (its webview or docked window is only hidden).
//!
//! `open_artifact` stays what it was, the content shown next to the chat; it is the front tab
//! whenever a content is in front. Every place that opens or closes a content keeps working
//! unchanged: [`sync`] runs after each state change (`Ctx::update`) and keeps the tabs in step.

use aiscraft_core::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::opt_str;
use crate::{Ctx, State};

/// Most tabs at once; opening one more drops the oldest content tab behind the front.
pub const MAX_TABS: usize = 12;

/// One tab of the side panel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PanelTab {
    /// A content (artifact) by id.
    Artifact { id: String },
    /// A connector view by its number among the open views (`panel_views`).
    View { id: u64 },
}

/// The side panel's tabs in their order, and the one in front.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PanelTabs {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tabs: Vec<PanelTab>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active: Option<PanelTab>,
    /// Opened with nothing in it (`panel.toggle`): it shows the empty state. Gone as soon as a
    /// tab opens, so closing the last tab closes the panel as before.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub empty_open: bool,
}

impl State {
    /// The connector view in front of the side panel, if a view is in front.
    pub fn active_view(&self) -> Option<&crate::DockedView> {
        match &self.panel.active {
            Some(PanelTab::View { id }) => self.panel_views.iter().find(|v| v.id == *id),
            _ => None,
        }
    }

    /// The content in front of the side panel, if a content is in front.
    pub fn active_panel_artifact(&self) -> Option<&str> {
        match &self.panel.active {
            Some(PanelTab::Artifact { id }) => Some(id.as_str()),
            _ => None,
        }
    }

    /// The name a tab shows.
    pub fn tab_title(&self, tab: &PanelTab) -> String {
        match tab {
            PanelTab::Artifact { id } => self.artifacts.iter().find(|a| &a.id == id).map(|a| a.title.clone()).unwrap_or_default(),
            PanelTab::View { id } => self.panel_views.iter().find(|v| v.id == *id).map(|v| v.title.clone()).unwrap_or_default(),
        }
    }
}

/// Keep the tabs in step with the state after a change (`before`: the content shown next to
/// the chat before it). A newly shown content gets a tab in front; a closed one loses its tab;
/// contents that were deleted or lifted into a window of their own and views that closed leave;
/// views that opened get a tab. When the front tab goes, its neighbour comes to the front.
pub(crate) fn sync(s: &mut State, before: Option<&str>) {
    let now = s.open_artifact.clone();
    let p = &mut s.panel;
    let mut front_left_at = None;
    // A content closed from the panel (not swapped for another one): its tab goes.
    if let (Some(old), None) = (before, now.as_deref())
        && let Some(i) = p.tabs.iter().position(|t| matches!(t, PanelTab::Artifact { id } if id == old))
    {
        p.tabs.remove(i);
        front_left_at = Some(i);
    }
    // Gone: deleted contents, contents in a window of their own, closed views.
    let artifacts = &s.artifacts;
    let detached = &s.detached;
    let views = &s.panel_views;
    let mut i = 0;
    while i < p.tabs.len() {
        let keep = match p.tabs.get(i) {
            Some(PanelTab::Artifact { id }) => artifacts.iter().any(|a| &a.id == id) && !detached.iter().any(|d| &d.id == id),
            Some(PanelTab::View { id }) => views.iter().any(|v| v.id == *id),
            None => false,
        };
        if keep {
            i += 1;
        } else {
            if p.active.as_ref() == p.tabs.get(i) {
                front_left_at = Some(i);
            }
            p.tabs.remove(i);
        }
    }
    // Views without a tab yet (just docked): at the end.
    for v in views {
        let tab = PanelTab::View { id: v.id };
        if !p.tabs.contains(&tab) {
            p.tabs.push(tab);
        }
    }
    // A content newly shown next to the chat: its tab, in front.
    if let Some(id) = now.as_deref().filter(|id| artifacts.iter().any(|a| &a.id == id) && !detached.iter().any(|d| &d.id == id)) {
        let tab = PanelTab::Artifact { id: id.to_string() };
        if !p.tabs.contains(&tab) {
            // Next to the front tab, as a browser opens a tab.
            let at = p.active.as_ref().and_then(|a| p.tabs.iter().position(|t| t == a)).map_or(p.tabs.len(), |i| i + 1);
            p.tabs.insert(at.min(p.tabs.len()), tab.clone());
        }
        if before != Some(id) || p.active.is_none() {
            p.active = Some(tab);
        }
    }
    // Too many: the oldest content tabs behind the front leave first.
    while p.tabs.len() > MAX_TABS {
        let Some(i) = p.tabs.iter().position(|t| matches!(t, PanelTab::Artifact { .. }) && Some(t) != p.active.as_ref()) else { break };
        p.tabs.remove(i);
    }
    // The front tab still there? Else its neighbour (the one that took its place, or the last).
    if p.active.as_ref().is_none_or(|a| !p.tabs.contains(a)) {
        p.active = match front_left_at {
            Some(i) => p.tabs.get(i).or_else(|| p.tabs.last()).cloned(),
            None => p.tabs.last().cloned(),
        };
    }
    // Something is in it now: no longer the empty panel.
    if !p.tabs.is_empty() {
        p.empty_open = false;
    }
    // A content in front is the one shown next to the chat.
    if let Some(PanelTab::Artifact { id }) = &p.active
        && s.open_artifact.as_deref() != Some(id.as_str())
    {
        s.open_artifact = Some(id.clone());
    }
}

/// The tab named by `artifact` or `view` in the params; without either, the front tab.
fn tab_param(s: &State, p: &Value) -> Result<Option<PanelTab>> {
    let artifact = opt_str(p, "artifact").filter(|a| !a.is_empty());
    let view = p.get("view").filter(|v| !v.is_null());
    match (artifact, view) {
        (Some(_), Some(_)) => Err(Error::invalid("Entweder artifact oder view angeben, nicht beides")),
        (Some(id), None) => Ok(Some(PanelTab::Artifact { id })),
        (None, Some(v)) => {
            let id = v.as_u64().ok_or_else(|| Error::invalid("view muss eine Zahl sein (Nummer der Ansicht)"))?;
            Ok(Some(PanelTab::View { id }))
        }
        (None, None) => Ok(s.panel.active.clone()),
    }
}

/// `panel.show`: bring a tab to the front.
pub(crate) async fn show(c: Ctx, p: Value) -> Result<Value> {
    let tab = tab_param(&c.state(), &p)?.ok_or_else(|| Error::invalid("artifact (Text) oder view (Zahl) fehlt"))?;
    c.update(|s| {
        if !s.panel.tabs.contains(&tab) {
            return Err(Error::not_found("Diesen Tab gibt es in der Seitenleiste nicht"));
        }
        if let PanelTab::Artifact { id } = &tab {
            s.open_artifact = Some(id.clone());
        }
        s.panel.active = Some(tab.clone());
        Ok(())
    })?;
    Ok(json!({"active": tab}))
}

/// `panel.close`: close a tab (the front one without params). A view closes; a content only
/// leaves the panel and stays saved.
pub(crate) async fn close(c: Ctx, p: Value) -> Result<Value> {
    let Some(tab) = tab_param(&c.state(), &p)? else {
        // No tab: the empty panel closes, if it is open.
        let was_open = c.update(|s| std::mem::replace(&mut s.panel.empty_open, false));
        return Ok(json!({"closed": was_open}));
    };
    if !c.state().panel.tabs.contains(&tab) {
        return Ok(json!({"closed": false}));
    }
    match &tab {
        PanelTab::View { id } => {
            crate::apps::close_view(&c, *id);
        }
        PanelTab::Artifact { id } => c.update(|s| {
            if s.open_artifact.as_deref() == Some(id.as_str()) {
                // `sync` takes the tab away and brings the neighbour to the front.
                s.open_artifact = None;
            } else {
                s.panel.tabs.retain(|t| t != &tab);
            }
        }),
    }
    Ok(json!({"closed": true}))
}

/// `panel.toggle`: open the side panel with nothing in it (its empty state), or close it again.
/// With tabs in it the panel is open anyway and stays so.
pub(crate) async fn toggle(c: Ctx, _p: Value) -> Result<Value> {
    let open = c.update(|s| {
        if s.panel.tabs.is_empty() {
            s.panel.empty_open = !s.panel.empty_open;
            s.panel.empty_open
        } else {
            true
        }
    });
    Ok(json!({"open": open}))
}

/// `panel.next`: the next tab to the front (`back: true` the one before), round.
pub(crate) async fn next(c: Ctx, p: Value) -> Result<Value> {
    let back = p.get("back").and_then(Value::as_bool).unwrap_or(false);
    let s = c.state();
    let n = s.panel.tabs.len();
    if n == 0 {
        return Ok(json!({"active": null}));
    }
    let at = s.panel.active.as_ref().and_then(|a| s.panel.tabs.iter().position(|t| t == a)).unwrap_or(0);
    let to = if back { (at + n - 1) % n } else { (at + 1) % n };
    let Some(tab) = s.panel.tabs.get(to).cloned() else { return Ok(json!({"active": null})) };
    drop(s);
    show(c, json!(tab_json(&tab))).await
}

fn tab_json(tab: &PanelTab) -> Value {
    match tab {
        PanelTab::Artifact { id } => json!({"artifact": id}),
        PanelTab::View { id } => json!({"view": id}),
    }
}

pub(crate) static COMMANDS: &[crate::CommandSpec] = &[
    crate::CommandSpec {
        id: "panel.show",
        label: "Tab der Seitenleiste zeigen",
        group: "Ansicht",
        shortcut: None,
        params: "artifact?: string (Inhalt) oder view?: number (Ansicht). Holt den Tab nach vorn",
        palette: false,
        run: |c, p| Box::pin(show(c, p)),
    },
    crate::CommandSpec {
        id: "panel.close",
        label: "Tab der Seitenleiste schließen",
        group: "Ansicht",
        shortcut: None,
        params: "artifact?: string oder view?: number (ohne: der vordere Tab). Eine Ansicht schließt, ein Inhalt bleibt gespeichert",
        palette: false,
        run: |c, p| Box::pin(close(c, p)),
    },
    crate::CommandSpec {
        id: "panel.next",
        label: "Nächster Tab der Seitenleiste",
        group: "Ansicht",
        shortcut: None,
        params: "back?: bool (der vorige statt der nächste)",
        palette: true,
        run: |c, p| Box::pin(next(c, p)),
    },
    crate::CommandSpec {
        id: "panel.toggle",
        label: "Seitenleiste rechts ein/aus",
        group: "Ansicht",
        shortcut: None,
        params: "",
        palette: true,
        run: |c, p| Box::pin(toggle(c, p)),
    },
];
