//! Running in the background (#149): the window goes into the tray (Infobereich) instead of
//! closing, the tray's „Öffnen“ and „AIS.ChatCraft beenden“, the quit warning, and the settings
//! rows. The tray icon itself belongs to the desktop app (`apps/aiscraft`); tests have none.

use egui::{RichText, Ui};
use serde_json::json;

use crate::app::AisCraftApp;
use crate::dialogs::Dialog;
use crate::widgets::small_muted;

impl AisCraftApp {
    /// Once per frame: start hidden, close for real after `app.quit`, turn a close into hiding.
    pub(crate) fn background_frame(&mut self, ctx: &egui::Context) {
        if self.start_hidden {
            self.start_hidden = false;
            if self.tray_icon {
                ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            }
        }
        let quit = self.state.background.quit;
        if quit != self.quit_seen {
            self.quit_seen = quit;
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if !ctx.input(|i| i.viewport().close_requested()) || self.quitting {
            return;
        }
        if self.tray_icon && self.state.settings.tray {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            self.engine.dispatch("app.window_closed", json!({}));
            return;
        }
        let stops = aiscraft_engine::what_stops(&self.state, aiscraft_engine::now_ms());
        if !stops.is_empty() {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.dialog = Some(Dialog::Quit { stops });
        }
    }

    /// The window to the front (tray „Öffnen“, a second start).
    pub(crate) fn show_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
    }

    /// Tray „AIS.ChatCraft beenden“: at once when nothing stops, else the window with the list.
    pub(crate) fn ask_quit(&mut self, ctx: &egui::Context) {
        let stops = aiscraft_engine::what_stops(&self.state, aiscraft_engine::now_ms());
        if stops.is_empty() {
            self.quitting = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            self.show_window(ctx);
            self.dialog = Some(Dialog::Quit { stops });
        }
    }

    /// „Im Hintergrund“ at the top of „Zeitpläne und Aufgaben“.
    pub(crate) fn background_section(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        let s = self.state.settings.clone();
        let b = self.state.background.clone();
        ui.label(RichText::new("Im Hintergrund").strong());
        let mut tray = s.tray;
        if ui.add_enabled(b.tray, egui::Checkbox::new(&mut tray, "Beim Schließen im Infobereich weiterlaufen")).changed() {
            self.run("settings.set", json!({"key": "tray", "value": tray}));
        }
        ui.label(small_muted(
            &t,
            if b.tray {
                "Zeitpläne, Beobachtungen, Nachfragen und Aufgaben laufen weiter, wenn du das Fenster schließt. Beenden über das Symbol im Infobereich."
            } else {
                "Ohne Symbol im Infobereich (auf diesem System nicht verfügbar) beendet das Schließen AIS.ChatCraft."
            },
        ));
        ui.add_space(4.0);
        let mut autostart = s.autostart;
        if ui.add_enabled(b.autostart_available, egui::Checkbox::new(&mut autostart, "Beim Anmelden starten")).changed() {
            self.run("app.autostart", json!({"on": autostart}));
        }
        ui.label(small_muted(
            &t,
            if b.autostart_available {
                "Startet ohne Fenster im Infobereich, damit Zeitpläne auch nach einem Neustart laufen."
            } else {
                "Nur in der Desktop-App."
            },
        ));
        ui.add_space(4.0);
        let mut awake = s.keep_awake;
        if ui.add_enabled(b.keep_awake_available, egui::Checkbox::new(&mut awake, "Rechner wach halten, solange er am Strom hängt")).changed() {
            self.run("app.keep_awake", json!({"on": awake}));
        }
        let note = if !b.keep_awake_available {
            "Auf diesem System noch nicht verfügbar."
        } else if b.awake {
            "Gerade wach gehalten: ein Zeitplan ist aktiv oder eine Aufgabe läuft."
        } else {
            "Nur solange ein Zeitplan aktiv ist oder eine Aufgabe läuft, und nie im Akkubetrieb. Der Bildschirm darf trotzdem ausgehen."
        };
        ui.label(small_muted(&t, note));
    }
}
