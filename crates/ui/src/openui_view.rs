//! Interactive answers (#321, beta): an OpenUI program ([`aiscraft_openui`]) drawn with the app's
//! own widgets while it is still being written.
//!
//! The program is model output. It only gets what is here: no HTML, no pictures from elsewhere,
//! no tools. A click that writes to the assistant goes through `openui.send`, which shows the
//! whole message in the chat and never counts it as the owner's words; a web address is shown in
//! full before it opens, because a program can put what was typed into it.

use aiscraft_core::cards::safe_link;
use aiscraft_openui::chat::{LIBRARY, columns, options, shown};
use aiscraft_openui::{Event, Node, Session, Step, Value};
use egui::{CornerRadius, Frame, Margin, RichText, Stroke, Ui, vec2};
use serde_json::json;

use crate::openui_chart::{self as chart, Data};
use crate::theme::{Tokens, bold, medium};
use crate::widgets::small_muted;

/// Parts drawn at most, table cells included: every frame draws them all again.
const MAX_PARTS: usize = 3_000;
const MAX_ROWS: usize = 100;
const MAX_NESTING: usize = 12;

/// A program in the chat, kept between frames with what was entered.
pub(crate) struct Shown {
    session: Session,
    /// The address a click wants to open, until the person confirms or cancels.
    address: Option<String>,
    copied: bool,
}

/// What the person did in one frame.
enum Change {
    Field(Option<String>, Node, Value),
    /// The words on what was clicked, and its actions.
    Click(Option<String>, String, Vec<Step>),
}

struct Draw<'a> {
    t: &'a Tokens,
    md: &'a mut egui_commonmark::CommonMarkCache,
    session: &'a Session,
    /// Which program of the chat, for the ids of its widgets.
    id: egui::Id,
    /// Fields and buttons work: no answer is being written.
    enabled: bool,
    changes: Vec<Change>,
    parts: usize,
    cut: bool,
}

fn wrapped(ui: &mut Ui, text: RichText) -> egui::Response {
    ui.add(egui::Label::new(text).wrap())
}

/// What an action stands for: its steps, or for none the message with the words on it.
fn steps(action: &Value, label: &str) -> Vec<Step> {
    match action {
        Value::Action(s) => s.clone(),
        _ => vec![Step::ToAssistant { message: label.to_string(), context: None }],
    }
}

impl Draw<'_> {
    fn take(&mut self) -> bool {
        self.parts += 1;
        self.cut |= self.parts > MAX_PARTS;
        !self.cut
    }

    fn value(&mut self, ui: &mut Ui, v: &Value, form: Option<&str>, depth: usize) {
        match v {
            Value::Node(n) => self.node(ui, n, form, depth),
            Value::List(items) => self.all(ui, items, form, depth),
            Value::Str(_) | Value::Num(_) if self.take() => {
                wrapped(ui, RichText::new(shown(v)).color(self.t.text));
            }
            _ => {}
        }
    }

    fn all(&mut self, ui: &mut Ui, items: &[Value], form: Option<&str>, depth: usize) {
        for (i, x) in items.iter().enumerate() {
            ui.push_id(i, |ui| self.value(ui, x, form, depth));
        }
    }

    fn node(&mut self, ui: &mut Ui, n: &Node, form: Option<&str>, depth: usize) {
        if depth > MAX_NESTING {
            self.cut = true;
        }
        if depth > MAX_NESTING || !self.take() {
            return;
        }
        let t = self.t;
        let depth = depth + 1;
        match n.kind {
            // The outermost card is the frame around the program.
            "Card" if depth > 1 => {
                Frame::new().fill(t.sunken).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.all(ui, n.list("children"), form, depth);
                });
            }
            "Card" => self.all(ui, n.list("children"), form, depth),
            "CardHeader" => {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 2.0;
                    wrapped(ui, bold(n.text("title")).size(17.0).color(t.text));
                    if !n.text("subtitle").is_empty() {
                        wrapped(ui, RichText::new(n.text("subtitle")).size(13.0).color(t.text2));
                    }
                });
            }
            "TextContent" => match n.text("size").as_str() {
                "small" => _ = wrapped(ui, small_muted(t, crate::widgets::plain(&n.text("text")))),
                "large" => _ = wrapped(ui, bold(crate::widgets::plain(&n.text("text"))).size(19.0).color(t.text)),
                _ => {
                    let text = without_pictures(&n.text("text"));
                    let id = self.id;
                    for (k, seg) in crate::markup::segments(&text).iter().enumerate() {
                        crate::markup::show(ui, self.md, t, seg, (id, self.parts, k));
                    }
                }
            },
            "Callout" => self.callout(ui, n),
            "Metric" => {
                Frame::new().fill(t.sunken).corner_radius(CornerRadius::same(10)).inner_margin(Margin::same(10)).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.0;
                    wrapped(ui, RichText::new(n.text("label")).size(13.0).color(t.text2));
                    wrapped(ui, bold(n.text("value")).size(22.0).color(t.text));
                    if !n.text("detail").is_empty() {
                        wrapped(ui, small_muted(t, n.text("detail")));
                    }
                });
            }
            "Separator" => line(ui, t),
            "Stack" if n.text("direction") == "row" => self.row(ui, n.list("children"), form, depth),
            "Stack" => self.all(ui, n.list("children"), form, depth),
            "Table" => self.table(ui, &columns(n)),
            "BarChart" | "LineChart" | "PieChart" => self.chart(ui, n),
            "Steps" => {
                for (i, s) in nodes(n.list("items")).enumerate() {
                    if !self.take() {
                        return;
                    }
                    ui.horizontal_top(|ui| {
                        let (r, _) = ui.allocate_exact_size(vec2(24.0, 24.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 12.0, t.accent_soft);
                        ui.painter().text(r.center(), egui::Align2::CENTER_CENTER, i + 1, egui::FontId::proportional(13.0), t.accent_ink);
                        ui.vertical(|ui| self.titled(ui, &s.text("title"), &s.text("details")));
                    });
                }
            }
            "ListBlock" => self.list(ui, n, form),
            "TagBlock" => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
                    for tag in n.list("tags").iter().take(50) {
                        Frame::new().fill(t.chip).corner_radius(CornerRadius::same(10)).inner_margin(Margin::symmetric(9, 3)).show(ui, |ui| {
                            ui.label(RichText::new(shown(tag).chars().take(60).collect::<String>()).size(13.0).color(t.chip_text));
                        });
                    }
                });
            }
            "Tabs" => self.tabs(ui, n, form, depth),
            "Accordion" => {
                for (i, x) in nodes(n.list("items")).enumerate() {
                    egui::CollapsingHeader::new(medium(x.text("trigger")).color(t.text)).id_salt((self.id, "acc", x.text("value"), i)).show(ui, |ui| {
                        self.all(ui, x.list("content"), form, depth);
                    });
                }
            }
            "Form" => {
                let name = n.text("name");
                self.all(ui, n.list("fields"), Some(&name), depth);
                self.value(ui, n.prop("buttons"), Some(&name), depth);
            }
            "FormControl" => {
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    let label = wrapped(ui, medium(n.text("label")).size(14.0).color(t.text));
                    match n.prop("input") {
                        Value::Node(i) if self.take() => self.input(ui, i, form, Some(label.id)),
                        _ => {}
                    }
                    if !n.text("hint").is_empty() {
                        wrapped(ui, small_muted(t, n.text("hint")));
                    }
                });
            }
            "Buttons" => {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
                    self.all(ui, n.list("buttons"), form, depth);
                });
            }
            "Button" => self.button(ui, n, form),
            k if aiscraft_openui::chat::INPUTS.contains(&k) => self.input(ui, n, form, None),
            _ => {}
        }
    }

    fn titled(&self, ui: &mut Ui, title: &str, detail: &str) {
        ui.spacing_mut().item_spacing.y = 2.0;
        wrapped(ui, medium(title).color(self.t.text));
        if !detail.is_empty() {
            wrapped(ui, RichText::new(detail).size(13.0).color(self.t.text2));
        }
    }

    fn callout(&self, ui: &mut Ui, n: &Node) {
        let t = self.t;
        let (color, word) = match n.text("variant").as_str() {
            "success" => (t.success, "Gut"),
            "warning" => (t.warning, "Achtung"),
            "error" => (t.danger, "Problem"),
            "info" => (t.accent, "Hinweis"),
            _ => (t.muted, ""),
        };
        let r =
            Frame::new().fill(color.gamma_multiply(0.10)).corner_radius(CornerRadius::same(8)).inner_margin(Margin { left: 14, right: 10, top: 8, bottom: 8 });
        let r = r.show(ui, |ui| {
            ui.set_width(ui.available_width());
            // Colour never stands alone: the kind is there as a word.
            if !word.is_empty() {
                ui.label(small_muted(t, word));
            }
            self.titled(ui, &n.text("title"), &n.text("description"));
        });
        let bar = egui::Rect::from_min_size(r.response.rect.min, vec2(4.0, r.response.rect.height()));
        ui.painter().rect_filled(bar, CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 }, color);
    }

    /// Side by side, as many as have room, the rest in further rows.
    fn row(&mut self, ui: &mut Ui, items: &[Value], form: Option<&str>, depth: usize) {
        if nodes(items).all(|n| n.kind == "Button") && !items.is_empty() {
            ui.horizontal_wrapped(|ui| self.all(ui, items, form, depth));
            return;
        }
        let gap = 10.0;
        let full = ui.available_width();
        let fit = (((full + gap) / (130.0 + gap)) as usize).clamp(1, 4).min(items.len().max(1));
        let w = ((full - gap * (fit as f32 - 1.0)) / fit as f32).max(20.0);
        for (r, chunk) in items.chunks(fit).enumerate() {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for (k, x) in chunk.iter().enumerate() {
                    ui.allocate_ui_with_layout(vec2(w, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(w);
                        ui.push_id((r, k), |ui| self.value(ui, x, form, depth));
                    });
                }
            });
        }
    }

    fn table(&mut self, ui: &mut Ui, cols: &[(String, Vec<String>, bool)]) {
        let t = self.t;
        let rows = cols.iter().map(|c| c.1.len()).max().unwrap_or(0);
        if cols.is_empty() {
            return;
        }
        // Each column its share by its longest text, none under a readable width.
        let need: Vec<f32> =
            cols.iter().map(|c| c.1.iter().take(MAX_ROWS).chain([&c.0]).map(|s| s.chars().count()).max().unwrap_or(0).clamp(5, 32) as f32).collect();
        let gap = 12.0;
        let full = ui.available_width() - gap * (cols.len() as f32 - 1.0);
        let sum: f32 = need.iter().sum();
        let widths: Vec<f32> = need.iter().map(|n| (full * n / sum).max(64.0)).collect();
        egui::ScrollArea::horizontal().id_salt("table").auto_shrink([false, true]).show(ui, |ui| {
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing = vec2(gap, 6.0);
                let row = |ui: &mut Ui, text: &dyn Fn(usize) -> RichText| {
                    ui.horizontal_top(|ui| {
                        for (k, w) in widths.iter().enumerate() {
                            let align = if cols.get(k).is_some_and(|c| c.2) { egui::Align::Max } else { egui::Align::Min };
                            ui.allocate_ui_with_layout(vec2(*w, 0.0), egui::Layout::top_down(align), |ui| {
                                ui.set_width(*w);
                                wrapped(ui, text(k));
                            });
                        }
                    });
                };
                row(ui, &|k| bold(cols.get(k).map_or("", |c| c.0.as_str())).size(13.0).color(t.text));
                for r in 0..rows.min(MAX_ROWS) {
                    self.parts += cols.len();
                    if !self.take() {
                        break;
                    }
                    line(ui, t);
                    row(ui, &|k| RichText::new(cols.get(k).and_then(|c| c.1.get(r)).map_or("", String::as_str)).size(14.0).color(t.text));
                }
            });
        });
        if rows > MAX_ROWS {
            ui.label(small_muted(t, format!("… und {} weitere Zeilen", rows - MAX_ROWS)));
        }
    }

    fn chart(&mut self, ui: &mut Ui, n: &Node) {
        let mut d = Data::of(n);
        if n.kind == "PieChart" {
            d.series = vec![("Wert".into(), n.list("values").iter().map(Value::number).collect())];
        }
        self.parts += d.labels.len() * d.series.len();
        let key = ui.scope_id().with("as-table");
        let mut table: bool = ui.data(|m| m.get_temp(key)).unwrap_or(false);
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            let drawn = !table
                && match n.kind {
                    "BarChart" => chart::bars(ui, self.t, &d),
                    "LineChart" => chart::lines(ui, self.t, &d),
                    _ => chart::shares(ui, self.t, &d),
                };
            if !drawn {
                self.table(ui, &d.columns());
            }
            if d.cut {
                ui.label(small_muted(self.t, "Nur ein Teil der Daten ist zu sehen."));
            }
            if (drawn || table) && ui.add(egui::Button::new(small_muted(self.t, if table { "Als Diagramm" } else { "Als Tabelle" })).frame(false)).clicked() {
                table = !table;
                ui.data_mut(|m| m.insert_temp(key, table));
            }
        });
    }

    fn list(&mut self, ui: &mut Ui, n: &Node, form: Option<&str>) {
        let t = self.t;
        for (i, x) in nodes(n.list("items")).enumerate() {
            if !self.take() {
                return;
            }
            if i > 0 {
                line(ui, t);
            }
            let title = x.text("title");
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0;
                if x.prop("action").is_nothing() {
                    self.titled(ui, &title, &x.text("subtitle"));
                    return;
                }
                let r = ui.add_enabled(self.enabled, egui::Button::new(medium(&title).color(t.link)).frame(false).wrap());
                if !x.text("subtitle").is_empty() {
                    wrapped(ui, RichText::new(x.text("subtitle")).size(13.0).color(t.text2));
                }
                if r.clicked() {
                    self.changes.push(Change::Click(form.map(str::to_string), title.clone(), steps(x.prop("action"), &title)));
                }
            });
        }
    }

    fn tabs(&mut self, ui: &mut Ui, n: &Node, form: Option<&str>, depth: usize) {
        let items: Vec<&Node> = nodes(n.list("items")).collect();
        let key = ui.scope_id().with("tab");
        let mut at: usize = ui.data(|m| m.get_temp(key)).unwrap_or(0);
        ui.horizontal_wrapped(|ui| {
            for (i, x) in items.iter().enumerate() {
                if ui.selectable_label(i == at, x.text("trigger")).clicked() {
                    at = i;
                    ui.data_mut(|m| m.insert_temp(key, at));
                }
            }
        });
        if let Some(x) = items.get(at) {
            ui.push_id(("tab", at), |ui| self.all(ui, x.list("content"), form, depth));
        }
    }

    fn button(&mut self, ui: &mut Ui, n: &Node, form: Option<&str>) {
        let label = n.text("label");
        let kind = if n.text("variant") == "secondary" { crate::kit::Pill::Ghost } else { crate::kit::Pill::Primary };
        let r = ui.add_enabled_ui(self.enabled, |ui| crate::kit::pill(ui, self.t, kind, None, &label.chars().take(80).collect::<String>(), 14.0, None)).inner;
        if r.clicked() {
            self.changes.push(Change::Click(form.map(str::to_string), label.clone(), steps(n.prop("action"), &label)));
        }
    }

    fn input(&mut self, ui: &mut Ui, n: &Node, form: Option<&str>, label: Option<egui::Id>) {
        let t = self.t;
        let id = self.id.with(("field", form, n.text("name")));
        let value = self.session.field(form, n);
        let named = |r: egui::Response| if let Some(l) = label { r.labelled_by(l) } else { r };
        let opts = options(n);
        let mut new = None;
        ui.add_enabled_ui(self.enabled, |ui| {
            // Fields stand on the card's own colour, so they need an outline.
            let w = &mut ui.visuals_mut().widgets;
            w.inactive.bg_stroke = Stroke::new(1.0, t.muted.gamma_multiply(0.6));
            match n.kind {
                "Input" | "TextArea" => {
                    let mut s = value.as_text();
                    let edit = if n.kind == "TextArea" {
                        let rows = n.prop("rows").number();
                        egui::TextEdit::multiline(&mut s).desired_rows(if rows >= 1.0 { rows.min(12.0) as usize } else { 3 })
                    } else {
                        egui::TextEdit::singleline(&mut s)
                    };
                    let r = named(
                        ui.add(
                            edit.id(id)
                                .background_color(t.sunken)
                                .hint_text(n.text("placeholder"))
                                .char_limit(5_000)
                                .desired_width(ui.available_width().min(480.0)),
                        ),
                    );
                    if r.changed() {
                        new = Some(Value::Str(s));
                    }
                }
                "Select" => {
                    let picked = value.as_text();
                    let hint = Some(n.text("placeholder")).filter(|p| !p.is_empty()).unwrap_or_else(|| "Bitte wählen".into());
                    let text = opts.iter().find(|o| o.0 == picked).map_or(hint, |o| o.1.clone());
                    let w = ui.available_width().min(320.0);
                    let r = egui::ComboBox::from_id_salt(id).width(w).truncate().selected_text(text).show_ui(ui, |ui| {
                        for (v, l, _) in &opts {
                            if ui.selectable_label(*v == picked, l).clicked() {
                                new = Some(Value::Str(v.clone()));
                            }
                        }
                    });
                    named(r.response);
                }
                "RadioGroup" => {
                    let picked = value.as_text();
                    for (v, l, d) in &opts {
                        if ui.radio(*v == picked, choice(t, l, d)).clicked() {
                            new = Some(Value::Str(v.clone()));
                        }
                    }
                }
                "CheckBoxGroup" => {
                    let on: Vec<String> = if let Value::List(x) = &value { x.iter().map(Value::as_text).collect() } else { vec![] };
                    for (v, l, d) in &opts {
                        let mut ticked = on.contains(v);
                        if ui.checkbox(&mut ticked, choice(t, l, d)).changed() {
                            // In the order of the options, whatever was ticked first.
                            let keep = |o: &&(String, String, String)| if o.0 == *v { ticked } else { on.contains(&o.0) };
                            new = Some(Value::List(opts.iter().filter(keep).map(|o| Value::Str(o.0.clone())).collect()));
                        }
                    }
                }
                "Slider" => {
                    let (a, b) = (n.prop("min").number(), n.prop("max").number());
                    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
                    let step = Some(n.prop("step").number()).filter(|s| *s > 0.0 && s.is_finite()).unwrap_or(1.0);
                    let mut v = value.number().clamp(lo, hi);
                    ui.spacing_mut().slider_width = (ui.available_width() - 90.0).clamp(60.0, 320.0);
                    let format = |x: f64, _: std::ops::RangeInclusive<usize>| aiscraft_openui::chat::german(x, None);
                    if hi > lo {
                        let r = ui.add(
                            egui::Slider::new(&mut v, lo..=hi)
                                .step_by(step)
                                .trailing_fill(true)
                                .custom_formatter(format)
                                .custom_parser(|s| s.replace('.', "").replace(',', ".").trim().parse().ok()),
                        );
                        if named(r).changed() {
                            new = Some(Value::Num(v));
                        }
                    }
                }
                _ => {}
            }
        });
        if self.session.is_checked(form)
            && let Some(why) = aiscraft_openui::rules::check(n.prop("rules"), &value)
        {
            wrapped(ui, RichText::new(why).size(13.0).color(t.danger));
        }
        if let Some(v) = new {
            self.changes.push(Change::Field(form.map(str::to_string), n.clone(), v));
        }
    }
}

fn nodes(items: &[Value]) -> impl Iterator<Item = &Node> {
    items.iter().filter_map(|v| if let Value::Node(n) = v { Some(&**n) } else { None })
}

fn line(ui: &mut Ui, t: &Tokens) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().hline(r.x_range(), r.center().y, Stroke::new(1.0, t.row_line));
}

fn choice(t: &Tokens, label: &str, detail: &str) -> egui::WidgetText {
    if detail.trim().is_empty() || detail == label {
        return RichText::new(label).color(t.text).into();
    }
    let mut job = egui::text::LayoutJob::default();
    let format = |size, color| egui::TextFormat { font_id: egui::FontId::proportional(size), color, ..Default::default() };
    job.append(&format!("{label}\n"), 0.0, format(14.0, t.text));
    job.append(detail, 0.0, format(12.5, t.text2));
    job.into()
}

/// Markdown whose pictures are links: nothing is fetched because a program is on screen.
fn without_pictures(text: &str) -> String {
    text.replace("![", "[")
}

/// The program as text, for documents and while the beta is off.
pub(crate) fn as_text(ui: &mut Ui, src: &str) -> String {
    let key = egui::Id::unique(("openui-text", src));
    if let Some(s) = ui.data(|m| m.get_temp::<std::sync::Arc<String>>(key)) {
        return s.to_string();
    }
    let text = aiscraft_openui::chat::markdown(src).map_or_else(|| format!("````\n{}\n````", src.trim_end()), |s| without_pictures(&s));
    ui.data_mut(|m| m.insert_temp(key, std::sync::Arc::new(text.clone())));
    text
}

impl crate::app::AisCraftApp {
    /// Program number `k` of answer `m`. `closed`: its block has ended.
    pub(crate) fn openui_block(&mut self, ui: &mut Ui, m: &aiscraft_core::Message, k: usize, src: &str, closed: bool) {
        let t = self.tokens.clone();
        if !self.state.settings.openui {
            let text = as_text(ui, src);
            crate::markup::show(ui, &mut self.md, &t, &crate::markup::Segment::Markdown(text.into()), (&m.id, k));
            return;
        }
        let generating = self.state.is_generating(&m.conversation_id);
        let complete = closed || !generating;
        let key = (m.id.clone(), k);
        // What was entered in other chats goes when there is a lot of it.
        if self.interfaces.len() > 40 {
            let messages = &self.state.messages;
            self.interfaces.retain(|(id, _), _| messages.iter().any(|x| x.id == *id));
        }
        let mut s = self.interfaces.remove(&key).unwrap_or_else(|| Shown { session: Session::new(&LIBRARY, src, complete), address: None, copied: false });
        s.session.update(src, complete);
        let id = egui::Id::unique(("openui", &m.id, k));
        let mut changes = Vec::new();
        Frame::new()
            .fill(t.surface)
            .stroke(Stroke::new(1.0, t.card_stroke))
            .corner_radius(CornerRadius::same(t.radius.max(8)))
            .inner_margin(Margin::same(14))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.spacing_mut().item_spacing.y = 10.0;
                let tree = s.session.tree();
                let Some(root) = &tree.root else {
                    if complete {
                        wrapped(ui, small_muted(&t, "Diese Oberfläche ist fehlerhaft und lässt sich nicht zeigen. „Neu erzeugen“ hilft oft."));
                        egui::CollapsingHeader::new(small_muted(&t, "Quelltext")).id_salt((id, "source")).show(ui, |ui| {
                            wrapped(ui, RichText::new(src.chars().take(6_000).collect::<String>()).monospace().small());
                        });
                    } else {
                        ui.label(small_muted(&t, "Oberfläche entsteht …"));
                    }
                    return;
                };
                let mut d = Draw { t: &t, md: &mut self.md, session: &s.session, id, enabled: !generating, changes: Vec::new(), parts: 0, cut: tree.cut };
                ui.push_id(id, |ui| d.node(ui, root, None, 0));
                let cut = d.cut;
                changes = d.changes;
                if let Some(url) = &s.address {
                    let url = url.clone();
                    line(ui, &t);
                    wrapped(ui, RichText::new("Diese Adresse öffnen?").size(13.0).color(t.text2));
                    wrapped(ui, RichText::new(&url).size(13.0).color(t.text));
                    ui.horizontal(|ui| {
                        if crate::kit::pill(ui, &t, crate::kit::Pill::Primary, None, "Öffnen", 13.0, None).clicked() {
                            ui.ctx().open_url(egui::OpenUrl::new_tab(&url));
                            s.address = None;
                        }
                        if crate::kit::pill(ui, &t, crate::kit::Pill::Ghost, None, "Abbrechen", 13.0, None).clicked() {
                            s.address = None;
                        }
                    });
                }
                if s.copied {
                    ui.label(small_muted(&t, "In die Zwischenablage kopiert"));
                }
                if cut {
                    wrapped(ui, small_muted(&t, "Diese Oberfläche ist sehr groß; ein Teil fehlt."));
                } else if s.session.tree().problems.iter().any(|p| !matches!(p.code, "excess-args" | "no-root")) {
                    wrapped(ui, small_muted(&t, "Ein Teil dieser Oberfläche war fehlerhaft beschrieben und fehlt."));
                }
            });
        for c in changes {
            s.copied = false;
            match c {
                Change::Field(form, node, value) => s.session.set_field(form.as_deref(), &node, value),
                Change::Click(form, label, steps) => {
                    for e in s.session.run(&steps, form.as_deref()) {
                        match e {
                            Event::ToAssistant { message, context, fields, .. } => {
                                let message = if message.trim().is_empty() { label.clone() } else { message };
                                let short = |s: &str| s.chars().take(200).collect::<String>();
                                let mut fields: Vec<_> = fields.iter().map(|f| json!({"label": short(&f.label), "value": f.text})).collect();
                                // Sent, so it is in the message to see.
                                if let Some(c) = context {
                                    fields.push(json!({"label": "Kontext", "value": readable(&c).chars().take(2_000).collect::<String>()}));
                                }
                                let text: String = message.chars().take(2_000).collect();
                                self.run("openui.send", json!({"message_id": m.id, "text": text, "fields": fields}));
                            }
                            Event::OpenUrl(url) => match safe_link(&url) {
                                Some(u) => s.address = Some(u.to_string()),
                                None => log::warn!("Interaktive Antwort: keine Webadresse, nicht geöffnet"),
                            },
                            Event::Custom { name: "CopyToClipboard", args } => {
                                ui.ctx().copy_text(args.first().map(Value::as_text).unwrap_or_default());
                                s.copied = true;
                            }
                            Event::Custom { .. } => {}
                        }
                    }
                }
            }
            ui.ctx().request_repaint();
        }
        self.interfaces.insert(key, s);
    }
}

/// A context value in words: „a: 1, b: x“.
fn readable(v: &Value) -> String {
    match v {
        Value::Obj(o) => o.iter().map(|(k, v)| format!("{k}: {}", readable(v))).collect::<Vec<_>>().join(", "),
        Value::List(l) => l.iter().map(readable).collect::<Vec<_>>().join("; "),
        v => shown(v),
    }
}
