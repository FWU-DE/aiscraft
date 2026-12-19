//! Background work at a glance (#69, Nod 0.9.3; #224, Nod 0.10.17): the open job and its current
//! step in one line above the composer instead of progress in the chat, and a task's result as a compact card
//! with „Details“.

use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui};
use serde_json::json;

use crate::app::AisCraftApp;
use crate::widgets::small_muted;

impl AisCraftApp {
    /// The line below the chat (#224, Nod 0.10.17): the open job that matters most and what it
    /// does right now („Elternbrief prüfen · Webseite lesen“), jobs that wait for the person first;
    /// a click opens its chat. „+N“ counts the others and lists them all. While the open chat
    /// answers, the line leaves the room to the answer and only counts all open jobs.
    pub(crate) fn status_line(&mut self, ui: &mut Ui) {
        let jobs = aiscraft_engine::open_jobs(&self.state);
        if jobs.is_empty() {
            self.jobs_open = false;
            return;
        }
        let t = self.tokens.clone();
        let replying = self.state.current.as_deref().is_some_and(|c| self.state.is_generating(c));
        let mut open: Option<String> = None;
        ui.horizontal(|ui| {
            let rest =
                if replying {
                    jobs.len()
                } else {
                    let Some(first) = jobs.first() else { return };
                    if first.waiting {
                        crate::widgets::status_dot(ui, t.warning);
                    } else {
                        ui.add(egui::Spinner::new().size(12.0).color(t.accent));
                    }
                    let color = if first.waiting { t.warning } else { t.muted };
                    let r = ui
                        .add(egui::Button::new(RichText::new(first.line()).small().color(color)).frame(false).truncate())
                        .on_hover_text(if first.waiting { "Öffnen und antworten" } else { "Aufgabe öffnen" });
                    if r.clicked() {
                        open = Some(first.id.clone());
                    }
                    jobs.len() - 1
                };
            if rest > 0 {
                let label = if replying { format!("{rest} {} im Hintergrund", if rest == 1 { "Aufgabe" } else { "Aufgaben" }) } else { format!("+{rest}") };
                if ui.add(egui::Button::new(small_muted(&t, &label)).corner_radius(CornerRadius::same(255))).on_hover_text("Alle offenen Aufgaben").clicked() {
                    self.jobs_open = !self.jobs_open;
                }
            }
        });
        if self.jobs_open {
            Frame::new().fill(t.surface_hi).stroke(Stroke::new(1.0, t.border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(8)).show(
                ui,
                |ui| {
                    for j in &jobs {
                        let color = if j.waiting { t.warning } else { t.text };
                        if ui.add(egui::Button::new(RichText::new(j.line()).small().color(color)).frame(false).truncate()).clicked() {
                            open = Some(j.id.clone());
                        }
                    }
                },
            );
        }
        if let Some(id) = open {
            self.jobs_open = false;
            self.run("chat.open", json!({"id": id}));
        }
    }

    /// A task's result: title, one line, „Details“ opens the task's chat.
    pub(crate) fn task_card(&mut self, ui: &mut Ui, card: &aiscraft_engine::TaskCard) {
        let t = self.tokens.clone();
        Frame::new().fill(t.surface_hi).stroke(Stroke::new(1.0, t.border)).corner_radius(CornerRadius::same(t.radius)).inner_margin(Margin::same(10)).show(
            ui,
            |ui| {
                let (word, color) = if card.ok { ("ist fertig", t.text) } else { ("ist gescheitert", t.danger) };
                ui.add(egui::Label::new(RichText::new(format!("Aufgabe „{}“ {word}", card.title)).strong().color(color)).wrap());
                if !card.line.is_empty() {
                    ui.add(egui::Label::new(small_muted(&t, &card.line)).wrap());
                }
                if ui.button("Details").clicked() {
                    self.run("chat.open", json!({"id": card.task_id}));
                }
            },
        );
    }
}
