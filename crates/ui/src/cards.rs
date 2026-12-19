//! Answer cards (#150): lists, comparisons, schedules and choices from ```` ```aiscraft-card ````
//! blocks ([`aiscraft_core::cards`]). A choice that is still open offers its options as buttons;
//! a click is the owner's pick (the caller runs `chat.pick`); on a card with `multiple` the
//! owner ticks several and sends them with „Auswahl senden“ (#225). Answered choices stay visible,
//! read-only. Only http(s) and mailto links are links; any other address is plain text.
//!
//! Every width comes from the space the card gets, so a card never sticks out of the chat.

use aiscraft_core::cards::{Card, ChoiceCard, ComparisonCard, ListCard, ScheduleCard, safe_link};
use egui::text::LayoutJob;
use egui::{CornerRadius, FontId, Frame, Margin, RichText, Stroke, TextFormat, Ui};

use crate::theme::Tokens;

/// How a choice card stands, for the chat (documents show every card read-only).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ChoiceView {
    /// The options a later owner message picked (several on a card with `multiple`, #225).
    pub answered: Vec<usize>,
    /// Where an open card with `multiple` keeps the ticked options between frames.
    pub key: Option<egui::Id>,
    /// Whether options can still be picked.
    pub open: bool,
    /// In the chat (with a line on how the choice stands), not in a document.
    pub chat: bool,
}

/// Draw one card. Returns the options the owner picked, for an open choice: one click on a
/// single choice, the ticked ones and „Auswahl senden“ on a card with `multiple` (#225).
pub fn show(ui: &mut Ui, t: &Tokens, card: &Card, choice: ChoiceView) -> Option<Vec<usize>> {
    let mut picked = None;
    Frame::new()
        .fill(t.surface)
        .stroke(Stroke::new(1.0, t.card_stroke))
        .corner_radius(CornerRadius::same(t.radius.max(8)))
        .inner_margin(Margin::same(12))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.spacing_mut().item_spacing.y = 6.0;
            let (kind, title) = (kind_label(card), card.title().trim());
            ui.label(RichText::new(kind).small().color(t.muted));
            if !title.is_empty() {
                ui.add(egui::Label::new(crate::theme::bold(title).size(15.0).color(t.text)).wrap());
            }
            match card {
                Card::List(c) => list(ui, t, c),
                Card::Comparison(c) => comparison(ui, t, c),
                Card::Schedule(c) => schedule(ui, t, c),
                Card::Choice(c) => picked = options(ui, t, c, choice),
            }
        });
    picked
}

fn kind_label(card: &Card) -> &'static str {
    match card {
        Card::List(_) => "Liste",
        Card::Comparison(_) => "Vergleich",
        Card::Schedule(_) => "Zeitplan",
        Card::Choice(_) => "Auswahl",
    }
}

fn rule(ui: &mut Ui, t: &Tokens) {
    let r = ui.available_rect_before_wrap();
    let y = ui.cursor().min.y;
    ui.painter().hline(r.x_range(), y, Stroke::new(1.0, t.row_line));
    ui.add_space(1.0);
}

fn detail(ui: &mut Ui, t: &Tokens, text: &str) {
    if !text.trim().is_empty() {
        ui.add(egui::Label::new(RichText::new(text.trim()).size(13.0).color(t.text2)).wrap());
    }
}

/// A link: clickable for http(s) and mailto only, else the address as plain text.
fn link(ui: &mut Ui, t: &Tokens, address: &str) {
    let address = address.trim();
    if address.is_empty() {
        return;
    }
    let short: String = address.chars().take(70).collect();
    let short = if address.chars().count() > 70 { format!("{short}…") } else { short };
    match safe_link(address) {
        Some(url) => {
            ui.add(egui::Hyperlink::from_label_and_url(RichText::new(short).size(13.0).color(t.link), url).open_in_new_tab(true)).on_hover_text(url);
        }
        None => {
            ui.add(egui::Label::new(RichText::new(short).size(13.0).color(t.muted)).wrap()).on_hover_text("Keine Web- oder E-Mail-Adresse, deshalb kein Link");
        }
    }
}

fn list(ui: &mut Ui, t: &Tokens, c: &ListCard) {
    for (k, item) in c.items.iter().enumerate() {
        if k > 0 {
            rule(ui, t);
        }
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            ui.add(egui::Label::new(crate::theme::medium(item.title.trim()).color(t.text)).wrap());
            detail(ui, t, &item.detail);
            link(ui, t, &item.link);
        });
    }
}

/// Cells of one row, each with its share of the width.
fn cells(ui: &mut Ui, widths: &[f32], mut cell: impl FnMut(&mut Ui, usize)) {
    ui.horizontal_top(|ui| {
        for (k, w) in widths.iter().enumerate() {
            ui.allocate_ui_with_layout(egui::vec2(*w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(*w);
                cell(ui, k);
            });
        }
    });
}

fn comparison(ui: &mut Ui, t: &Tokens, c: &ComparisonCard) {
    let gap = ui.spacing().item_spacing.x;
    let n = c.columns.len() + 1;
    let avail = (ui.available_width() - gap * (n as f32 - 1.0)).max(n as f32 * 20.0);
    // The attribute column a little narrower than the compared ones.
    let first = (avail / n as f32 * 0.8).max(20.0);
    let rest = ((avail - first) / (n as f32 - 1.0).max(1.0)).max(20.0);
    let widths: Vec<f32> = std::iter::once(first).chain(std::iter::repeat_n(rest, n - 1)).collect();
    cells(ui, &widths, |ui, k| {
        if let Some(col) = k.checked_sub(1).and_then(|i| c.columns.get(i)) {
            ui.add(egui::Label::new(crate::theme::bold(col.trim()).color(t.text)).wrap());
        }
    });
    for row in &c.rows {
        rule(ui, t);
        cells(ui, &widths, |ui, k| match k.checked_sub(1) {
            None => {
                ui.add(egui::Label::new(crate::theme::medium(row.label.trim()).size(13.0).color(t.text2)).wrap());
            }
            Some(i) => {
                ui.add(egui::Label::new(RichText::new(row.values.get(i).map(|v| v.trim()).unwrap_or("")).size(13.5).color(t.text)).wrap());
            }
        });
    }
}

fn schedule(ui: &mut Ui, t: &Tokens, c: &ScheduleCard) {
    let gap = ui.spacing().item_spacing.x;
    let avail = ui.available_width();
    let time_w = (avail * 0.28).clamp(40.0, 120.0);
    let widths = [time_w, (avail - time_w - gap).max(40.0)];
    for (k, slot) in c.items.iter().enumerate() {
        if k > 0 {
            rule(ui, t);
        }
        cells(ui, &widths, |ui, col| {
            if col == 0 {
                ui.add(egui::Label::new(crate::theme::medium(slot.time.trim()).size(13.0).color(t.accent)).wrap());
            } else {
                ui.spacing_mut().item_spacing.y = 2.0;
                ui.add(egui::Label::new(crate::theme::medium(slot.title.trim()).color(t.text)).wrap());
                detail(ui, t, &slot.detail);
            }
        });
    }
}

/// An option's text: the label, and the detail below it, smaller.
fn option_text(ui: &Ui, t: &Tokens, label: &str, detail: &str, color: egui::Color32) -> LayoutJob {
    let body = egui::TextStyle::Body.resolve(ui.style());
    let mut job = LayoutJob::default();
    job.append(label.trim(), 0.0, TextFormat { font_id: body.clone(), color, ..Default::default() });
    if !detail.trim().is_empty() {
        job.append(
            &format!("\n{}", detail.trim()),
            0.0,
            TextFormat { font_id: FontId::new(body.size * 0.87, body.family), color: t.muted, ..Default::default() },
        );
    }
    job.wrap.max_width = ui.available_width() - 2.0 * ui.spacing().button_padding.x;
    job
}

fn options(ui: &mut Ui, t: &Tokens, c: &ChoiceCard, choice: ChoiceView) -> Option<Vec<usize>> {
    let ticking = c.multiple && choice.open;
    let key = choice.key.unwrap_or_else(|| ui.scope_id().with("choice"));
    let mut ticked: Vec<usize> = if ticking { ui.data(|d| d.get_temp::<Vec<usize>>(key)).unwrap_or_default() } else { Vec::new() };
    let mut picked = None;
    for (k, o) in c.options.iter().enumerate() {
        let mine = choice.answered.contains(&k) || ticked.contains(&k);
        let color = if choice.open || mine { t.text } else { t.muted };
        let text = option_text(ui, t, &o.label, &o.detail, color);
        let mut b = egui::Button::new(text).min_size(egui::vec2(ui.available_width(), 34.0)).corner_radius(CornerRadius::same(8)).wrap();
        b = if mine {
            b.fill(t.accent_soft).stroke(Stroke::new(1.5, t.accent))
        } else if choice.open {
            b.fill(t.surface_hi).stroke(Stroke::new(1.0, t.accent.gamma_multiply(0.6)))
        } else {
            b.fill(t.surface).stroke(Stroke::new(1.0, t.border))
        };
        let r = ui.add_enabled(choice.open, b.selected(ticking && mine));
        let r = match (choice.open, ticking) {
            (true, true) => r.on_hover_text(if mine { "Abwählen" } else { "Auswählen" }),
            (true, false) => r.on_hover_text("Als deine Antwort senden"),
            _ => r,
        };
        if r.clicked() {
            if ticking {
                match ticked.iter().position(|x| *x == k) {
                    Some(i) => {
                        ticked.remove(i);
                    }
                    None => ticked.push(k),
                }
            } else {
                picked = Some(vec![k]);
            }
        }
    }
    if ticking {
        let n = ticked.len();
        let label = if n == 0 { "Auswahl senden".to_string() } else { format!("Auswahl senden ({n})") };
        if ui.add_enabled(n > 0, egui::Button::new(label)).clicked() {
            picked = Some(std::mem::take(&mut ticked));
        }
        ui.data_mut(|d| d.insert_temp(key, ticked));
    }
    let answered: Vec<String> = choice.answered.iter().filter_map(|k| c.options.get(*k)).map(|o| format!("„{}“", o.label.trim())).collect();
    let note = match (answered.is_empty(), choice.open) {
        (false, _) => format!("Beantwortet: {}", answered.join(", ")),
        (true, true) if c.multiple => "Wähle alle, die passen, dann „Auswahl senden“. Du kannst auch selbst etwas schreiben.".to_string(),
        (true, true) => "Antippen sendet die Option als deine Antwort. Du kannst auch selbst etwas schreiben.".to_string(),
        (true, false) => "Nicht über eine Option beantwortet.".to_string(),
    };
    if choice.chat {
        ui.add(egui::Label::new(RichText::new(note).small().color(t.muted)).wrap());
    }
    picked
}

impl crate::app::AisCraftApp {
    /// A card in answer `m` of the chat: `k` counts the choice cards drawn so far in it. A click
    /// on an option of an open choice is the owner's pick.
    pub(crate) fn card_block(&mut self, ui: &mut Ui, m: &aiscraft_core::Message, card: &Card, k: &mut usize) {
        let t = self.tokens.clone();
        let mut view = ChoiceView { chat: true, ..Default::default() };
        let mut index = 0;
        if matches!(card, Card::Choice(_)) {
            index = *k;
            *k += 1;
            // The answer as shown and the owner's later messages, names as the owner reads them.
            let conv = self.state.current.clone().unwrap_or_default();
            let generating = self.state.is_generating(&conv);
            let later = self.state.messages.iter().skip_while(|x| x.id != m.id).skip(1).filter(|x| x.role == aiscraft_core::Role::User).map(|x| {
                let mut x = x.clone();
                x.content = self.engine.reveal(&conv, &x.content);
                x
            });
            let msgs: Vec<aiscraft_core::Message> = std::iter::once(m.clone()).chain(later).collect();
            if let Some(s) = aiscraft_engine::cards::choice_states(&msgs, &m.id).get(index) {
                view.answered = s.answered.clone();
                view.key = Some(egui::Id::unique(("choice", &m.id, index)));
                view.open = s.open && !generating;
            }
        }
        if let Some(options) = show(ui, &t, card, view) {
            self.run("chat.pick", serde_json::json!({"message_id": m.id, "options": options, "card": index}));
        }
    }
}
