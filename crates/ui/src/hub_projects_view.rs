//! A project linked with a project in KI-CollabHub (#283), in the project dialog: which one, a
//! broken link, choosing one (only on the person's own click) and „Verknüpfung lösen“. Only with
//! a KI-CollabHub that knows projects.

use egui::{RichText, Ui};
use serde_json::json;

use crate::app::AisCraftApp;
use crate::widgets::small_muted;

impl AisCraftApp {
    pub(crate) fn project_hub_link(&mut self, ui: &mut Ui, project: &str) {
        let Some(hub) = aiscraft_engine::collabhub::hub_in(&self.state).cloned() else { return };
        if !hub.tools.iter().any(|t| t.name == "project_list") {
            return;
        }
        let t = self.tokens.clone();
        ui.add_space(8.0);
        ui.label(RichText::new(format!("Projekt in {}", hub.name)).strong());
        if let Some(l) = self.state.hub_projects.get(project).cloned() {
            ui.horizontal_wrapped(|ui| {
                crate::widgets::status_dot(ui, if l.broken { t.danger } else { t.success });
                ui.label(RichText::new(format!("Verknüpft mit „{}“", l.title)).color(t.text2));
                if !l.link.is_empty() {
                    ui.hyperlink_to("Öffnen", &l.link);
                }
            });
            if l.broken {
                ui.add(
                    egui::Label::new(small_muted(
                        &t,
                        format!("Das Projekt gibt es in {} nicht mehr, oder du bist dort kein Mitglied mehr. Seine Skills gelten hier nicht, Teilen legt nicht mehr dort ab.", hub.name),
                    ))
                    .wrap(),
                );
            }
            if ui
                .small_button("Verknüpfung lösen")
                .on_hover_text(format!("Vergisst hier, welches Projekt in {} dazugehört; dort bleibt es", hub.name))
                .clicked()
            {
                self.run("collabhub.project_unlink", json!({"project": project}));
            }
            return;
        }
        ui.add(
            egui::Label::new(small_muted(
                &t,
                format!(
                    "Verknüpft gelten die geprüften Skills des CollabHub-Projekts in den Chats dieses Projekts. Was du aus dem Projekt teilst, liegt dann im CollabHub-Projekt auf dem Server von {} ({}), und alle Mitglieder dort sehen es.",
                    hub.name,
                    hub.target.trim_end_matches("/mcp")
                ),
            ))
            .wrap(),
        );
        let choices = self.state.hub_project_choices.clone();
        if choices.loading {
            ui.label(small_muted(&t, "Projekte werden geladen …"));
            return;
        }
        if let Some(e) = &choices.error {
            ui.add(egui::Label::new(small_muted(&t, format!("Projekte nicht geladen: {e}"))).wrap());
        }
        if choices.projects.is_empty() {
            if ui.add_enabled(hub.enabled, egui::Button::new("Mit CollabHub-Projekt verknüpfen …").small()).clicked() {
                self.run("collabhub.projects", json!({}));
            }
            return;
        }
        ui.label(small_muted(&t, "Projekte, in denen du Mitglied bist:"));
        egui::ScrollArea::vertical().id_salt("hub_project_choices").max_height(140.0).show(ui, |ui| {
            for p in &choices.projects {
                ui.horizontal(|ui| {
                    if ui.small_button("Verknüpfen").clicked() {
                        self.run("collabhub.project_link", json!({"project": project, "hub_project": p.id}));
                    }
                    let r = ui.label(&p.title);
                    if !p.description.is_empty() {
                        r.on_hover_text(&p.description);
                    }
                });
            }
        });
        if ui.small_button("Neu laden").clicked() {
            self.run("collabhub.projects", json!({}));
        }
    }
}
