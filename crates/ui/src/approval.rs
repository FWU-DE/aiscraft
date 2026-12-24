//! The approval card („Darf ich das ausführen?“, #67): the action and the few values to check in
//! bold, the trust check's verdict, the full arguments folded under „Alle Angaben“. The yes is
//! bound to exactly these arguments, as before.

use aiscraft_engine::Approval;
use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui};
use serde_json::{Value, json};

use crate::theme::Tokens;
use crate::widgets::{accent_button, small_muted};

/// The sentence of the card: „Kalender · Termin verschieben: Titel **Elternabend 7b**, Beginn
/// **Sa, 12. Dez. 2026, 19:00**“, one label so it wraps as text.
pub(crate) fn sentence(ui: &Ui, t: &Tokens, a: &Approval) -> egui::text::LayoutJob {
    let style = ui.style().clone();
    let mut job = egui::text::LayoutJob::default();
    let mut add = |text: RichText| text.append_to(&mut job, &style, egui::FontSelection::Default, egui::Align::Center);
    add(crate::theme::semibold(a.label.as_str()).color(t.text));
    for (i, h) in a.highlights.iter().enumerate() {
        add(RichText::new(if i == 0 { ": " } else { ", " }).color(t.muted));
        add(RichText::new(format!("{} ", h.label)).color(t.muted));
        add(crate::theme::semibold(h.value.as_str()).color(t.text));
    }
    job
}

/// The owner's answer on a card.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Answer {
    /// Yes; with the changed values when the owner edited them (#145).
    Allow(Option<serde_json::Map<String, Value>>),
    Deny,
    /// Not an answer yet: the owner opened (`true`) or closed the fields, and the wait rests
    /// meanwhile (#169).
    Editing(bool),
}

impl Answer {
    /// The command to run: `tool.answer`, or `tool.editing` while the values are changed.
    pub(crate) fn command(&self) -> &'static str {
        match self {
            Answer::Editing(_) => "tool.editing",
            _ => "tool.answer",
        }
    }

    /// The params of [`Answer::command`].
    pub(crate) fn params(&self, id: &str) -> Value {
        match self {
            Answer::Allow(Some(edits)) => json!({"id": id, "allow": true, "edits": edits}),
            Answer::Allow(None) => json!({"id": id, "allow": true}),
            Answer::Deny => json!({"id": id, "allow": false}),
            Answer::Editing(on) => json!({"id": id, "editing": on}),
        }
    }
}

/// A value being edited on the card: text (also numbers, as typed) or yes/no.
#[derive(Debug, Clone, PartialEq)]
enum Draft {
    Text(String),
    Bool(bool),
}

/// The card's edits, kept in egui's memory while the card is open (#145). `None`: not editing.
type Drafts = Vec<(String, Draft)>;

fn drafts_id(a: &Approval) -> egui::Id {
    egui::Id::unique(("approval-edit", &a.id))
}

fn start_drafts(a: &Approval) -> Drafts {
    a.editable
        .iter()
        .filter_map(|f| {
            let d = match a.arguments.get(&f.key)? {
                Value::Bool(b) => Draft::Bool(*b),
                Value::String(s) => Draft::Text(s.clone()),
                Value::Number(n) => Draft::Text(n.to_string()),
                _ => return None,
            };
            Some((f.key.clone(), d))
        })
        .collect()
}

/// The changed values as JSON, typed like the model's values; a number that does not parse goes
/// as text and the engine says what is wrong.
fn edits_of(a: &Approval, drafts: &Drafts) -> Option<serde_json::Map<String, Value>> {
    let mut out = serde_json::Map::new();
    for (key, d) in drafts {
        let Some(old) = a.arguments.get(key) else { continue };
        let new = match (d, old) {
            (Draft::Bool(b), _) => Value::Bool(*b),
            (Draft::Text(s), Value::Number(n)) => {
                let s = s.trim().replace(',', ".");
                if n.is_f64() {
                    s.parse::<f64>().ok().and_then(serde_json::Number::from_f64).map(Value::Number).unwrap_or(Value::String(s))
                } else {
                    s.parse::<i64>().map(Value::from).unwrap_or(Value::String(s))
                }
            }
            (Draft::Text(s), _) => Value::String(s.clone()),
        };
        if &new != old {
            out.insert(key.clone(), new);
        }
    }
    (!out.is_empty()).then_some(out)
}

/// The edit fields: label above, field below, as wide as the card.
fn edit_fields(ui: &mut Ui, t: &Tokens, a: &Approval, drafts: &mut Drafts) {
    for (key, d) in drafts.iter_mut() {
        let label = a.editable.iter().find(|f| &f.key == key).map(|f| f.label.as_str()).unwrap_or(key.as_str());
        match d {
            Draft::Bool(b) => {
                ui.checkbox(b, label);
            }
            Draft::Text(s) => {
                let name = ui.label(small_muted(t, label));
                let long = s.contains('\n') || s.chars().count() > 80;
                let edit = if long { egui::TextEdit::multiline(s).desired_rows(4) } else { egui::TextEdit::singleline(s) };
                ui.add(edit.desired_width(ui.available_width()).id_salt(("approval-field", &a.id, key.as_str()))).labelled_by(name.id);
            }
        }
        ui.add_space(4.0);
    }
}

/// One card: „Einmal erlauben“, „Ablehnen“, or „Werte ändern“ and then „Mit Änderungen
/// erlauben“ (#145).
pub(crate) fn card(ui: &mut Ui, t: &Tokens, a: &Approval) -> Option<Answer> {
    let mut answer = None;
    let id = drafts_id(a);
    let mut drafts: Option<Drafts> = ui.data(|d| d.get_temp(id));
    let mut start = false;
    let mut discard = false;
    Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.5, if a.destructive { t.danger } else { t.accent }))
        .corner_radius(CornerRadius::same(t.radius))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            ui.label(RichText::new("Darf ich das ausführen?").strong());
            let job = sentence(ui, t, a);
            ui.add(egui::Label::new(job).wrap());
            if let Some(i) = &a.info {
                ui.add(egui::Label::new(small_muted(t, i.as_str())).wrap());
            }
            if let Some(n) = &a.note {
                ui.label(RichText::new(n).color(t.warning).small());
            }
            if a.destructive {
                ui.label(RichText::new("Der Konnektor kennzeichnet das als verändernd oder löschend.").color(t.danger).small());
            }
            if let Some(tr) = &a.trust {
                if tr.covered {
                    ui.label(RichText::new(format!("Deine Bitte deckt das: „{}“", tr.quote)).color(t.success).small());
                } else {
                    ui.label(RichText::new(format!("Nicht von deinen Worten gedeckt: {}", tr.reason)).color(t.warning).small());
                }
            }
            if let Some(r) = &a.reason {
                ui.add(egui::Label::new(small_muted(t, r.as_str())).wrap());
            }
            if let Some(w) = &a.window {
                // Computer use (#97): what the program shows around the control, as checked.
                egui::CollapsingHeader::new(small_muted(t, "Fensterinhalt")).id_salt(("approval-window", &a.id)).default_open(true).show(ui, |ui| {
                    Frame::new().fill(t.code_bg).corner_radius(CornerRadius::same(6)).inner_margin(Margin::same(8)).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(w.chars().take(3000).collect::<String>()).monospace().small()).wrap());
                    });
                });
            }
            if let Some(d) = drafts.as_mut() {
                ui.add_space(4.0);
                ui.label(small_muted(t, "Ändere die Werte; erlaubt wird genau deine Fassung. Solange du änderst, verfällt die Frage nicht."));
                edit_fields(ui, t, a, d);
            }
            egui::CollapsingHeader::new(small_muted(t, "Alle Angaben")).id_salt(("approval-args", &a.id)).default_open(a.highlights.is_empty()).show(
                ui,
                |ui| {
                    let args = serde_json::to_string_pretty(&a.arguments).unwrap_or_default();
                    Frame::new().fill(t.code_bg).corner_radius(CornerRadius::same(6)).inner_margin(Margin::same(8)).show(ui, |ui| {
                        ui.add(egui::Label::new(RichText::new(args.chars().take(4000).collect::<String>()).monospace().small()).wrap());
                    });
                },
            );
            ui.horizontal_wrapped(|ui| {
                if let Some(d) = drafts.as_ref() {
                    if accent_button(ui, t, "Mit Änderungen erlauben").clicked() {
                        answer = Some(Answer::Allow(edits_of(a, d)));
                    }
                    if ui.button("Ablehnen").clicked() {
                        answer = Some(Answer::Deny);
                    }
                    if ui.button("Änderungen verwerfen").clicked() {
                        discard = true;
                        answer = Some(Answer::Editing(false));
                    }
                } else {
                    if accent_button(ui, t, "Einmal erlauben").clicked() {
                        answer = Some(Answer::Allow(None));
                    }
                    if ui.button("Ablehnen").clicked() {
                        answer = Some(Answer::Deny);
                    }
                    if !a.editable.is_empty() && ui.button("Werte ändern").clicked() {
                        start = true;
                        answer = Some(Answer::Editing(true));
                    }
                }
                ui.label(small_muted(t, "Gilt nur für genau diese Angaben."));
            });
        });
    // The draft stays until the card goes: a change the engine refuses can be corrected.
    if start {
        drafts = Some(start_drafts(a));
    }
    match drafts {
        Some(d) if !discard => ui.data_mut(|m| {
            m.insert_temp(id, d);
        }),
        _ => ui.data_mut(|m| {
            m.remove::<Drafts>(id);
        }),
    }
    answer
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]
    use aiscraft_engine::{Approval, Highlight};
    use egui_kittest::kittest::Queryable as _;
    use serde_json::json;

    fn approval(args: serde_json::Value) -> Approval {
        let schema = json!({});
        Approval {
            id: "a1".into(),
            conversation_id: "c".into(),
            tool: "k__send".into(),
            label: "Schulmail · Mail senden".into(),
            highlights: aiscraft_engine::highlights::highlights(&args, &schema),
            arguments: args,
            destructive: false,
            trust: None,
            reason: None,
            info: None,
            note: None,
            window: None,
            editable: Vec::new(),
        }
    }

    /// The values to check are in the sentence; the JSON is folded until „Alle Angaben“ opens.
    #[test]
    fn card_shows_the_values_to_check_and_folds_the_json() {
        let a = approval(json!({"an": "kollegium@schule.de", "betreff": "Konferenz am 4. Dezember", "text": "Liebe Kolleginnen und Kollegen, GEHEIMER TEXT"}));
        assert_eq!(
            a.highlights,
            [
                Highlight { label: "An".into(), value: "kollegium@schule.de".into() },
                Highlight { label: "Betreff".into(), value: "Konferenz am 4. Dezember".into() }
            ]
        );
        let t = crate::theme::Tokens::modern_light();
        let answer = std::cell::RefCell::new(None);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(700.0, 400.0)).build_ui(|ui| {
            // The app's fonts (with „semibold“) apply from the next frame on.
            if ui.ctx().cumulative_pass_nr() == 0 {
                crate::theme::install_fonts(ui.ctx());
                return;
            }
            if let Some(x) = super::card(ui, &t, &a) {
                *answer.borrow_mut() = Some(x);
            }
        });
        h.run();
        // One label, so it wraps as text; the values are in it.
        let _ = h.get_by_label_contains("Schulmail · Mail senden: An kollegium@schule.de, Betreff Konferenz am 4. Dezember");
        assert!(h.query_by_label_contains("GEHEIMER TEXT").is_none(), "the JSON is folded");
        assert!(h.query_by_label("Werte ändern").is_none(), "nothing to edit, no button");
        h.get_by_label("Alle Angaben").click();
        h.run();
        assert!(h.query_by_label_contains("GEHEIMER TEXT").is_some(), "„Alle Angaben“ shows the full arguments");
        h.get_by_label("Einmal erlauben").click();
        h.run();
        drop(h);
        assert_eq!(answer.into_inner(), Some(super::Answer::Allow(None)));
    }

    /// #197: a schedule's card reads in plain words and says what the yes allows.
    #[test]
    fn schedule_card_reads_in_plain_words() {
        let mut a = approval(json!({"title": "Wochenüberblick", "prompt": "x", "cron": "0 7 * * 1-5"}));
        a.label = "AIS.ChatCraft · Zeitplan anlegen".into();
        a.highlights =
            vec![Highlight { label: "Titel".into(), value: "Wochenüberblick".into() }, Highlight { label: "Wann".into(), value: "Werktags um 7:00".into() }];
        a.info = Some("Der Zeitplan darf lesen und Entwürfe schreiben.".into());
        let t = crate::theme::Tokens::modern_light();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(700.0, 400.0)).build_ui(|ui| {
            if ui.ctx().cumulative_pass_nr() == 0 {
                crate::theme::install_fonts(ui.ctx());
                return;
            }
            let _ = super::card(ui, &t, &a);
        });
        h.run();
        let _ = h.get_by_label_contains("Zeitplan anlegen: Titel Wochenüberblick, Wann Werktags um 7:00");
        let _ = h.get_by_label("Der Zeitplan darf lesen und Entwürfe schreiben.");
        assert!(h.query_by_label_contains("0 7 * * 1-5").is_none(), "the rule stays folded");
    }

    /// #145: „Werte ändern“ opens a field per value; „Mit Änderungen erlauben“ answers with
    /// exactly the changed values, typed like the model's; „Änderungen verwerfen“ goes back.
    #[test]
    fn card_edits_the_values_before_the_yes() {
        use egui::accesskit::Role;
        use egui_kittest::kittest::By;
        let mut a = approval(json!({"an": "kollegium@schule.de", "betreff": "Konferenz am 4. Dezember", "anzahl": 3, "dringend": false, "meta": {"x": 1}}));
        a.editable = ["an", "betreff", "anzahl", "dringend"]
            .iter()
            .zip(["An", "Betreff", "Anzahl", "Dringend"])
            .map(|(k, l)| aiscraft_engine::EditField { key: (*k).into(), label: l.into() })
            .collect();
        let t = crate::theme::Tokens::modern_light();
        let answer = std::cell::RefCell::new(None);
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(700.0, 600.0)).build_ui(|ui| {
            if ui.ctx().cumulative_pass_nr() == 0 {
                crate::theme::install_fonts(ui.ctx());
                return;
            }
            if let Some(x) = super::card(ui, &t, &a) {
                *answer.borrow_mut() = Some(x);
            }
        });
        h.run();
        assert!(h.query_all(By::new().role(Role::TextInput)).next().is_none(), "no fields before „Werte ändern“");
        h.get_by_label("Werte ändern").click();
        h.run();
        assert_eq!(h.query_all(By::new().role(Role::TextInput)).count(), 3, "a field for each text and number");
        // #169: opening the fields tells the engine, so the question does not run out meanwhile.
        assert_eq!(answer.borrow().clone(), Some(super::Answer::Editing(true)));
        let _ = h.get_by_label_contains("Solange du änderst, verfällt die Frage nicht.");
        // Replace the subject, the number; tick „Dringend“.
        let field = |label: &'static str| By::new().role(Role::TextInput).label(label);
        let replace = |h: &mut egui_kittest::Harness<'_>, label: &'static str, text: &str| {
            h.get(field(label)).focus();
            h.run();
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.get(field(label)).type_text(text);
            h.run();
        };
        replace(&mut h, "Betreff", "Konferenz verschoben");
        replace(&mut h, "Anzahl", "5");
        h.get_by_label("Dringend").click();
        h.run();
        // Discarding goes back to the card as it was, and the time runs again.
        h.get_by_label("Änderungen verwerfen").click();
        h.run();
        assert!(h.query_all(By::new().role(Role::TextInput)).next().is_none());
        assert_eq!(answer.borrow().clone(), Some(super::Answer::Editing(false)));
        h.get_by_label("Werte ändern").click();
        h.run();
        replace(&mut h, "Betreff", "Konferenz verschoben");
        replace(&mut h, "Anzahl", "5");
        h.get_by_label("Dringend").click();
        h.run();
        h.get_by_label("Mit Änderungen erlauben").click();
        h.run();
        drop(h);
        let got = answer.into_inner().unwrap();
        let super::Answer::Allow(Some(edits)) = &got else { panic!("{got:?}") };
        assert_eq!(serde_json::Value::Object(edits.clone()), json!({"betreff": "Konferenz verschoben", "anzahl": 5, "dringend": true}), "only what changed");
        assert_eq!(got.params("a1")["edits"]["anzahl"], 5);
        assert_eq!(super::Answer::Deny.params("a1"), json!({"id": "a1", "allow": false}));
        assert_eq!((got.command(), super::Answer::Deny.command()), ("tool.answer", "tool.answer"));
        let editing = super::Answer::Editing(true);
        assert_eq!((editing.command(), editing.params("a1")), ("tool.editing", json!({"id": "a1", "editing": true})));
    }

    /// Without values worth highlighting, the arguments are open from the start.
    #[test]
    fn card_without_highlights_shows_the_arguments() {
        let a = approval(json!({"x": "nur das"}));
        assert!(a.highlights.is_empty());
        let t = crate::theme::Tokens::modern_light();
        let mut h = egui_kittest::Harness::builder().with_size(egui::vec2(700.0, 400.0)).build_ui(|ui| {
            // The app's fonts (with „semibold“) apply from the next frame on.
            if ui.ctx().cumulative_pass_nr() == 0 {
                crate::theme::install_fonts(ui.ctx());
                return;
            }
            let _ = super::card(ui, &t, &a);
        });
        h.run();
        assert!(h.query_by_label_contains("nur das").is_some());
    }
}
