//! Bots (#199): the sidebar section, the dialog, the chip in a bot's chat, its starting points
//! in the empty chat and „Senden an“ under answers. The engine does the work (`bot.*`); this
//! file only draws and dispatches commands.

use aiscraft_engine::{BOT_COLORS, BackendStatus, Bot, BotAnswer};
use egui::{Color32, CornerRadius, RichText, Ui};
use serde_json::json;

use crate::app::AisCraftApp;
use crate::dialogs::Dialog;
use crate::icons::Icon;
use crate::widgets::small_muted;

/// A bot's colour; the first bot colour when the text is not one.
pub(crate) fn color(hex: &str) -> Color32 {
    let h = hex.trim_start_matches('#');
    let byte = |i: usize| h.get(i..i + 2).and_then(|s| u8::from_str_radix(s, 16).ok());
    match (h.len(), byte(0), byte(2), byte(4)) {
        (6, Some(r), Some(g), Some(b)) => Color32::from_rgb(r, g, b),
        _ => Color32::from_rgb(0x2f, 0x6f, 0xde),
    }
}

/// The round avatar: the bot's initials on its colour.
fn avatar(p: &egui::Painter, center: egui::Pos2, d: f32, bot: &Bot) {
    p.circle_filled(center, d / 2.0, color(&bot.color));
    p.text(center, egui::Align2::CENTER_CENTER, crate::kit::initials(&bot.name), crate::kit::font((d * 0.42).round(), crate::theme::BOLD), Color32::WHITE);
}

/// What the sidebar says about a bot's state.
fn status_label(status: &str) -> Option<&'static str> {
    match status {
        "arbeitet" => Some("arbeitet"),
        "wartet" => Some("wartet auf dich"),
        _ => None,
    }
}

impl AisCraftApp {
    /// „Bots“ in the sidebar: „+“ for a new one, each bot with its avatar and what it is doing.
    pub(crate) fn bots_section(&mut self, ui: &mut Ui) {
        let t = self.tokens.clone();
        // Without bots only the heading: its „+“ says what a bot is, the list keeps its room.
        let bots = self.state.bots.clone();
        let tip = if bots.is_empty() { "Neuer Bot: übernimmt eine Aufgabe mit eigenem Chat, Modell und Anweisungen" } else { "Neuer Bot" };
        let new = if self.side_nested {
            Some(crate::kit::side_item(ui, &t, Icon::Plus, "Neuer Bot", false).on_hover_text(tip))
        } else {
            crate::kit::section(ui, &t, "Bots", Some(tip))
        };
        if new.is_some_and(|r| r.clicked()) {
            self.dialog = Some(bot_dialog(None, &self.state));
        }
        for bot in bots {
            let status = aiscraft_engine::bot_status(&self.state, &bot);
            let label = match status_label(status) {
                Some(s) => format!("{} · {s}", bot.name),
                None => bot.name.clone(),
            };
            let active = self.state.current.as_deref() == Some(bot.conversation_id.as_str());
            let (resp, more) = crate::kit::side_chat_item(ui, &t, Some(Icon::Sparkles), &label, active, crate::chat_menu::ROW_BUTTON);
            // The avatar where the icon is.
            let r = resp.rect;
            avatar(ui.painter(), egui::pos2(r.left() + 20.5, r.center().y), 20.0, &bot);
            let resp = resp.on_hover_text(match (&bot.question, bot.instructions.trim().is_empty()) {
                // A scheduled run's question waits for the owner (Nod v0.10.16).
                (Some(q), _) => format!("{} fragt: {q}", bot.name),
                (None, true) => bot.name.clone(),
                (None, false) => format!("{}: {}", bot.name, short(&bot.instructions, 160)),
            });
            if resp.clicked() {
                self.explore = None;
                self.run("bot.open", json!({"id": bot.id}));
                self.focus_composer = true;
            }
            let menu = |app: &mut Self, ui: &mut Ui| {
                if ui.button("Bearbeiten").clicked() {
                    app.dialog = Some(bot_dialog(Some(&bot), &app.state));
                    ui.close();
                }
                if ui.button(RichText::new("Entfernen").color(app.tokens.danger)).clicked() {
                    app.dialog = Some(remove_dialog(&app.state, &bot));
                    ui.close();
                }
            };
            resp.context_menu(|ui| menu(self, ui));
            if let Some(more) = &more {
                egui::Popup::menu(more).show(|ui| menu(self, ui));
            }
        }
    }

    /// The bot whose chat is open.
    pub(crate) fn open_bot(&self) -> Option<Bot> {
        let cur = self.state.current.as_deref()?;
        aiscraft_engine::bot_for_conversation(&self.state.bots, cur).cloned()
    }

    /// In the header of a bot's chat: a chip in its colour.
    pub(crate) fn bot_chip(&self, ui: &mut Ui) {
        let Some(bot) = self.open_bot() else { return };
        let c = color(&bot.color);
        let label = format!("Bot: {}", bot.name);
        let g = crate::kit::line(ui, &label, crate::kit::font(12.5, crate::theme::SEMIBOLD), Color32::WHITE, 200.0);
        let (rect, r) = ui.allocate_exact_size(egui::vec2(g.size().x + 18.0, 20.0), egui::Sense::hover());
        r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
        ui.painter().rect_filled(rect, CornerRadius::same(10), c);
        ui.painter().galley(egui::pos2(rect.left() + 9.0, rect.center().y - g.size().y / 2.0), g, Color32::WHITE);
    }

    /// A bot's empty chat: who it is and up to three starting points (with the memory on).
    pub(crate) fn bot_intro(&mut self, ui: &mut Ui) {
        let Some(bot) = self.open_bot() else { return };
        let t = self.tokens.clone();
        ui.add_space(24.0);
        ui.vertical_centered(|ui| {
            let (rect, _) = ui.allocate_exact_size(egui::vec2(56.0, 56.0), egui::Sense::hover());
            avatar(ui.painter(), rect.center(), 56.0, &bot);
            ui.add_space(8.0);
            ui.label(crate::theme::bold(&bot.name).size(22.0).color(t.text));
            let model = self.state.model_name(&bot.backend_id, &bot.model_id);
            let account = self.state.backend(&bot.backend_id).map(|b| b.config.name.clone()).unwrap_or_default();
            ui.label(small_muted(&t, format!("{account} · {model}")));
            if !bot.instructions.trim().is_empty() {
                ui.add_space(4.0);
                ui.add(egui::Label::new(small_muted(&t, short(&bot.instructions, 240))).wrap());
            }
        });
        if bot.ideas.is_empty() {
            return;
        }
        ui.add_space(14.0);
        ui.label(small_muted(&t, "Womit soll ich anfangen?"));
        ui.add_space(4.0);
        for idea in bot.ideas.iter().take(aiscraft_engine::MAX_BOT_IDEAS) {
            if crate::kit::pill(ui, &t, crate::kit::Pill::Soft, Some(Icon::Sparkles), &short(idea, 90), 13.0, None).on_hover_text(idea).clicked() {
                self.run("chat.send", json!({"text": idea}));
            }
        }
    }

    /// Above the composer's text (#293): the bots whose names fit an „@…“ being typed, and where
    /// the message goes, or why it cannot go there. `false` keeps the text from being sent.
    pub(crate) fn bot_mentions(&mut self, ui: &mut Ui) -> bool {
        if self.state.bots.is_empty() || !self.composer.contains('@') {
            return true;
        }
        let t = self.tokens.clone();
        let own = self.state.current.clone();
        let fitting: Vec<Bot> = match open_mention(&self.composer) {
            Some((_, typed)) => {
                let typed = typed.to_lowercase();
                self.state
                    .bots
                    .iter()
                    .filter(|b| own.as_deref() != Some(b.conversation_id.as_str()))
                    .filter(|b| b.name.to_lowercase().starts_with(&typed) && b.name.to_lowercase() != typed)
                    .take(6)
                    .cloned()
                    .collect()
            }
            None => Vec::new(),
        };
        if !fitting.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for bot in &fitting {
                    if colored_pill(ui, &t, &format!("@{}", bot.name), color(&bot.color)).on_hover_text("Diesen Bot beauftragen").clicked() {
                        if let Some((at, _)) = open_mention(&self.composer) {
                            self.composer.truncate(at);
                        }
                        self.composer.push_str(&format!("@{} ", bot.name));
                        self.composer_at_end(ui.ctx());
                    }
                }
            });
        }
        let bots = aiscraft_engine::mentioned_bots(&self.state.bots, &self.composer, own.as_deref());
        if bots.is_empty() {
            return true;
        }
        if let Some(why) = aiscraft_engine::bot_blocked(&self.state, &bots, !self.pending_files.is_empty() || !self.pending_links.is_empty()) {
            ui.add(egui::Label::new(RichText::new(why).color(t.warning).small()).wrap());
            return false;
        }
        let to: Vec<String> = bots
            .iter()
            .map(|b| {
                let account = self.state.backend(&b.backend_id).map(|x| x.config.name.clone()).unwrap_or_default();
                format!("{} ({account} · {})", b.name, self.state.model_name(&b.backend_id, &b.model_id))
            })
            .collect();
        let along = if self.state.messages.is_empty() { "." } else { ", mit den letzten Nachrichten dieses Chats." };
        ui.add(egui::Label::new(small_muted(&t, format!("Geht an {}{along}", to.join(" und ")))).wrap());
        true
    }

    /// Focus the composer with the caret behind its text, so typing goes on after a name put there.
    fn composer_at_end(&mut self, ctx: &egui::Context) {
        let id = egui::Id::unique("composer");
        let mut state = egui::text_edit::TextEditState::load(ctx, id).unwrap_or_default();
        let end = egui::text::CCursor::new(self.composer.chars().count());
        state.cursor.set_char_range(Some(egui::text::CCursorRange::one(end)));
        state.store(ctx, id);
        self.focus_composer = true;
    }

    /// A bot's result in the chat it was asked from (#293): who answers, the answer, and the way
    /// back to the bot.
    pub(crate) fn bot_answer(&mut self, ui: &mut Ui, m: &aiscraft_core::Message, a: &BotAnswer) {
        let t = self.tokens.clone();
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 9.0;
            let (tile, _) = ui.allocate_exact_size(egui::vec2(26.0, 26.0), egui::Sense::hover());
            match &a.bot {
                Some(bot) => avatar(ui.painter(), tile.center(), 26.0, bot),
                None => {
                    ui.painter().circle_filled(tile.center(), 13.0, t.surface_hi);
                }
            }
            ui.label(crate::theme::bold(&a.name).size(14.0).color(t.text));
            ui.label(if a.ok { small_muted(&t, "Bot") } else { RichText::new("hat nicht geklappt").small().color(t.danger) });
        });
        // The step only marks the message; „Neu erzeugen“ would ask this chat's model.
        let mut shown = m.clone();
        shown.activity.retain(|s| s.label != aiscraft_engine::BOT_RESULT && s.label != aiscraft_engine::BOT_ANSWER);
        self.assistant_body(ui, &t, &shown, false, false);
        ui.horizontal_wrapped(|ui| {
            use crate::kit::{Pill, pill};
            if let Some(bot) = &a.bot
                && pill(ui, &t, Pill::Soft, None, "Antworten", 13.0, None).on_hover_text(format!("{} noch einmal schreiben", bot.name)).clicked()
            {
                let name = format!("@{} ", bot.name);
                if !self.composer.starts_with(&name) {
                    self.composer.insert_str(0, &name);
                }
                self.composer_at_end(ui.ctx());
            }
            if self.state.conversation(&a.chat).is_some() && pill(ui, &t, Pill::Ghost, None, "Chat öffnen", 13.0, None).clicked() {
                self.run("chat.open", json!({"id": a.chat}));
            }
        });
    }

    /// „Senden an“ under an answer: the bots other than this chat's own, each in its colour;
    /// once sent, „Gesendet an …“ opens that bot's chat.
    pub(crate) fn send_to_bot(&mut self, ui: &mut Ui, t: &crate::theme::Tokens, m: &aiscraft_core::Message) {
        let own = self.open_bot().map(|b| b.id);
        let bots: Vec<Bot> = self.state.bots.iter().filter(|b| Some(&b.id) != own.as_ref()).cloned().collect();
        if bots.is_empty() {
            return;
        }
        let key = egui::Id::unique(("bot-sent", &m.id));
        let sent: Option<String> = ui.data(|d| d.get_temp(key));
        if let Some(bot) = sent.and_then(|id| bots.iter().find(|b| b.id == id).cloned()) {
            let label = format!("Gesendet an {}", bot.name);
            let r = colored_pill(ui, t, &label, color(&bot.color)).on_hover_text(format!("Chat von {} öffnen", bot.name));
            if r.clicked() {
                self.run("bot.open", json!({"id": bot.id}));
            }
            return;
        }
        let r = crate::kit::pill(ui, t, crate::kit::Pill::Ghost, Some(Icon::Share), "Senden an", 13.0, Some(Icon::ChevronDown))
            .on_hover_text("Die Antwort einem Bot schicken. Lies sie vorher: Sie zählt als deine eigenen Worte.");
        let from = self.state.current.clone();
        egui::Popup::menu(&r).show(|ui| {
            for bot in &bots {
                if ui.button(RichText::new(&bot.name).strong().color(color(&bot.color))).clicked() {
                    self.run("bot.send_to", json!({"bot": bot.id, "text": m.content, "from": from}));
                    ui.data_mut(|d| d.insert_temp(key, bot.id.clone()));
                    ui.close();
                }
            }
        });
    }

    /// `ui.show` targets of this file: "bot_new", "bot:<id or name>" (the dialog) and
    /// "bot_remove:<id or name>" (what removing does, to confirm); `false` otherwise.
    pub(crate) fn show_bot(&mut self, what: &str) -> bool {
        let find = |key: &str| self.state.bots.iter().find(|b| b.id == key || b.name == key);
        let dialog = match what {
            "bot_new" => bot_dialog(None, &self.state),
            w => match (w.strip_prefix("bot:").and_then(find), w.strip_prefix("bot_remove:").and_then(find)) {
                (Some(b), _) => bot_dialog(Some(b), &self.state),
                (None, Some(b)) => remove_dialog(&self.state, b),
                (None, None) => return false,
            },
        };
        self.dialog = Some(dialog);
        true
    }

    /// The dialog's body; returns whether it stays open.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn bot_dialog_body(
        &mut self,
        ui: &mut Ui,
        id: &Option<String>,
        name: &mut String,
        instructions: &mut String,
        color_hex: &mut String,
        backend: &mut String,
        model: &mut String,
    ) -> bool {
        let t = self.tokens.clone();
        ui.heading(if id.is_some() { "Bot bearbeiten" } else { "Neuer Bot" });
        ui.add_space(4.0);
        ui.label(small_muted(
            &t,
            "Ein Bot übernimmt eine Aufgabe, zum Beispiel Elternbriefe. Er hat einen eigenen Chat; seine Fragen, Freigaben und Zeitpläne bleiben dort.",
        ));
        ui.add_space(6.0);
        ui.label("Name");
        ui.add(egui::TextEdit::singleline(name).hint_text("z. B. Elternbriefe").desired_width(f32::INFINITY));
        ui.add_space(6.0);
        ui.label("Farbe");
        ui.horizontal_wrapped(|ui| {
            for c in BOT_COLORS {
                let (rect, r) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
                r.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, color_hex.as_str() == c, format!("Farbe {c}")));
                ui.painter().circle_filled(rect.center(), 10.0, color(c));
                if color_hex.as_str() == c {
                    ui.painter().circle_stroke(rect.center(), 12.0, egui::Stroke::new(2.0, t.text));
                }
                if r.clicked() {
                    *color_hex = c.to_string();
                }
            }
        });
        ui.add_space(6.0);
        ui.label("Modell");
        let current = match self.state.backend(backend) {
            Some(b) if !model.is_empty() => format!("{} · {}", b.config.name, self.state.model_name(backend, model)),
            _ => "Modell wählen".to_string(),
        };
        egui::ComboBox::from_id_salt("bot-model").selected_text(current).width(ui.available_width().min(420.0)).show_ui(ui, |ui| {
            for b in &self.state.backends {
                if !matches!(b.status, BackendStatus::Ready { .. }) || b.models.is_empty() {
                    continue;
                }
                // The account each model comes from: two connections to one provider differ.
                ui.label(small_muted(&t, b.config.name.to_uppercase()));
                for m in &b.models {
                    let on = backend.as_str() == b.config.id && model.as_str() == m.id;
                    if ui.add(egui::Button::selectable(on, format!("{} ({})", m.name, b.config.name))).clicked() {
                        *backend = b.config.id.clone();
                        *model = m.id.clone();
                    }
                }
            }
        });
        ui.add_space(6.0);
        ui.label("Anweisungen");
        ui.add(
            egui::TextEdit::multiline(instructions)
                .hint_text("z. B. Schreibe Elternbriefe freundlich und kurz, in der Sie-Form, mit Datum und Unterschriftszeile.")
                .desired_rows(6)
                .desired_width(f32::INFINITY),
        );
        ui.label(small_muted(&t, "Gehen in seinem Chat als Systemanweisung mit. An AIS.chat nur, wenn du unter „Quellen“ zustimmst."));
        ui.add_space(8.0);
        let mut keep = true;
        ui.horizontal(|ui| {
            let ready = !name.trim().is_empty() && !backend.is_empty() && !model.is_empty();
            if ui.add_enabled(ready, egui::Button::new("Speichern")).clicked() {
                let params = json!({"id": id, "name": name, "instructions": instructions, "color": color_hex, "backend": backend, "model": model});
                self.run(if id.is_some() { "bot.update" } else { "bot.create" }, params);
                keep = false;
            }
            if ui.button("Abbrechen").clicked() {
                keep = false;
            }
        });
        // Removing sits at the bottom of the bot's settings (Nod v0.11.1); the confirmation says
        // what happens.
        if let Some(bot) = id.as_deref().and_then(|id| self.state.bots.iter().find(|b| b.id == id)).cloned() {
            ui.add_space(10.0);
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(small_muted(&t, "Läufe stoppen, Zeitpläne löschen; Chat und Dateien bleiben."));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(RichText::new("Entfernen").color(t.danger)).clicked() {
                        self.dialog = Some(remove_dialog(&self.state, &bot));
                        keep = false;
                    }
                });
            });
        }
        keep
    }
}

/// The dialog for a new bot (the open chat's model, the next colour) or one to edit.
pub(crate) fn bot_dialog(bot: Option<&Bot>, state: &aiscraft_engine::State) -> Dialog {
    match bot {
        Some(b) => Dialog::Bot {
            id: Some(b.id.clone()),
            name: b.name.clone(),
            instructions: b.instructions.clone(),
            color: b.color.clone(),
            backend: b.backend_id.clone(),
            model: b.model_id.clone(),
        },
        None => Dialog::Bot {
            id: None,
            name: String::new(),
            instructions: String::new(),
            color: BOT_COLORS.get(state.bots.len() % BOT_COLORS.len()).copied().unwrap_or("#2f6fde").to_string(),
            backend: state.selection.backend_id.clone(),
            model: state.selection.model_id.clone(),
        },
    }
}

/// A pill filled with a bot's colour.
fn colored_pill(ui: &mut Ui, _t: &crate::theme::Tokens, label: &str, fill: Color32) -> egui::Response {
    let g = crate::kit::line(ui, label, crate::kit::font(13.0, crate::theme::SEMIBOLD), Color32::WHITE, 600.0);
    let (rect, r) = ui.allocate_exact_size(egui::vec2(g.size().x + 26.0, 30.0), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    let fill = if r.hovered() { fill.gamma_multiply(0.85) } else { fill };
    ui.painter().rect_filled(rect, CornerRadius::same(15), fill);
    ui.painter().galley(egui::pos2(rect.left() + 13.0, rect.center().y - g.size().y / 2.0), g, Color32::WHITE);
    r
}

/// The „@…“ the text ends with while a name is typed: where the „@“ stands and what follows it.
fn open_mention(text: &str) -> Option<(usize, &str)> {
    let at = text.rfind('@')?;
    // An address („mail@schule“) is no mention.
    if text.get(..at)?.chars().next_back().is_some_and(char::is_alphanumeric) {
        return None;
    }
    let typed = text.get(at + 1..)?;
    (!typed.starts_with(' ') && !typed.contains('\n')).then_some((at, typed))
}

/// At most `n` characters, with „…“ when cut.
fn short(text: &str, n: usize) -> String {
    let one_line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one_line.chars().count() <= n { one_line } else { format!("{}…", one_line.chars().take(n).collect::<String>()) }
}

/// „Bot entfernen?“ with what stops, what goes and what stays.
fn remove_dialog(state: &aiscraft_engine::State, bot: &Bot) -> Dialog {
    Dialog::Confirm { text: aiscraft_engine::bot_removal_text(state, bot), command: "bot.delete".into(), params: json!({"id": bot.id}) }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_mention_is_open_while_its_name_is_typed() {
        assert_eq!(super::open_mention("Bitte @El"), Some((6, "El")));
        assert_eq!(super::open_mention("@"), Some((0, "")));
        for none in ["", "mail@schule", "@ El", "@Eltern\nneu"] {
            assert_eq!(super::open_mention(none), None, "{none}");
        }
    }

    #[test]
    fn colours_and_short_texts() {
        assert_eq!(super::color("#2b8a3e"), egui::Color32::from_rgb(0x2b, 0x8a, 0x3e));
        assert_eq!(super::color("kaputt"), egui::Color32::from_rgb(0x2f, 0x6f, 0xde));
        assert_eq!(super::short("a  b\nc", 10), "a b c");
        assert_eq!(super::short("abcdef", 3), "abc…");
    }
}
