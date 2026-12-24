//! Einstellungen › Gedächtnis: the notes by area with a search, and the question about a note the
//! app is not sure of (#290, as Nod v0.11.3): does it replace an older one?

use aiscraft_core::{MemoryArea, MemoryNote, open_question, search_notes};
use egui::{Id, RichText, Ui};
use serde_json::json;

use crate::app::AisCraftApp;
use crate::widgets::{accent_button, card, muted, small_muted};

/// The note being changed: its id and the text typed so far.
type Editing = Option<(String, String)>;

fn editing_id() -> Id {
    Id::unique("memory-editing")
}

impl AisCraftApp {
    pub(crate) fn memory_settings(&mut self, ui: &mut Ui, new_note: &mut String) {
        let t = self.tokens.clone();
        let mut on = self.state.settings.memory;
        if ui.checkbox(&mut on, "Gedächtnis verwenden").changed() {
            self.run("settings.set", json!({"key": "memory", "value": on}));
        }
        ui.label(small_muted(
            &t,
            "Notizen entstehen nur aus deinen eigenen Worten: „Merke dir: …“ im Chat oder hier. Antworten, Webseiten und Dateien können keine Notizen anlegen. Jede Notiz zeigt, woher sie stammt.",
        ));
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(new_note).hint_text("Neue Notiz, z. B. Ich unterrichte Deutsch und Geschichte").desired_width(440.0));
            if ui.add_enabled(!new_note.trim().is_empty(), egui::Button::new("Merken")).clicked() {
                self.run("memory.add", json!({"text": new_note.trim()}));
                new_note.clear();
            }
        });
        ui.add_space(6.0);
        let all = self.state.memory.clone();
        let notes: Vec<MemoryNote> = all.iter().filter(|n| n.area != MemoryArea::Style).cloned().collect();
        self.unsure_notes(ui, &notes);

        let search_id = Id::unique("memory-search");
        let mut query: String = ui.data(|d| d.get_temp(search_id)).unwrap_or_default();
        if !notes.is_empty() {
            let r = ui.add(egui::TextEdit::singleline(&mut query).hint_text("Notizen durchsuchen").desired_width(440.0));
            if r.changed() {
                ui.data_mut(|d| d.insert_temp(search_id, query.clone()));
            }
            ui.add_space(6.0);
        }
        let searching = !query.trim().is_empty();
        let found = search_notes(&notes, &query);
        if searching && found.is_empty() {
            ui.label(muted(&t, "Keine Notiz passt zu dieser Suche."));
        }
        for area in MemoryArea::NOTES {
            let in_area: Vec<_> = found.iter().filter(|n| n.area == area && !n.archived).collect();
            if in_area.is_empty() {
                continue;
            }
            ui.label(RichText::new(area.label()).strong());
            for n in in_area {
                self.note_row(ui, n, open_question(n, &notes).is_some());
            }
            ui.add_space(4.0);
        }
        ui.add_space(6.0);
        self.style_section(ui);
        ui.add_space(6.0);
        let archived: Vec<_> = if searching { found.into_iter().filter(|n| n.archived).collect() } else { all.iter().filter(|n| n.archived).collect() };
        if !archived.is_empty() {
            egui::CollapsingHeader::new(small_muted(&t, format!("Vergessen ({})", archived.len())))
                .id_salt("memory-archived")
                .open(searching.then_some(true))
                .show(ui, |ui| {
                    for n in archived {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(muted(&t, &n.text));
                            // #21: which newer note said it again.
                            if let Some(by) = n.replaced_by.as_ref().and_then(|id| all.iter().find(|x| &x.id == id)) {
                                ui.label(small_muted(&t, format!("ersetzt durch „{}“", by.text)));
                            }
                            if ui.small_button("Wiederherstellen").clicked() {
                                self.run("memory.restore", json!({"id": n.id}));
                            }
                        });
                    }
                });
        }
    }

    /// One card per note that might replace an older one, until the owner decided it.
    fn unsure_notes(&mut self, ui: &mut Ui, notes: &[MemoryNote]) {
        let t = self.tokens.clone();
        for (new, old) in notes.iter().filter_map(|n| open_question(n, notes).map(|old| (n, old))) {
            card(&t).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Nicht sicher: Ersetzt die neue Notiz die ältere?").strong());
                ui.add(egui::Label::new(format!("Neu: {}", new.text)).wrap());
                ui.add(egui::Label::new(muted(&t, format!("Älter: {}", old.text))).wrap());
                if self.note_editor(ui, new) {
                    return;
                }
                ui.horizontal_wrapped(|ui| {
                    if accent_button(ui, &t, "Ja, ersetzen").clicked() {
                        self.run("memory.replace", json!({"id": old.id, "by": new.id}));
                    }
                    if ui.button("Nein, beide behalten").clicked() {
                        self.run("memory.confirm", json!({"id": new.id}));
                    }
                    if ui.button("Neue ändern").clicked() {
                        ui.data_mut(|d| d.insert_temp::<Editing>(editing_id(), Some((new.id.clone(), new.text.clone()))));
                    }
                    if ui.button("Neue verwerfen").clicked() {
                        self.run("memory.archive", json!({"id": new.id}));
                    }
                });
            });
            ui.add_space(6.0);
        }
    }

    fn note_row(&mut self, ui: &mut Ui, n: &MemoryNote, unsure: bool) {
        let t = self.tokens.clone();
        // A note in question is changed on its card above.
        if !unsure && self.note_editor(ui, n) {
            return;
        }
        // Buttons first, the text wraps in the room they leave; both start at the top of the row.
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Min), |ui| {
            if ui.button("Vergessen").clicked() {
                self.run("memory.archive", json!({"id": n.id}));
            }
            ui.menu_button("Bereich", |ui| {
                for a in MemoryArea::NOTES {
                    if ui.button(a.label()).clicked() {
                        self.run("memory.update", json!({"id": n.id, "area": a.as_str()}));
                        ui.close();
                    }
                }
            });
            if ui.button("Ändern").clicked() {
                ui.data_mut(|d| d.insert_temp::<Editing>(editing_id(), Some((n.id.clone(), n.text.clone()))));
            }
            if unsure {
                ui.label(RichText::new("nicht sicher").color(t.warning).small());
            }
            let w = ui.available_width().max(40.0);
            ui.allocate_ui_with_layout(egui::vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(w);
                ui.add(egui::Label::new(format!("•  {}", n.text)).wrap()).on_hover_text(format!("Aus deinen Worten: „{}“", n.source_quote));
            });
        });
    }

    /// The field for the note being changed; `false` when it is not this one.
    fn note_editor(&mut self, ui: &mut Ui, n: &MemoryNote) -> bool {
        let Some((id, mut text)) = ui.data(|d| d.get_temp::<Editing>(editing_id())).flatten().filter(|(id, _)| *id == n.id) else { return false };
        let (mut save, mut cancel) = (false, false);
        ui.add(egui::TextEdit::multiline(&mut text).id_salt(("memory-edit", &id)).desired_rows(2).desired_width(f32::INFINITY));
        ui.horizontal(|ui| {
            save = ui.add_enabled(!text.trim().is_empty(), egui::Button::new("Speichern")).clicked();
            cancel = ui.button("Abbrechen").clicked();
        });
        if save {
            self.run("memory.update", json!({"id": id, "text": text.trim()}));
        }
        let next: Editing = (!save && !cancel).then_some((id, text));
        ui.data_mut(|d| d.insert_temp(editing_id(), next));
        true
    }
}
