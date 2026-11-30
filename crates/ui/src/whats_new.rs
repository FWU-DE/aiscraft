//! „Neu in Version X“ (#153): the notes of `CHANGELOG.md` the engine put in the state, after an
//! update or on `app.whats_new`, as a dialog like the others (×, Esc, a click beside it, „Alles
//! klar“). Closing it is `app.whats_new_seen`, so it does not come again.

use egui::{RichText, Ui};
use serde_json::json;

use crate::app::AisCraftApp;
use crate::dialogs::Dialog;
use crate::widgets::{accent_button, muted, small_muted};

/// Space between the dialog and the window edge for the title and the buttons.
const CHROME_HEIGHT: f32 = 260.0;

impl AisCraftApp {
    /// Each frame: open the dialog once for every opening the engine reports, when no other
    /// dialog is in the way (the welcome comes first). The settings, where „Was ist neu in
    /// Version …“ sits, give way to it.
    pub(crate) fn whats_new_frame(&mut self) {
        let Some(w) = &self.state.whats_new else { return };
        let in_the_way = self.dialog.as_ref().is_some_and(|d| !matches!(d, Dialog::Settings { .. }));
        if w.opened == self.whats_new_opened || in_the_way {
            return;
        }
        self.whats_new_opened = w.opened;
        self.dialog = Some(Dialog::WhatsNew);
    }

    /// The dialog's content; returns whether it stays open.
    pub(crate) fn whats_new_body(&mut self, ui: &mut Ui) -> bool {
        let Some(w) = self.state.whats_new.clone() else { return false };
        let t = self.tokens.clone();
        ui.label(crate::theme::bold(format!("Neu in Version {}", w.version)).size(24.0));
        ui.add_space(2.0);
        ui.label(muted(
            &t,
            if w.after_update {
                format!("AIS.ChatCraft ist jetzt auf Version {}. Das hat sich für dich geändert:", aiscraft_engine::CURRENT_VERSION)
            } else {
                format!("Du nutzt AIS.ChatCraft {}. Das hat sich in den letzten Versionen geändert:", aiscraft_engine::CURRENT_VERSION)
            },
        ));
        ui.add_space(10.0);
        let max_h = (ui.ctx().content_rect().height() - CHROME_HEIGHT).clamp(160.0, 560.0);
        egui::ScrollArea::vertical().id_salt("whats_new").max_height(max_h).auto_shrink([false, true]).show(ui, |ui| {
            for (i, s) in w.sections.iter().enumerate() {
                if i > 0 {
                    ui.add_space(8.0);
                    ui.separator();
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("Version {}", s.version)).strong().size(17.0));
                    if !s.date.is_empty() {
                        ui.label(small_muted(&t, &s.date));
                    }
                });
                ui.add_space(2.0);
                egui_commonmark::CommonMarkViewer::new().default_width(Some(ui.available_width().max(1.0) as usize)).show(ui, &mut self.md, &s.body);
            }
        });
        ui.add_space(12.0);
        let mut keep = true;
        ui.horizontal_wrapped(|ui| {
            if accent_button(ui, &t, "Alles klar").clicked() {
                keep = false;
            }
            if ui.link("Im Handbuch nachlesen").on_hover_text("Das Handbuch dieser Version (F1)").clicked() {
                self.manual = Some(Default::default());
                keep = false;
            }
        });
        keep
    }

    /// The dialog closed (any way): remember the version.
    pub(crate) fn whats_new_closed(&self) {
        self.run("app.whats_new_seen", json!({}));
    }
}
