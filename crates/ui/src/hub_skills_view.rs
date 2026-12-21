//! Skills from KI-CollabHub (#281), in Einstellungen › Fähigkeiten: whether unverified ones go
//! along too, when they were matched last, and „Jetzt abgleichen“. Only with a KI-CollabHub.

use egui::{RichText, Ui};
use serde_json::json;

use crate::app::AisCraftApp;
use crate::widgets::small_muted;

impl AisCraftApp {
    pub(crate) fn hub_skills_section(&mut self, ui: &mut Ui) {
        let Some(hub) = aiscraft_engine::collabhub::hub_in(&self.state).cloned() else { return };
        let t = self.tokens.clone();
        let sync = self.state.hub_skill_sync.clone();
        let count = self.state.skills.iter().filter(|s| s.from_hub()).count();
        ui.label(RichText::new("Skills aus KI-CollabHub").strong());
        ui.label(small_muted(
            &t,
            "Geprüft heißt: Besitzer:in und ein Admin haben genau diese Fassung freigegeben. Die Skills sind hier schreibgeschützt; ändern geht in KI-CollabHub. Weitere Dateien holt das Modell bei Bedarf dort, Skripte führt AIS.ChatCraft nicht aus.",
        ));
        let mut unverified = self.state.settings.collabhub_unverified_skills;
        if ui.checkbox(&mut unverified, "Auch ungeprüfte Skills aus CollabHub nutzen").changed() {
            self.run("settings.set", json!({"key": "collabhub_unverified_skills", "value": unverified}));
        }
        ui.horizontal_wrapped(|ui| {
            let status = if !hub.enabled {
                format!("{} ist ausgeschaltet.", hub.name)
            } else if sync.running {
                "Wird abgeglichen …".to_string()
            } else if let Some(e) = &sync.error {
                format!("Abgleich fehlgeschlagen: {e}")
            } else if sync.at > 0 {
                format!("{count} Skills, zuletzt abgeglichen {}", aiscraft_engine::format_local(sync.at))
            } else {
                "Noch nicht abgeglichen.".to_string()
            };
            ui.label(small_muted(&t, status));
            if ui.add_enabled(hub.enabled && !sync.running, egui::Button::new("Jetzt abgleichen").small()).clicked() {
                self.run("skill.sync_collabhub", json!({}));
            }
        });
        ui.add_space(6.0);
    }
}
