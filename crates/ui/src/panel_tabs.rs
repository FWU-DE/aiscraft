//! The tab row on top of the side panel (Jan: „mehrere Seitenleisten wie in Buzz“): one tab per
//! content and connector view, the front one marked; a click brings a tab to the front, its X
//! closes it, the middle mouse button too. With a single tab the row stays away, the panel looks
//! as before. The engine owns the tabs (`panel.show`, `panel.close`).

use aiscraft_core::ArtifactKind;
use aiscraft_engine::panel::PanelTab;
use egui::{CornerRadius, RichText, Sense, Stroke, Ui, vec2};
use serde_json::json;

use crate::app::AisCraftApp;
use crate::icons::Icon;

/// Widest a tab gets; longer names are cut.
const TAB_WIDTH: f32 = 180.0;
/// Narrowest a tab gets before the row scrolls.
const MIN_TAB_WIDTH: f32 = 72.0;

impl AisCraftApp {
    pub(crate) fn panel_tab_bar(&mut self, ui: &mut Ui) {
        let tabs = self.state.panel.tabs.clone();
        if tabs.len() < 2 {
            return;
        }
        let t = self.tokens.clone();
        let active = self.state.panel.active.clone();
        let mut show = None;
        let mut close = None;
        // The tabs share the row; only when they get too narrow does it scroll.
        let n = tabs.len() as f32;
        let tab_width = ((ui.available_width() - 4.0 * (n - 1.0)) / n - 18.0).clamp(MIN_TAB_WIDTH, TAB_WIDTH);
        egui::ScrollArea::horizontal().id_salt("panel-tabs").auto_shrink([false, true]).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                for tab in &tabs {
                    let front = active.as_ref() == Some(tab);
                    let (icon, kind) = match tab {
                        PanelTab::View { .. } => (Icon::App, "Ansicht"),
                        PanelTab::Artifact { id } => match self.state.artifacts.iter().find(|a| &a.id == id).map(|a| a.kind) {
                            Some(ArtifactKind::Board) => (Icon::Pen, "Whiteboard"),
                            Some(ArtifactKind::Worksheet) => (Icon::Quiz, "Arbeitsblatt"),
                            Some(ArtifactKind::App) => (Icon::App, "Lern-App"),
                            Some(ArtifactKind::H5p) => (Icon::Puzzle, "H5P-Inhalt"),
                            _ => (Icon::File, "Dokument"),
                        },
                    };
                    let mut title = self.state.tab_title(tab);
                    if title.trim().is_empty() {
                        title = kind.to_string();
                    }
                    let fill = if front { t.surface } else { egui::Color32::TRANSPARENT };
                    let stroke = if front { Stroke::new(1.0, t.border) } else { Stroke::NONE };
                    let frame = egui::Frame::new().fill(fill).stroke(stroke).corner_radius(CornerRadius::same(8)).inner_margin(egui::Margin::symmetric(8, 4));
                    frame.show(ui, |ui| {
                        ui.set_max_width(tab_width);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 6.0;
                            let color = if front { t.text } else { t.muted };
                            let (r, _) = ui.allocate_exact_size(vec2(14.0, 14.0), Sense::hover());
                            icon.paint(ui.painter(), r.center(), 13.0, color);
                            let text = if front { RichText::new(&title).color(color).strong() } else { RichText::new(&title).color(color) };
                            // Icon, gaps and X take their room first; the name gets the rest.
                            let label_width = (tab_width - 14.0 - 18.0 - 12.0).max(24.0);
                            let resp = ui
                                .scope(|ui| {
                                    ui.set_max_width(label_width);
                                    ui.add(egui::Label::new(text).truncate().selectable(false).sense(Sense::click()))
                                })
                                .inner
                                .on_hover_text(format!("{kind}: {title}"));
                            let name = format!("Tab {title}");
                            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Tab, true, &name));
                            if resp.middle_clicked() {
                                close = Some(tab.clone());
                            } else if resp.clicked() && !front {
                                show = Some(tab.clone());
                            }
                            if crate::kit::icon_button(ui, &t, Icon::X, &format!("{title} schließen"), t.muted, 11.0, 18.0).clicked() {
                                close = Some(tab.clone());
                            }
                        });
                    });
                }
            });
        });
        ui.add_space(4.0);
        if let Some(tab) = close {
            self.run("panel.close", tab_params(&tab));
        } else if let Some(tab) = show {
            self.run("panel.show", tab_params(&tab));
        }
    }
}

/// Most contents the empty panel offers to open.
const RECENT: usize = 6;

/// What a „Neu“ button of the empty panel does.
#[derive(Clone, Copy)]
enum New {
    /// Create it empty (`artifact.create` with this kind); it opens as a tab.
    Create(&'static str),
    /// The model makes it: this goes into the composer, the person finishes the sentence.
    Ask(&'static str),
}

/// The content kinds the empty panel offers.
const NEW_KINDS: &[(Icon, &str, New)] = &[
    (Icon::File, "Dokument", New::Create("document")),
    (Icon::Pen, "Whiteboard", New::Create("board")),
    (Icon::Quiz, "Arbeitsblatt", New::Ask("Erstelle ein Arbeitsblatt zu ")),
    (Icon::App, "Lern-App", New::Ask("Erstelle eine Lern-App zu ")),
    (Icon::Puzzle, "H5P-Inhalt", New::Ask("Erstelle einen H5P-Inhalt zu ")),
];

impl AisCraftApp {
    /// The side panel with nothing in it (`panel.toggle`): what goes here, the contents edited
    /// last to open with one click, and a new document.
    pub(crate) fn panel_empty(&mut self, ui: &mut Ui) {
        egui::Frame::new().inner_margin(egui::Margin { left: 18, right: 12, top: 10, bottom: 10 }).show(ui, |ui| self.panel_empty_body(ui));
    }

    fn panel_empty_body(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::kit::icon_button(ui, &t, Icon::X, "Seitenleiste schließen", t.text2, 15.0, 26.0).clicked() {
                    self.run("panel.close", json!({}));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.label(RichText::new("Seitenleiste").strong());
                });
            });
        });
        ui.separator();
        let mut recent: Vec<_> = self.state.artifacts.iter().filter(|a| !self.state.detached.iter().any(|d| d.id == a.id)).cloned().collect();
        recent.sort_by_key(|a| std::cmp::Reverse(a.updated_at));
        recent.truncate(RECENT);
        let mut open = None;
        let mut new = None;
        egui::ScrollArea::vertical().id_salt("panel-empty").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(36.0);
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(44.0, 44.0), Sense::hover());
                crate::kit::icon_tile(ui.painter(), r, 12, t.surface, Icon::Panel, 22.0, t.text2);
                ui.painter().rect_stroke(r, CornerRadius::same(12), Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
                ui.add_space(12.0);
                ui.label(RichText::new("Noch nichts geöffnet").size(16.0).strong().color(t.text));
                ui.add_space(4.0);
                ui.add(
                    egui::Label::new(
                        RichText::new("Dokumente, Whiteboards, Arbeitsblätter und Ansichten von Konnektoren erscheinen hier als Tabs, neben dem Chat.")
                            .size(13.0)
                            .color(t.muted),
                    )
                    .wrap(),
                );
            });
            // New contents: a document or whiteboard opens empty right here; worksheets, learning
            // apps and H5P are made by the model, so the composer gets the start of the request.
            ui.add_space(24.0);
            ui.label(crate::kit::caps_text(&t, "Neu"));
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                for (icon, label, what) in NEW_KINDS {
                    let hint = match what {
                        New::Create(_) => format!("{label} anlegen und hier öffnen"),
                        New::Ask(_) => format!("{label} im Chat beschreiben, das Modell erstellt es"),
                    };
                    if crate::kit::pill(ui, &t, crate::kit::Pill::Ghost, Some(*icon), label, 13.0, None).on_hover_text(hint).clicked() {
                        new = Some(*what);
                    }
                }
            });
            if !recent.is_empty() {
                ui.add_space(24.0);
                ui.label(crate::kit::caps_text(&t, "Zuletzt bearbeitet"));
                ui.add_space(6.0);
                for a in &recent {
                    let (icon, kind) = match a.kind {
                        ArtifactKind::Board => (Icon::Pen, "Whiteboard"),
                        ArtifactKind::Worksheet => (Icon::Quiz, "Arbeitsblatt"),
                        ArtifactKind::App => (Icon::App, "Lern-App"),
                        ArtifactKind::H5p => (Icon::Puzzle, "H5P-Inhalt"),
                        _ => (Icon::File, "Dokument"),
                    };
                    let title = if a.title.trim().is_empty() { kind.to_string() } else { a.title.clone() };
                    let when = aiscraft_engine::friendly_time(a.updated_at, aiscraft_engine::now_ms());
                    if recent_row(ui, &t, icon, &title, &when).on_hover_text(format!("{kind} öffnen")).clicked() {
                        open = Some(a.id.clone());
                    }
                }
            }
        });
        if let Some(id) = open {
            self.run("artifact.open", json!({"id": id}));
        } else if let Some(what) = new {
            match what {
                New::Create(kind) => self.run("artifact.create", json!({"kind": kind})),
                New::Ask(start) => {
                    self.composer = start.to_string();
                    self.focus_composer = true;
                }
            }
        }
    }
}

/// One content in the empty panel's list: icon, name and when it was edited, the row lit on hover.
fn recent_row(ui: &mut Ui, t: &crate::theme::Tokens, icon: Icon, title: &str, when: &str) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, title));
    if ui.is_rect_visible(rect) {
        let p = ui.painter();
        if resp.hovered() {
            p.rect_filled(rect, CornerRadius::same(8), t.surface);
        }
        icon.paint(p, egui::pos2(rect.left() + 16.0, rect.center().y), 15.0, t.text2);
        let when_g = crate::kit::line(ui, when, egui::FontId::proportional(12.0), t.muted, 140.0);
        let title_w = (rect.width() - 40.0 - when_g.size().x - 16.0).max(40.0);
        let title_g = crate::kit::line(ui, title, egui::FontId::proportional(14.0), t.text, title_w);
        p.galley(egui::pos2(rect.left() + 34.0, rect.center().y - title_g.size().y / 2.0), title_g, t.text);
        p.galley(egui::pos2(rect.right() - 10.0 - when_g.size().x, rect.center().y - when_g.size().y / 2.0), when_g, t.muted);
    }
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
}

fn tab_params(tab: &PanelTab) -> serde_json::Value {
    match tab {
        PanelTab::Artifact { id } => json!({"artifact": id}),
        PanelTab::View { id } => json!({"view": id}),
    }
}
