//! Charts of interactive answers (#321): bars, lines and shares, drawn with egui.
//!
//! One axis, thin marks, hairline grid, text in text colours only; two or more series have a
//! legend, every mark says its value on hover, and „Als Tabelle“ shows the numbers (some light
//! hues have little contrast on white, so colour is never the only way to read them).

use aiscraft_openui::Node;
use aiscraft_openui::chat::{german, series, shown};
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Shape, Stroke, Ui, pos2, vec2};

use crate::theme::Tokens;

/// Categorical colours in fixed order, checked for colour blindness side by side in this order.
const LIGHT: [Color32; 6] = [
    Color32::from_rgb(0x25, 0x7d, 0xe0),
    Color32::from_rgb(0xf4, 0x72, 0x30),
    Color32::from_rgb(0x00, 0xb8, 0x94),
    Color32::from_rgb(0xf2, 0xa6, 0x00),
    Color32::from_rgb(0xee, 0x7f, 0xac),
    Color32::from_rgb(0x00, 0x8a, 0x17),
];
const DARK: [Color32; 6] = [
    Color32::from_rgb(0x33, 0x8c, 0xed),
    Color32::from_rgb(0xe7, 0x66, 0x24),
    Color32::from_rgb(0x00, 0xa8, 0x88),
    Color32::from_rgb(0xd2, 0x8e, 0x05),
    Color32::from_rgb(0xe2, 0x4d, 0x8b),
    Color32::from_rgb(0x0a, 0xac, 0x23),
];
/// Groups along the axis; more are not readable.
const MAX_POINTS: usize = 60;
const SMALL: f32 = 12.0;

fn color(t: &Tokens, i: usize) -> Color32 {
    (if t.dark { DARK } else { LIGHT }).get(i).copied().unwrap_or(t.muted)
}

/// What is behind the marks: the gaps between them are drawn in it.
fn behind(t: &Tokens) -> Color32 {
    t.opaque(t.surface)
}

pub(crate) struct Data {
    pub labels: Vec<String>,
    pub series: Vec<(String, Vec<f64>)>,
    pub x: String,
    pub y: String,
    /// Not everything is drawn.
    pub cut: bool,
}

impl Data {
    pub fn of(n: &Node) -> Self {
        let labels: Vec<String> = n.list("labels").iter().map(shown).collect();
        let cut = labels.len() > MAX_POINTS || n.list("series").len() > 6;
        Self { labels: labels.into_iter().take(MAX_POINTS).collect(), series: series(n), x: n.text("xLabel"), y: n.text("yLabel"), cut }
    }

    fn value(&self, s: usize, i: usize) -> Option<f64> {
        self.series.get(s)?.1.get(i).copied().filter(|v| v.is_finite())
    }

    /// The numbers as columns: label, cells, numeric.
    pub fn columns(&self) -> Vec<(String, Vec<String>, bool)> {
        let cells = |v: &[f64]| (0..self.labels.len()).map(|i| v.get(i).map_or(String::new(), |v| german(*v, None))).collect();
        std::iter::once((self.x.clone(), self.labels.clone(), false)).chain(self.series.iter().map(|(name, v)| (name.clone(), cells(v), true))).collect()
    }
}

/// Clean steps from `lo` to `hi`, both widened to a step. `None` when the numbers are no range.
fn ticks(lo: f64, hi: f64) -> Option<Vec<f64>> {
    let span = hi - lo;
    if !span.is_finite() || span <= 0.0 {
        return None;
    }
    let raw = span / 4.0;
    let mag = 10f64.powf(raw.log10().floor());
    let step = [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw * 0.999)?;
    let (first, last) = ((lo / step).floor(), (hi / step - 1e-9).ceil());
    if !(first.is_finite() && last.is_finite()) || last - first > 12.0 {
        return None;
    }
    let out: Vec<f64> = (0..=(last - first) as usize).map(|i| (first + i as f64) * step).collect();
    (out.len() >= 2).then_some(out)
}

fn short(s: &str, max: usize) -> String {
    if s.chars().count() <= max { s.to_string() } else { s.chars().take(max.saturating_sub(1)).chain(['…']).collect() }
}

fn width(ui: &Ui, s: &str) -> f32 {
    ui.fonts_mut(|f| f.layout_no_wrap(s.to_string(), FontId::proportional(SMALL), Color32::WHITE).size().x)
}

/// Coloured squares with the names beside them.
fn legend(ui: &mut Ui, t: &Tokens, names: impl Iterator<Item = String>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
        for (i, name) in names.enumerate() {
            let (r, _) = ui.allocate_exact_size(vec2(10.0, 14.0), Sense::hover());
            ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(10.0, 10.0)), CornerRadius::same(3), color(t, i));
            ui.label(egui::RichText::new(short(&name, 40)).size(SMALL).color(t.text2));
            ui.add_space(8.0);
        }
    });
}

/// The frame of a bar or line chart: grid, axis texts, and where a value and a group stand.
struct Plot {
    area: Rect,
    lo: f64,
    hi: f64,
    band: f32,
}

impl Plot {
    fn y(&self, v: f64) -> f32 {
        self.area.bottom() - ((v - self.lo) / (self.hi - self.lo)) as f32 * self.area.height()
    }

    fn x(&self, i: usize) -> f32 {
        self.area.left() + (i as f32 + 0.5) * self.band
    }
}

fn plot(ui: &mut Ui, t: &Tokens, d: &Data, bars: bool) -> Option<(Plot, egui::Response)> {
    let values = d.series.iter().flat_map(|s| s.1.iter().take(d.labels.len())).copied().filter(|v| v.is_finite());
    let (mut lo, mut hi) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| (a.min(v), b.max(v)));
    // Bars grow from zero; a line may start higher when zero would flatten it.
    if bars || lo >= 0.0 && lo < hi * 0.5 {
        (lo, hi) = (lo.min(0.0), hi.max(0.0));
    }
    if lo == hi {
        (lo, hi) = (lo.min(0.0), hi.max(lo.min(0.0) + 1.0));
    }
    let ticks = ticks(lo, hi)?;
    let texts: Vec<String> = ticks.iter().map(|v| german(*v, None)).collect();
    if !d.y.is_empty() {
        ui.add(egui::Label::new(egui::RichText::new(&d.y).size(SMALL).color(t.muted)).wrap());
    }
    let left = texts.iter().map(|s| width(ui, s)).fold(0.0, f32::max) + 8.0;
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 220.0), Sense::hover());
    let area = Rect::from_min_max(rect.min + vec2(left, 18.0), rect.max - vec2(8.0, 22.0));
    if area.width() < 40.0 {
        return None;
    }
    let p = Plot { area, lo: *ticks.first()?, hi: *ticks.last()?, band: area.width() / d.labels.len().max(1) as f32 };
    let painter = ui.painter_at(rect);
    for (v, s) in ticks.iter().zip(&texts) {
        let y = p.y(*v);
        painter.hline(area.x_range(), y, Stroke::new(1.0, if *v == 0.0 { t.border } else { t.row_line }));
        painter.text(pos2(area.left() - 8.0, y), Align2::RIGHT_CENTER, s, FontId::proportional(SMALL), t.muted);
    }
    // As many names as fit side by side.
    let names: Vec<String> = d.labels.iter().map(|l| short(l, 16)).collect();
    let widest = names.iter().map(|s| width(ui, s)).fold(0.0, f32::max) + 8.0;
    let every = (widest / p.band).ceil().max(1.0) as usize;
    for (i, s) in names.iter().enumerate().step_by(every) {
        let half = width(ui, s) / 2.0;
        let x = p.x(i).clamp(rect.left() + half, (rect.right() - half).max(rect.left() + half));
        painter.text(pos2(x, area.bottom() + 6.0), Align2::CENTER_TOP, s, FontId::proportional(SMALL), t.muted);
    }
    if !d.x.is_empty() {
        ui.vertical_centered(|ui| ui.add(egui::Label::new(egui::RichText::new(&d.x).size(SMALL).color(t.muted)).wrap()));
    }
    Some((p, resp))
}

/// The group under the pointer.
fn hovered(p: &Plot, r: &egui::Response, n: usize) -> Option<usize> {
    let at = r.hover_pos().filter(|q| p.area.x_range().contains(q.x))?;
    Some(((at.x - p.area.left()) / p.band) as usize).filter(|i| *i < n)
}

fn tooltip(r: egui::Response, t: &Tokens, d: &Data, i: usize) {
    r.on_hover_ui_at_pointer(|ui| {
        ui.label(crate::theme::medium(d.labels.get(i).map_or("", String::as_str)).size(13.0));
        for (k, (name, _)) in d.series.iter().enumerate() {
            let value = d.value(k, i).map_or("–".into(), |v| german(v, None));
            ui.horizontal(|ui| {
                let (q, _) = ui.allocate_exact_size(vec2(10.0, 10.0), Sense::hover());
                ui.painter().rect_filled(q, CornerRadius::same(3), color(t, k));
                ui.label(format!("{value}  {name}"));
            });
        }
    });
}

fn describe(r: &egui::Response, what: &str, d: &Data) {
    let names: Vec<&str> = d.series.iter().map(|s| s.0.as_str()).collect();
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, format!("{what}: {}", names.join(", "))));
}

/// Side-by-side bars per group. `false`: these numbers make no chart, show the table.
pub(crate) fn bars(ui: &mut Ui, t: &Tokens, d: &Data) -> bool {
    if d.series.len() > 1 {
        legend(ui, t, d.series.iter().map(|s| s.0.clone()));
    }
    let Some((p, resp)) = plot(ui, t, d, true) else { return false };
    describe(&resp, "Säulendiagramm", d);
    let painter = ui.painter_at(resp.rect);
    let hot = hovered(&p, &resp, d.labels.len());
    let k = d.series.len().max(1) as f32;
    let gap = if p.band / k > 6.0 { 2.0 } else { 0.0 };
    let w = ((p.band * 0.8 - gap * (k - 1.0)) / k).clamp(1.0, 24.0);
    let zero = p.y(0.0);
    for i in 0..d.labels.len() {
        let start = p.x(i) - (w * k + gap * (k - 1.0)) / 2.0;
        for s in 0..d.series.len() {
            let Some(v) = d.value(s, i) else { continue };
            let x = start + s as f32 * (w + gap);
            let y = p.y(v);
            let r = CornerRadius::same(4.0f32.min(w / 2.0) as u8);
            let round = if v >= 0.0 { CornerRadius { sw: 0, se: 0, ..r } } else { CornerRadius { nw: 0, ne: 0, ..r } };
            let c = color(t, s);
            let c = if hot.is_some_and(|h| h != i) { c.gamma_multiply(0.55) } else { c };
            painter.rect_filled(Rect::from_min_max(pos2(x, y.min(zero)), pos2(x + w, y.max(zero))), round, c);
            // One series: the value at the end of each bar, where all of them have room.
            let text = german(v, None);
            if d.series.len() == 1 && p.band >= 44.0 && text.chars().count() <= 6 {
                let (at, align) = if v >= 0.0 { (y - 3.0, Align2::CENTER_BOTTOM) } else { (y + 3.0, Align2::CENTER_TOP) };
                painter.text(pos2(x + w / 2.0, at), align, text, FontId::proportional(SMALL), t.text);
            }
        }
    }
    if let Some(i) = hot {
        tooltip(resp, t, d, i);
    }
    true
}

/// One line per series over the groups. `false`: show the table.
pub(crate) fn lines(ui: &mut Ui, t: &Tokens, d: &Data) -> bool {
    if d.series.len() > 1 {
        legend(ui, t, d.series.iter().map(|s| s.0.clone()));
    }
    let Some((p, resp)) = plot(ui, t, d, false) else { return false };
    describe(&resp, "Liniendiagramm", d);
    let painter = ui.painter_at(resp.rect);
    let hot = hovered(&p, &resp, d.labels.len());
    if let Some(i) = hot {
        painter.vline(p.x(i), p.area.y_range(), Stroke::new(1.0, t.border));
    }
    let few = d.labels.len() <= 12;
    for s in 0..d.series.len() {
        let c = color(t, s);
        // A missing value breaks the line.
        let mut run: Vec<Pos2> = Vec::new();
        for i in 0..=d.labels.len() {
            match d.value(s, i).filter(|_| i < d.labels.len()) {
                Some(v) => run.push(pos2(p.x(i), p.y(v))),
                None => {
                    if run.len() > 1 {
                        painter.add(Shape::line(run.clone(), Stroke::new(2.0, c)));
                    }
                    run.clear();
                }
            }
        }
        for i in 0..d.labels.len() {
            let Some(v) = d.value(s, i) else { continue };
            if few || hot == Some(i) {
                let at = pos2(p.x(i), p.y(v));
                painter.circle_filled(at, 6.0, behind(t));
                painter.circle_filled(at, 4.0, c);
            }
        }
    }
    // One series: its last value in words.
    if let ([_], Some(i)) = (d.series.as_slice(), d.labels.len().checked_sub(1))
        && let Some(v) = d.value(0, i)
    {
        let text = german(v, None);
        let half = width(ui, &text) / 2.0;
        let x = p.x(i).min(resp.rect.right() - half);
        painter.text(pos2(x, p.y(v) - 8.0), Align2::CENTER_BOTTOM, text, FontId::proportional(SMALL), t.text);
    }
    if let Some(i) = hot {
        tooltip(resp, t, d, i);
    }
    true
}

/// Shares as a ring, each named with its number and percentage beside it.
pub(crate) fn shares(ui: &mut Ui, t: &Tokens, d: &Data) -> bool {
    let mut parts: Vec<(String, f64)> = d.labels.iter().enumerate().filter_map(|(i, l)| Some((l.clone(), d.value(0, i)?))).filter(|(_, v)| *v > 0.0).collect();
    if parts.len() > 6 {
        let rest = parts.split_off(5).iter().map(|p| p.1).sum();
        parts.push(("Andere".into(), rest));
    }
    let sum: f64 = parts.iter().map(|p| p.1).sum();
    if parts.is_empty() || !sum.is_finite() {
        return false;
    }
    let d_ring = 150.0f32.min(ui.available_width());
    let names = |ui: &mut Ui| {
        for (i, (name, v)) in parts.iter().enumerate() {
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(10.0, 16.0), Sense::hover());
                ui.painter().rect_filled(Rect::from_center_size(r.center(), vec2(10.0, 10.0)), CornerRadius::same(3), color(t, i));
                let share = german(v / sum * 100.0, Some(if v / sum < 0.01 { 1.0 } else { 0.0 }));
                ui.add(egui::Label::new(egui::RichText::new(format!("{name}: {} ({share} %)", german(*v, None))).size(13.0).color(t.text2)).wrap());
            });
        }
    };
    let ring = |ui: &mut Ui| {
        let (rect, resp) = ui.allocate_exact_size(vec2(d_ring, d_ring), Sense::hover());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Kreisdiagramm"));
        let (c, outer, inner) = (rect.center(), d_ring / 2.0, d_ring * 0.3);
        let at = |a: f64, r: f32| c + vec2(a.sin() as f32, -a.cos() as f32) * r;
        let painter = ui.painter_at(rect);
        let mut from = 0.0;
        let mut edges = Vec::new();
        for (i, (_, v)) in parts.iter().enumerate() {
            let to = from + v / sum * std::f64::consts::TAU;
            let n = (((to - from) / 0.05).ceil() as u32).clamp(1, 200);
            let mut mesh = egui::Mesh::default();
            for k in 0..=n {
                let a = from + (to - from) * f64::from(k) / f64::from(n);
                mesh.colored_vertex(at(a, outer), color(t, i));
                mesh.colored_vertex(at(a, inner), color(t, i));
                if k > 0 {
                    let b = k * 2;
                    mesh.add_triangle(b - 2, b - 1, b);
                    mesh.add_triangle(b - 1, b, b + 1);
                }
            }
            painter.add(Shape::mesh(mesh));
            edges.push(from);
            from = to;
        }
        if edges.len() > 1 {
            for a in edges {
                painter.line_segment([at(a, inner - 1.0), at(a, outer + 1.0)], Stroke::new(2.0, behind(t)));
            }
        }
    };
    if ui.available_width() >= 330.0 {
        ui.horizontal(|ui| {
            ring(ui);
            ui.add_space(12.0);
            ui.vertical(names);
        });
    } else {
        ring(ui);
        names(ui);
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn steps_are_clean_and_hostile_ranges_make_none() {
        assert_eq!(ticks(0.0, 97.0), Some(vec![0.0, 25.0, 50.0, 75.0, 100.0]));
        assert_eq!(ticks(-3.0, 5.0), Some(vec![-4.0, -2.0, 0.0, 2.0, 4.0, 6.0]));
        for (lo, hi) in [(f64::MIN, f64::MAX), (0.0, 0.0), (f64::INFINITY, f64::NEG_INFINITY), (1e300, 1e300 + 1.0), (0.0, 5e-324), (f64::NAN, 1.0)] {
            assert!(ticks(lo, hi).is_none_or(|t| t.len() <= 13), "{lo} {hi}");
        }
    }
}
