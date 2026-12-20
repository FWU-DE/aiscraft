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

fn tab_params(tab: &PanelTab) -> serde_json::Value {
    match tab {
        PanelTab::Artifact { id } => json!({"artifact": id}),
        PanelTab::View { id } => json!({"view": id}),
    }
}
