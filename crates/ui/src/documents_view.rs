//! „Dokumente“ (#200): everything AIS.ChatCraft made in one place, the page that replaces the
//! chat column. Search by title, filter by kind, sort; each entry opens, shows its versions
//! (a click restores one) and saves as the files its kind really exports to. The list comes
//! from `artifact.list`, read again only when an artifact or the search changes.

use aiscraft_core::{Artifact, ArtifactKind};
use egui::{Align, Frame, Key, Layout, Margin, RichText, ScrollArea, Ui};
use serde_json::{Value, json};

use crate::app::AisCraftApp;
use crate::archive_view::column;
use crate::widgets::{muted, small_muted};

/// The page, when open.
#[derive(Debug)]
pub struct DocumentsView {
    pub query: String,
    /// `None`: all kinds.
    pub kind: Option<ArtifactKind>,
    /// `updated`, `created` or `title` (`artifact.list`).
    pub sort: &'static str,
    pub focus_search: bool,
    /// The last answer of `artifact.list` and what it was asked with.
    cache: Option<(ListKey, Value)>,
}

#[derive(Debug, Clone, PartialEq)]
struct ListKey {
    rev: u64,
    count: usize,
    query: String,
    kind: Option<ArtifactKind>,
    sort: &'static str,
    project: Option<String>,
}

impl Default for DocumentsView {
    fn default() -> Self {
        Self { query: String::new(), kind: None, sort: "updated", focus_search: true, cache: None }
    }
}

/// The kinds in the filter, in this order, with their plural.
const KINDS: [(ArtifactKind, &str); 5] = [
    (ArtifactKind::Document, "Dokumente"),
    (ArtifactKind::Worksheet, "Arbeitsblätter"),
    (ArtifactKind::Board, "Whiteboards"),
    (ArtifactKind::App, "Lern-Apps"),
    (ArtifactKind::H5p, "H5P"),
];

const SORTS: [(&str, &str); 3] = [("updated", "Zuletzt geändert"), ("created", "Neueste zuerst"), ("title", "Titel A–Z")];

/// One entry of the list, read from `artifact.list`.
struct Entry {
    meta: Artifact,
    versions: i64,
    formats: Vec<Value>,
}

fn entries(list: &Value) -> Vec<Entry> {
    let s = |v: &Value, k: &str| v.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    let n = |v: &Value, k: &str| v.get(k).and_then(Value::as_i64).unwrap_or(0);
    list.get("items")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|v| {
                    let kind = ArtifactKind::parse(&s(v, "kind"))?;
                    let opt = |k: &str| v.get(k).and_then(Value::as_str).map(str::to_string);
                    Some(Entry {
                        meta: Artifact {
                            id: s(v, "id"),
                            kind,
                            title: s(v, "title"),
                            conversation_id: opt("conversation_id"),
                            project_id: opt("project_id"),
                            created_at: n(v, "created_at"),
                            updated_at: n(v, "updated_at"),
                        },
                        versions: n(v, "versions"),
                        formats: v.get("formats").and_then(Value::as_array).cloned().unwrap_or_default(),
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

impl AisCraftApp {
    pub(crate) fn open_documents(&mut self) {
        self.explore = None;
        self.archive = None;
        if self.documents.is_none() {
            self.documents = Some(DocumentsView::default());
        }
    }

    /// Esc closes the page. Returns whether it took the key.
    pub(crate) fn documents_keys(&mut self, ctx: &egui::Context) -> bool {
        if self.documents.is_none() {
            return false;
        }
        if ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape)) {
            self.documents = None;
            self.focus_composer = true;
            return true;
        }
        false
    }

    /// „Alle Dokumente (N)“ below the sidebar's few documents.
    pub(crate) fn documents_link(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        let n = self.state.artifacts.len();
        if n == 0 {
            return;
        }
        let open = self.documents.is_some();
        let r = crate::kit::side_item(ui, &t, crate::icons::Icon::Folder, &format!("Alle Dokumente ({n})"), open);
        if r.on_hover_text("Alles, was AIS.ChatCraft erstellt hat: suchen, filtern, Versionen, herunterladen").clicked() {
            if open {
                self.documents = None;
            } else {
                self.open_documents();
            }
        }
    }

    pub(crate) fn documents_page(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        let Some(mut view) = self.documents.take() else { return };
        let key = ListKey {
            rev: self.state.artifact_rev,
            count: self.state.artifacts.len(),
            query: view.query.clone(),
            kind: view.kind,
            sort: view.sort,
            project: self.project_filter.clone(),
        };
        if view.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let mut p = json!({"query": key.query, "kind": key.kind.map(ArtifactKind::as_str), "sort": key.sort});
            if let (Some(pid), Some(o)) = (&key.project, p.as_object_mut()) {
                o.insert("project".into(), json!(pid));
            }
            let list = self.engine.call("artifact.list", p).unwrap_or_else(|_| json!({}));
            view.cache = Some((key, list));
        }
        let list = view.cache.as_ref().map(|(_, l)| l.clone()).unwrap_or_default();
        let count = |k: &str| list.get("counts").and_then(|c| c.get(k)).and_then(Value::as_u64).unwrap_or(0);
        let mut close = false;
        egui::Panel::top("documents-head").frame(Frame::new().fill(t.bg).inner_margin(Margin { left: 20, right: 20, top: 12, bottom: 10 })).show(ui, |ui| {
            column(ui, |ui| {
                if ui.add(egui::Button::new(muted(&t, "‹  Zurück zum Chat")).frame(false)).on_hover_text("Esc").clicked() {
                    close = true;
                }
                ui.add_space(2.0);
                ui.label(RichText::new("Dokumente").size(24.0).strong());
                ui.add(
                    egui::Label::new(muted(
                        &t,
                        "Alles, was AIS.ChatCraft für dich erstellt hat: Dokumente, Arbeitsblätter, Whiteboards, Lern-Apps und H5P-Inhalte. Jede gespeicherte Fassung bleibt als Version erhalten.",
                    ))
                    .wrap(),
                );
                ui.add_space(8.0);
                ui.horizontal_wrapped(|ui| {
                    if ui.add(egui::Button::selectable(view.kind.is_none(), format!("Alle ({})", count("all")))).clicked() {
                        view.kind = None;
                    }
                    for (kind, plural) in KINDS {
                        let n = count(kind.as_str());
                        if (n > 0 || view.kind == Some(kind)) && ui.add(egui::Button::selectable(view.kind == Some(kind), format!("{plural} ({n})"))).clicked() {
                            view.kind = if view.kind == Some(kind) { None } else { Some(kind) };
                        }
                    }
                });
                ui.add_space(6.0);
                crate::widgets::field_then_buttons(
                    ui,
                    |ui| {
                        let current = SORTS.iter().find(|(k, _)| *k == view.sort).map(|(_, l)| *l).unwrap_or("Zuletzt geändert");
                        egui::ComboBox::from_id_salt("documents-sort").selected_text(current).show_ui(ui, |ui| {
                            for (k, label) in SORTS {
                                ui.selectable_value(&mut view.sort, k, label);
                            }
                        });
                    },
                    |ui, w| {
                        let r = ui.add(egui::TextEdit::singleline(&mut view.query).hint_text("Nach Titel suchen").desired_width(w));
                        if view.focus_search {
                            r.request_focus();
                            view.focus_search = false;
                        }
                    },
                );
            });
        });
        let shown = entries(&list);
        ScrollArea::vertical().id_salt("documents-list").auto_shrink([false, false]).show(ui, |ui| {
            ui.add_space(8.0);
            column(ui, |ui| {
                if shown.is_empty() {
                    let text = if self.state.artifacts.is_empty() {
                        "Noch keine Dokumente. Mit „Als Dokument“ unter einer Antwort legst du eins an."
                    } else {
                        "Nichts gefunden."
                    };
                    ui.label(muted(&t, text));
                }
                for e in &shown {
                    close |= self.document_row(ui, e);
                }
            });
        });
        if close {
            self.focus_composer = true;
        } else if self.documents.is_none() {
            self.documents = Some(view);
        }
    }

    /// One entry; returns whether it was opened (the page closes, the chat shows it).
    fn document_row(&mut self, ui: &mut Ui, e: &Entry) -> bool {
        let t = self.tokens.clone();
        let mut opened = false;
        let a = &e.meta;
        let title = if a.title.trim().is_empty() { "Ohne Titel" } else { a.title.as_str() };
        let mut detail = vec![a.kind.label().to_string(), format!("geändert {}", crate::home::when(a.updated_at, aiscraft_engine::now_ms()))];
        if let Some(p) = a.project_id.as_ref().and_then(|p| self.state.projects.iter().find(|x| &x.id == p)) {
            detail.push(p.name.clone());
        }
        if let Some(c) = a.conversation_id.as_ref().and_then(|c| self.state.conversation(c)) {
            detail.push(format!("aus „{}“", self.engine.reveal(&c.id, &c.title)));
        }
        let detail = detail.join(" · ");
        Frame::new().fill(t.surface).corner_radius(egui::CornerRadius::same(t.radius)).inner_margin(Margin::symmetric(12, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            crate::widgets::field_then_buttons(
                ui,
                |ui| {
                    let download = ui.button("Herunterladen").on_hover_text("Als Datei speichern, in den Formaten, die zu dieser Art passen");
                    egui::Popup::menu(&download).show(|ui| self.document_downloads(ui, e));
                    let versions = ui.add_enabled(e.versions > 0, egui::Button::new(format!("Versionen ({})", e.versions)));
                    egui::Popup::menu(&versions).show(|ui| self.version_entries(ui, a));
                    if ui.button("Öffnen").clicked() {
                        self.save_if_dirty();
                        self.run("artifact.open", json!({"id": a.id}));
                        opened = true;
                    }
                },
                |ui, w| {
                    ui.allocate_ui_with_layout(egui::vec2(w, 36.0), Layout::top_down(Align::Min), |ui| {
                        ui.set_width(w);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            ui.label(crate::learn_panel::kind_lucide(a.kind).text(15.0).color(t.text2));
                            ui.add(egui::Label::new(RichText::new(title).strong()).truncate()).on_hover_text(title);
                        });
                        ui.add(egui::Label::new(small_muted(&t, &detail)).truncate()).on_hover_text(&detail);
                    });
                },
            );
        });
        ui.add_space(6.0);
        opened
    }

    /// The files this entry saves as (`artifact.export_paths`), each one an `artifact.export`.
    fn document_downloads(&mut self, ui: &mut Ui, e: &Entry) {
        ui.set_min_width(220.0);
        let s = |p: &Value, k: &str| p.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
        for p in &e.formats {
            if ui.button(s(p, "label")).on_hover_text(s(p, "hint")).clicked() {
                let name = aiscraft_engine::office::file_name(&format!("{}{}", e.meta.title, s(p, "suffix")), &s(p, "ext"));
                if let Some(path) = rfd::FileDialog::new().set_file_name(name).save_file() {
                    self.save_if_dirty();
                    let mut params = json!({"id": e.meta.id, "format": s(p, "format"), "path": path.display().to_string()});
                    if let (Some(v), Some(o)) = (p.get("variant").and_then(Value::as_str), params.as_object_mut()) {
                        o.insert("variant".into(), json!(v));
                    }
                    self.run("artifact.export", params);
                }
                ui.close();
            }
        }
    }
}
