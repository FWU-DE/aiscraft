//! The card under a connector tool's result that has an interactive view (MCP Apps, #74). The
//! view opens as the side panel: on macOS and Windows a sandboxed webview embedded over the panel
//! (`embedded_view`, AGENTS.md: HTML only sandboxed), elsewhere the separate preview window lying
//! frameless over it; „Als Fenster“ shows it in the preview window of its own. What an open view puts into
//! the chat shows as an entry of its own, marked as coming from the view, not from the person.

use aiscraft_core::Message;
use egui::{Color32, RichText, Ui};
use serde_json::{Value, json};

use crate::app::AisCraftApp;
use crate::theme::Tokens;
use crate::widgets::{card, small_muted};

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

/// The look as a view gets it: light or dark, and the colours as CSS variables.
pub(crate) fn look(t: &Tokens) -> (&'static str, Value) {
    let styles = json!({
        "--color-background-primary": hex(t.bg),
        "--color-background-secondary": hex(t.surface),
        "--color-text-primary": hex(t.text),
        "--color-text-secondary": hex(t.muted),
        "--color-border-primary": hex(t.border),
        "--color-accent": hex(t.accent),
    });
    (if t.dark { "dark" } else { "light" }, styles)
}

/// Where a view opens as the side panel: embedded where the system webview can live in this
/// window, else the preview window docked over it.
pub(crate) fn view_place() -> &'static str {
    if cfg!(any(target_os = "macos", target_os = "windows")) { "panel" } else { "docked" }
}

/// Longest text of a view's entry shown in the chat.
const MAX_SHOWN: usize = 2000;

impl AisCraftApp {
    pub(crate) fn view_card(&mut self, ui: &mut Ui, m: &Message) {
        let Some(view) = m.tool_result.as_ref().and_then(|r| r.view.as_ref()) else { return };
        let t = self.tokens.clone();
        let source = self.state.connectors.iter().find(|k| k.id == view.connector).map(|k| k.name.clone()).unwrap_or_else(|| "Konnektor".into());
        // What the view shows: the result's own title (a document, a board) where it names one,
        // else the connector's.
        let named = view_title(view.structured.as_ref());
        let title = named.as_ref().map(|x| format!("„{x}“")).unwrap_or_else(|| source.clone());
        // Tool results go after 14 days (#287); without one the view has nothing to show.
        let expired = m.tool_result.as_ref().is_some_and(|r| r.expired);
        let open_here = self.state.panel_views.iter().find(|d| d.message == m.id).map(|d| d.id);
        card(&t).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(open) = open_here {
                        if ui.button("Schließen").on_hover_text("Die Ansicht neben dem Chat schließen").clicked() {
                            self.run("view.close", json!({"id": open}));
                        }
                    } else if expired {
                        // Nothing left to open.
                    } else if crate::widgets::accent_button(ui, &t, "Neben dem Chat öffnen")
                        .on_hover_text("Öffnet abgeschottet in der Seitenleiste, ohne Netz außer den Adressen, die der Konnektor nennt. Aktionen daraus fragen wie sonst auch.")
                        .clicked()
                    {
                        // The look's colours go along, so the view fits in.
                        let (theme, styles) = look(&t);
                        // The side panel: embedded where the system webview can live in this
                        // window, else the preview window docked over it.
                        let place = view_place();
                        self.run("view.open", json!({"message": m.id, "place": place, "theme": theme, "styles": styles}));
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.vertical(|ui| {
                            ui.add(egui::Label::new(RichText::new(&title).strong()).truncate());
                            let state = if open_here.is_some() {
                                "Neben dem Chat offen"
                            } else if expired {
                                "Ergebnis nach 14 Tagen gelöscht"
                            } else {
                                "Interaktive Ansicht"
                            };
                            let state = if named.is_some() { format!("{source} · {state}") } else { state.to_string() };
                            ui.add(egui::Label::new(small_muted(&t, state)).truncate());
                        });
                    });
                });
            });
            if let Some(reason) = &view.cancelled {
                ui.label(small_muted(&t, format!("Der Aufruf lief nicht ({reason}); die Ansicht zeigt das.")));
            }
        });
    }

    /// A view that came with the answer being written opens next to the chat by itself, once, if
    /// no view is there yet. Views of answers that were already there (an older chat opened, the
    /// app started) are only marked as seen.
    pub(crate) fn auto_open_view(&mut self) {
        let Some(conv) = self.state.current.clone() else { return };
        let live = self.state.is_generating(&conv);
        let fresh: Vec<(String, bool)> = self
            .state
            .messages
            .iter()
            .filter(|m| m.conversation_id == conv && !self.views_seen.contains(&m.id))
            .filter_map(|m| {
                let v = m.tool_result.as_ref()?.view.as_ref().filter(|v| v.cancelled.is_none())?;
                Some((m.id.clone(), self.view_may_open_itself(v)))
            })
            .collect();
        self.views_seen.extend(fresh.iter().map(|(id, _)| id.clone()));
        // Opening takes a moment (the view is loaded and checked): all are marked first, so
        // the next frame does not open another one meanwhile. The newest wins.
        if let Some((id, _)) = fresh.last().filter(|(_, ok)| *ok && live && self.state.panel_views.is_empty()) {
            let (theme, styles) = look(&self.tokens);
            let place = view_place();
            self.run("view.open", json!({"message": id, "place": place, "theme": theme, "styles": styles}));
        }
    }

    /// Whether a view may open without a click: its connector is trusted („Ohne Rückfrage
    /// erlauben“), or its tool changes something, so the call went through the trust check or
    /// the person's yes. A read-only call runs unasked; a page it smuggled in (prompt injection)
    /// waits for the button.
    fn view_may_open_itself(&self, v: &aiscraft_core::ToolView) -> bool {
        if self.state.settings.trusted_connectors.contains(&v.connector) {
            return true;
        }
        self.state.connectors.iter().find(|k| k.id == v.connector).and_then(|k| k.tools.iter().find(|x| x.name == v.tool)).is_some_and(|x| !x.read_only)
    }

    /// The side panel of a docked view: its name and buttons on top; below, the place the
    /// view's webview or window covers (a note shows while it loads or when it is hidden).
    pub(crate) fn view_dock(&mut self, ui: &mut Ui, docked: &aiscraft_engine::DockedView) {
        let t = self.tokens.clone();
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::kit::icon_button(ui, &t, crate::icons::Icon::X, "Ansicht schließen", t.text2, 15.0, 26.0).clicked() {
                    self.run("view.close", json!({"id": docked.id}));
                }
                if ui.small_button("Als Fenster").on_hover_text("Die Ansicht in einem eigenen Fenster zeigen").clicked() {
                    let (theme, styles) = look(&t);
                    self.run("view.undock", json!({"id": docked.id, "theme": theme, "styles": styles}));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(&docked.title).strong()).truncate());
                });
            });
        });
        ui.separator();
        let rect = ui.available_rect_before_wrap();
        ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, "Ansicht wird geladen …", egui::FontId::proportional(13.0), t.muted);
        ui.allocate_rect(rect, egui::Sense::hover());
        self.dock_rect = Some(rect);
    }

    /// The side panel's views this frame: one embedded webview per embedded view tab (opened
    /// when its tab appears, fed with what the engine says, dropped when the tab goes), only the
    /// front one shown over the panel; the docked preview windows told where the panel is.
    #[allow(unused_variables)]
    pub(crate) fn sync_view_panel(&mut self, ctx: &egui::Context, frame: &eframe::Frame, covered: bool) {
        let front = self.state.active_view().map(|d| d.id);
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        {
            let wanted: Vec<u64> = self.state.panel_views.iter().filter(|d| d.embedded).map(|d| d.id).collect();
            self.embedded.retain(|p| wanted.contains(&p.id));
            for id in &wanted {
                if self.embedded.iter().any(|p| p.id == *id) {
                    continue;
                }
                if let Some(view) = self.engine.take_embedded_view(*id) {
                    match crate::embedded_view::Panel::open(frame, view) {
                        Ok(p) => self.embedded.push(p),
                        Err(e) => {
                            log::warn!("Seitenleiste: {e}");
                            self.run("view.close", json!({"id": id}));
                        }
                    }
                }
            }
            let zoom = ctx.zoom_factor();
            let minimized = ctx.input(|i| i.viewport().minimized.unwrap_or(false));
            let rect = self.dock_rect;
            let mut gone = Vec::new();
            for p in &mut self.embedded {
                if !p.deliver() {
                    gone.push(p.id);
                    continue;
                }
                match rect.filter(|_| front == Some(p.id)) {
                    Some(r) => {
                        p.place(egui::Rect::from_min_max((r.min.to_vec2() * zoom).to_pos2(), (r.max.to_vec2() * zoom).to_pos2()), !covered && !minimized)
                    }
                    // Behind another tab: hidden, still running.
                    None => p.hide(),
                }
            }
            self.embedded.retain(|p| !gone.contains(&p.id));
        }
        if self.state.panel_views.iter().any(|d| !d.embedded) {
            self.sync_dock(ctx, covered);
        } else {
            self.dock_sent = None;
        }
    }

    /// Tell the docked view's window where the panel is now: on the screen, on top while this
    /// window has the front, hidden while it is minimized or something lies over the panel.
    pub(crate) fn sync_dock(&mut self, ctx: &egui::Context, covered: bool) {
        // No view in front (a content's tab is): the docked windows hide where they are.
        let rect = self.dock_rect.unwrap_or(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1.0, 1.0)));
        let (inner, focused, minimized) =
            ctx.input(|i| (i.viewport().inner_rect, i.viewport().focused.unwrap_or(true), i.viewport().minimized.unwrap_or(false)));
        let Some(inner) = inner else { return };
        // egui points are logical pixels times the app's zoom.
        let z = ctx.zoom_factor();
        let place = json!({
            "x": ((inner.min.x + rect.min.x) * z).round(),
            "y": ((inner.min.y + rect.min.y) * z).round(),
            "width": (rect.width() * z).round(),
            "height": (rect.height() * z).round(),
            "front": focused,
            "visible": !minimized && !covered && self.dock_rect.is_some(),
        });
        if self.dock_sent.as_ref() != Some(&place) {
            self.run("view.dock", place.clone());
            self.dock_sent = Some(place);
        }
    }

    /// What an open view put into the chat (`ui/message`, `ui/update-model-context`). A message
    /// shows in full; the context (what the view tells the model, sent again on every change) as
    /// one quiet line that opens to the text.
    pub(crate) fn view_entry(&mut self, ui: &mut Ui, m: &Message) {
        let Some(r) = m.tool_result.as_ref() else { return };
        let t = self.tokens.clone();
        let mut text: String = m.content.chars().take(MAX_SHOWN).collect();
        if m.content.chars().count() > MAX_SHOWN {
            text.push('…');
        }
        if r.from_view.as_deref() == Some("context") {
            egui::CollapsingHeader::new(small_muted(&t, format!("Die Ansicht {} hat dem Modell gesagt, was sie zeigt", r.name)))
                .id_salt(("view-context", &m.id))
                .show(ui, |ui| {
                    ui.add(egui::Label::new(small_muted(&t, text)).wrap());
                    ui.label(small_muted(&t, "Kommt von der Ansicht, nicht von dir. Das Modell sieht es als fremden Inhalt; es erlaubt keine Aktion."));
                });
            return;
        }
        card(&t).show(ui, |ui| {
            ui.add(egui::Label::new(RichText::new(format!("Nachricht der Ansicht {}", r.name)).strong()).truncate());
            ui.add(egui::Label::new(text).wrap());
            ui.label(small_muted(&t, "Kommt von der Ansicht, nicht von dir. Das Modell sieht es als fremden Inhalt; es erlaubt keine Aktion."));
        });
    }
}

/// The title a tool's structured result names for what its view shows: `title` at the top or
/// one level down (`{"collabhub": {"title": …}}`), cut to one short line. None without one.
pub(crate) fn view_title(structured: Option<&Value>) -> Option<String> {
    let s = structured?;
    let found = s.get("title").and_then(Value::as_str).or_else(|| s.as_object()?.values().find_map(|v| v.get("title").and_then(Value::as_str)))?;
    let one: String = found.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect();
    (!one.is_empty()).then_some(one)
}

#[cfg(test)]
mod tests {
    use super::view_title;
    use serde_json::json;

    #[test]
    fn a_view_card_names_what_the_result_says_it_shows() {
        assert_eq!(view_title(Some(&json!({"id": "d1", "title": "Witze\n  für  7b"}))).as_deref(), Some("Witze für 7b"));
        assert_eq!(view_title(Some(&json!({"collabhub": {"title": "Elternbrief"}}))).as_deref(), Some("Elternbrief"));
        assert_eq!(view_title(Some(&json!({"termine": 3}))), None);
        assert_eq!(view_title(Some(&json!({"title": "   "}))), None);
        assert_eq!(view_title(Some(&json!({"title": 5}))), None);
        assert_eq!(view_title(None), None);
    }
}
