//! Drawing PDF pages directly (#112): text in the embedded faces of `font.rs`, lines, boxes,
//! circles and paths, laid out in rows that a [`Pager`] puts on A4 pages, and the file around
//! them. Coordinates run from the top left of the page downwards, in points; the writer turns
//! them into PDF's bottom-up space.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use aiscraft_core::{Error, Result};

use super::font::{self, FontId, Run};

pub const PAGE_W: f64 = 595.28;
pub const PAGE_H: f64 = 841.89;
/// More pages than this is not a worksheet.
pub const MAX_PAGES: usize = 300;

pub type Rgb = (f64, f64, f64);

/// A colour from `0xRRGGBB`.
pub const fn rgb(hex: u32) -> Rgb {
    (((hex >> 16) & 0xff) as f64 / 255.0, ((hex >> 8) & 0xff) as f64 / 255.0, (hex & 0xff) as f64 / 255.0)
}

/// How text looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    pub font: FontId,
    pub size: f64,
    pub color: Rgb,
    /// Slanted by 12° (the faces have no italics of their own).
    pub oblique: bool,
    /// Extra room after each character, in points.
    pub tracking: f64,
}

impl Style {
    pub const fn new(font: FontId, size: f64, color: Rgb) -> Style {
        Style { font, size, color, oblique: false, tracking: 0.0 }
    }
    pub const fn oblique(self) -> Style {
        Style { oblique: true, ..self }
    }
    pub const fn sized(self, size: f64) -> Style {
        Style { size, ..self }
    }
    pub const fn colored(self, color: Rgb) -> Style {
        Style { color, ..self }
    }
    pub const fn face(self, font: FontId) -> Style {
        Style { font, ..self }
    }
    /// The width of `text` in points.
    pub fn width(&self, text: &str) -> f64 {
        let runs = font::shape(text, self.font);
        let n: usize = runs.iter().map(|r| r.glyphs.len()).sum();
        runs.iter().map(|r| r.width).sum::<f64>() * self.size + self.tracking * n as f64
    }
}

/// One drawing operation; `y` of text is its baseline.
#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    /// `hidden`: drawn invisibly (render mode 3), so copying finds a sign drawn as lines.
    Text {
        x: f64,
        y: f64,
        style: Style,
        runs: Vec<Run>,
        hidden: bool,
    },
    Line {
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        width: f64,
        color: Rgb,
        dash: Option<f64>,
    },
    Rect {
        x: f64,
        y: f64,
        w: f64,
        h: f64,
        radius: f64,
        fill: Option<Rgb>,
        stroke: Option<(Rgb, f64)>,
    },
    Circle {
        cx: f64,
        cy: f64,
        r: f64,
        fill: Option<Rgb>,
        stroke: Option<(Rgb, f64)>,
    },
    /// An open polyline (or a filled polygon).
    Path {
        points: Vec<(f64, f64)>,
        width: f64,
        color: Rgb,
        fill: bool,
    },
}

impl Op {
    pub fn text(x: f64, y: f64, style: Style, text: &str) -> Op {
        Op::Text { x, y, style, runs: font::shape(text, style.font), hidden: false }
    }

    pub fn line(x0: f64, y0: f64, x1: f64, y1: f64, width: f64, color: Rgb) -> Op {
        Op::Line { x0, y0, x1, y1, width, color, dash: None }
    }

    pub fn shifted(self, dx: f64, dy: f64) -> Op {
        match self {
            Op::Text { x, y, style, runs, hidden } => Op::Text { x: x + dx, y: y + dy, style, runs, hidden },
            Op::Line { x0, y0, x1, y1, width, color, dash } => Op::Line { x0: x0 + dx, y0: y0 + dy, x1: x1 + dx, y1: y1 + dy, width, color, dash },
            Op::Rect { x, y, w, h, radius, fill, stroke } => Op::Rect { x: x + dx, y: y + dy, w, h, radius, fill, stroke },
            Op::Circle { cx, cy, r, fill, stroke } => Op::Circle { cx: cx + dx, cy: cy + dy, r, fill, stroke },
            Op::Path { points, width, color, fill } => Op::Path { points: points.into_iter().map(|(x, y)| (x + dx, y + dy)).collect(), width, color, fill },
        }
    }
}

/// A strip of a page that is never split: its height and what is drawn in it (y from its top).
#[derive(Debug, Clone, Default)]
pub struct Row {
    pub h: f64,
    pub ops: Vec<Op>,
}

impl Row {
    pub fn space(h: f64) -> Row {
        Row { h, ops: Vec::new() }
    }
    pub fn with(h: f64, ops: Vec<Op>) -> Row {
        Row { h, ops }
    }
    /// A row of rows stacked into one (kept together).
    pub fn stack(rows: Vec<Row>) -> Row {
        let mut out = Row::default();
        for r in rows {
            let y = out.h;
            out.ops.extend(r.ops.into_iter().map(|o| o.shifted(0.0, y)));
            out.h += r.h;
        }
        out
    }
    /// Draws `ops` under the row's own content (a background).
    pub fn under(mut self, mut ops: Vec<Op>) -> Row {
        ops.append(&mut self.ops);
        self.ops = ops;
        self
    }
    pub fn shifted_x(mut self, dx: f64) -> Row {
        self.ops = self.ops.into_iter().map(|o| o.shifted(dx, 0.0)).collect();
        self
    }
}

/// Something in a line of text.
#[derive(Debug, Clone)]
pub enum Inline {
    Text(String, Style),
    /// A gap to write in: a line `w` wide, with the answer on it (solution sheet).
    Gap {
        w: f64,
        answer: Option<(String, Style)>,
        line: Rgb,
    },
    /// A laid-out formula (`formula.rs`).
    Formula(Formula),
    Break,
}

/// A formula box: ops relative to its left edge and baseline.
#[derive(Debug, Clone, Default)]
pub struct Formula {
    pub w: f64,
    pub asc: f64,
    pub desc: f64,
    pub ops: Vec<Op>,
}

#[derive(Debug, Clone)]
enum Atom {
    Word(String, Style),
    Gap { w: f64, answer: Option<(String, Style)>, line: Rgb },
    Formula(Formula),
}

impl Atom {
    fn width(&self) -> f64 {
        match self {
            Atom::Word(t, s) => s.width(t),
            Atom::Gap { w, .. } => *w,
            Atom::Formula(f) => f.w,
        }
    }
}

/// Words that stand together (no space between), and the room before them.
struct Group {
    space: f64,
    atoms: Vec<Atom>,
}

impl Group {
    fn width(&self) -> f64 {
        self.atoms.iter().map(Atom::width).sum()
    }
}

/// Lays out `items` in lines at most `width` wide; each line is one row `line_h` high (taller
/// when a formula needs it), the baseline at 72 % of the line, starting at `x`.
pub fn paragraph(items: &[Inline], x: f64, width: f64, line_h: f64) -> Vec<Row> {
    let width = width.max(20.0);
    // Lines of groups.
    let mut lines: Vec<Vec<Group>> = vec![Vec::new()];
    let mut pending_space = 0.0;
    let mut joined = false;
    let push_atom = |lines: &mut Vec<Vec<Group>>, atom: Atom, space: f64, joined: bool| {
        let line = match lines.last_mut() {
            Some(l) => l,
            None => return,
        };
        if joined && let Some(g) = line.last_mut() {
            g.atoms.push(atom);
            return;
        }
        line.push(Group { space, atoms: vec![atom] });
    };
    for item in items {
        match item {
            Inline::Break => {
                lines.push(Vec::new());
                pending_space = 0.0;
                joined = false;
            }
            Inline::Text(text, style) => {
                let space = style.width(" ");
                for (n, part) in text.split('\n').enumerate() {
                    if n > 0 {
                        lines.push(Vec::new());
                        pending_space = 0.0;
                        joined = false;
                    }
                    for (i, piece) in part.split([' ', '\t']).enumerate() {
                        if i > 0 {
                            pending_space = space;
                            joined = false;
                        }
                        if piece.is_empty() {
                            continue;
                        }
                        push_atom(&mut lines, Atom::Word(piece.to_string(), *style), pending_space, joined);
                        joined = true;
                        pending_space = 0.0;
                    }
                }
                if text.ends_with([' ', '\t']) {
                    joined = false;
                    pending_space = space;
                }
            }
            Inline::Gap { w, answer, line } => {
                push_atom(&mut lines, Atom::Gap { w: w.min(width), answer: answer.clone(), line: *line }, pending_space, joined);
                joined = true;
                pending_space = 0.0;
            }
            Inline::Formula(f) => {
                push_atom(&mut lines, Atom::Formula(f.clone()), pending_space, joined);
                joined = true;
                pending_space = 0.0;
            }
        }
    }
    // Break the groups into lines that fit.
    let mut rows = Vec::new();
    for groups in lines {
        let mut line: Vec<(f64, Atom)> = Vec::new();
        let mut cx = 0.0;
        for mut g in groups {
            let gw = g.width();
            let space = if line.is_empty() { 0.0 } else { g.space };
            if !line.is_empty() && cx + space + gw > width {
                rows.push(line_row(std::mem::take(&mut line), x, line_h));
                cx = 0.0;
            }
            if !line.is_empty() {
                cx += g.space;
            }
            if gw > width {
                g.atoms = split_wide(g.atoms, width);
            }
            for a in g.atoms {
                let aw = a.width();
                if !line.is_empty() && cx + aw > width + 0.01 {
                    rows.push(line_row(std::mem::take(&mut line), x, line_h));
                    cx = 0.0;
                }
                line.push((cx, a));
                cx += aw;
            }
        }
        rows.push(line_row(line, x, line_h));
    }
    rows
}

/// Words wider than a line, cut into pieces that fit.
fn split_wide(atoms: Vec<Atom>, width: f64) -> Vec<Atom> {
    let mut out = Vec::new();
    for a in atoms {
        match a {
            Atom::Word(t, s) if s.width(&t) > width => {
                let mut piece = String::new();
                for c in t.chars() {
                    piece.push(c);
                    if s.width(&piece) > width && piece.chars().count() > 1 {
                        piece.pop();
                        out.push(Atom::Word(std::mem::take(&mut piece), s));
                        piece.push(c);
                    }
                }
                if !piece.is_empty() {
                    out.push(Atom::Word(piece, s));
                }
            }
            other => out.push(other),
        }
    }
    out
}

fn line_row(atoms: Vec<(f64, Atom)>, x: f64, line_h: f64) -> Row {
    let base = line_h * 0.72;
    let mut above: f64 = 0.0;
    let mut below: f64 = 0.0;
    for (_, a) in &atoms {
        if let Atom::Formula(f) = a {
            above = above.max(f.asc - base + 1.0);
            below = below.max(f.desc - (line_h - base) + 1.0);
        }
    }
    let baseline = base + above.max(0.0);
    let h = line_h + above.max(0.0) + below.max(0.0);
    let mut ops = Vec::new();
    for (ax, a) in atoms {
        let ax = x + ax;
        match a {
            Atom::Word(t, s) => ops.push(Op::text(ax, baseline, s, &t)),
            Atom::Gap { w, answer, line } => {
                ops.push(Op::line(ax + 1.0, baseline + 2.5, ax + w - 1.0, baseline + 2.5, 0.7, line));
                if let Some((t, s)) = answer {
                    let tw = s.width(&t);
                    ops.push(Op::text(ax + ((w - tw) / 2.0).max(2.0), baseline, s, &t));
                }
            }
            Atom::Formula(f) => ops.extend(f.ops.into_iter().map(|o| o.shifted(ax, baseline))),
        }
    }
    Row { h, ops }
}

/// Puts rows on pages, top to bottom.
pub struct Pager {
    pub pages: Vec<Vec<Op>>,
    pub y: f64,
    top: f64,
    bottom: f64,
}

/// Where a block landed on one page: (page, top, bottom).
pub type Span = (usize, f64, f64);

impl Pager {
    pub fn new(top: f64, bottom: f64) -> Pager {
        Pager { pages: vec![Vec::new()], y: top, top, bottom }
    }

    pub fn remaining(&self) -> f64 {
        self.bottom - self.y
    }

    fn at_top(&self) -> bool {
        self.y <= self.top + 0.01
    }

    pub fn new_page(&mut self) -> Result<()> {
        if self.pages.len() >= MAX_PAGES {
            return Err(Error::invalid(format!("Das Arbeitsblatt hätte mehr als {MAX_PAGES} Seiten")));
        }
        self.pages.push(Vec::new());
        self.y = self.top;
        Ok(())
    }

    fn put(&mut self, row: Row) {
        let y = self.y;
        if let Some(page) = self.pages.last_mut() {
            page.extend(row.ops.into_iter().map(|o| o.shifted(0.0, y)));
        }
        self.y += row.h;
    }

    /// Draws on the current page at absolute coordinates.
    pub fn draw(&mut self, page: usize, ops: Vec<Op>) {
        if let Some(p) = self.pages.get_mut(page) {
            p.extend(ops);
        }
    }

    /// Places a block: on this page if it fits, else on the next page if it fits there, else
    /// row by row across pages, the first `keep` rows never alone at the foot of a page.
    /// Returns where it landed on each page.
    pub fn block(&mut self, rows: Vec<Row>, keep: usize) -> Result<Vec<Span>> {
        let total: f64 = rows.iter().map(|r| r.h).sum();
        let mut spans: Vec<Span> = Vec::new();
        if total > self.remaining() && !self.at_top() && total <= self.bottom - self.top {
            self.new_page()?;
        }
        let heights: Vec<f64> = rows.iter().map(|r| r.h).collect();
        for (i, row) in rows.into_iter().enumerate() {
            let mut need = row.h;
            if i < keep {
                need += heights.get(i + 1..=keep.min(heights.len().saturating_sub(1))).map(|h| h.iter().sum::<f64>()).unwrap_or(0.0);
            }
            if need.min(self.bottom - self.top) > self.remaining() + 0.01 && !self.at_top() {
                self.new_page()?;
            }
            let page = self.pages.len().saturating_sub(1);
            let top = self.y;
            self.put(row);
            match spans.last_mut() {
                Some(s) if s.0 == page => s.2 = self.y,
                _ => spans.push((page, top, self.y)),
            }
        }
        Ok(spans)
    }
}

fn pdf_text_string(text: &str) -> String {
    let mut s = String::from("<FEFF");
    for u in text.chars().take(300).collect::<String>().encode_utf16() {
        let _ = write!(s, "{u:04X}");
    }
    s.push('>');
    s
}

fn color_op(c: Rgb, stroke: bool) -> String {
    format!("{:.3} {:.3} {:.3} {}", c.0, c.1, c.2, if stroke { "RG" } else { "rg" })
}

/// A rounded rectangle path (PDF coordinates, bottom-left corner).
fn rect_path(s: &mut String, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    if r <= 0.01 {
        let _ = writeln!(s, "{x:.2} {y:.2} {w:.2} {h:.2} re");
        return;
    }
    let k = r * 0.5523;
    let (x1, y1) = (x + w, y + h);
    let _ = writeln!(s, "{:.2} {y:.2} m", x + r);
    let _ = writeln!(s, "{:.2} {y:.2} l", x1 - r);
    let _ = writeln!(s, "{:.2} {y:.2} {x1:.2} {:.2} {x1:.2} {:.2} c", x1 - r + k, y + r - k, y + r);
    let _ = writeln!(s, "{x1:.2} {:.2} l", y1 - r);
    let _ = writeln!(s, "{x1:.2} {:.2} {:.2} {y1:.2} {:.2} {y1:.2} c", y1 - r + k, x1 - r + k, x1 - r);
    let _ = writeln!(s, "{:.2} {y1:.2} l", x + r);
    let _ = writeln!(s, "{:.2} {y1:.2} {x:.2} {:.2} {x:.2} {:.2} c", x + r - k, y1 - r + k, y1 - r);
    let _ = writeln!(s, "{x:.2} {:.2} l", y + r);
    let _ = writeln!(s, "{x:.2} {:.2} {:.2} {y:.2} {:.2} {y:.2} c", y + r - k, x + r - k, x + r);
    s.push_str("h\n");
}

fn paint(s: &mut String, fill: Option<Rgb>, stroke: Option<(Rgb, f64)>) {
    if let Some(f) = fill {
        let _ = writeln!(s, "{}", color_op(f, false));
    }
    if let Some((c, w)) = stroke {
        let _ = writeln!(s, "{} {w:.2} w", color_op(c, true));
    }
    s.push_str(match (fill.is_some(), stroke.is_some()) {
        (true, true) => "B\n",
        (true, false) => "f\n",
        (false, true) => "S\n",
        (false, false) => "n\n",
    });
}

/// The content stream of one page; glyphs drawn are noted in `used`.
fn content(ops: &[Op], used: &mut BTreeMap<FontId, BTreeMap<u16, char>>) -> String {
    let mut s = String::new();
    let fy = |y: f64| PAGE_H - y;
    for op in ops {
        match op {
            Op::Text { x, y, style, runs, hidden } => {
                let mut cx = *x;
                let skew = if style.oblique { 0.21 } else { 0.0 };
                for run in runs {
                    if run.glyphs.is_empty() {
                        continue;
                    }
                    let mut hex = String::with_capacity(run.glyphs.len() * 4);
                    let fu = used.entry(run.font).or_default();
                    for (g, c) in &run.glyphs {
                        let _ = write!(hex, "{g:04X}");
                        fu.entry(*g).or_insert(*c);
                    }
                    let _ = writeln!(
                        s,
                        "BT /F{} {:.2} Tf {} {:.2} Tc {} Tr 1 0 {skew} 1 {cx:.2} {:.2} Tm <{hex}> Tj ET",
                        run.font as usize,
                        style.size,
                        color_op(style.color, false),
                        style.tracking,
                        if *hidden { 3 } else { 0 },
                        fy(*y)
                    );
                    cx += run.width * style.size + style.tracking * run.glyphs.len() as f64;
                }
            }
            Op::Line { x0, y0, x1, y1, width, color, dash } => {
                let d = dash.map(|d| format!("[{d:.1} {d:.1}] 0 d ")).unwrap_or_default();
                let _ = writeln!(s, "q {}{} {width:.2} w 1 J {x0:.2} {:.2} m {x1:.2} {:.2} l S Q", d, color_op(*color, true), fy(*y0), fy(*y1));
            }
            Op::Rect { x, y, w, h, radius, fill, stroke } => {
                s.push_str("q\n");
                rect_path(&mut s, *x, fy(y + h), *w, *h, *radius);
                paint(&mut s, *fill, *stroke);
                s.push_str("Q\n");
            }
            Op::Circle { cx, cy, r, fill, stroke } => {
                let k = r * 0.5523;
                let (x, y) = (*cx, fy(*cy));
                s.push_str("q\n");
                let _ = writeln!(s, "{:.2} {y:.2} m", x + r);
                let _ = writeln!(s, "{:.2} {:.2} {:.2} {:.2} {x:.2} {:.2} c", x + r, y + k, x + k, y + r, y + r);
                let _ = writeln!(s, "{:.2} {:.2} {:.2} {:.2} {:.2} {y:.2} c", x - k, y + r, x - r, y + k, x - r);
                let _ = writeln!(s, "{:.2} {:.2} {:.2} {:.2} {x:.2} {:.2} c", x - r, y - k, x - k, y - r, y - r);
                let _ = writeln!(s, "{:.2} {:.2} {:.2} {:.2} {:.2} {y:.2} c", x + k, y - r, x + r, y - k, x + r);
                s.push_str("h\n");
                paint(&mut s, *fill, *stroke);
                s.push_str("Q\n");
            }
            Op::Path { points, width, color, fill } => {
                let Some(((x0, y0), rest)) = points.split_first() else { continue };
                let _ = write!(s, "q {} {} {width:.2} w 1 J 1 j {x0:.2} {:.2} m", color_op(*color, true), color_op(*color, false), fy(*y0));
                for (x, y) in rest {
                    let _ = write!(s, " {x:.2} {:.2} l", fy(*y));
                }
                s.push_str(if *fill { " h f Q\n" } else { " S Q\n" });
            }
        }
    }
    s
}

/// The PDF file of `pages` (each the ops of one page), with `title` in its information.
pub fn write_pdf(title: &str, pages: &[Vec<Op>]) -> Result<Vec<u8>> {
    let mut used: BTreeMap<FontId, BTreeMap<u16, char>> = BTreeMap::new();
    let contents: Vec<String> = pages.iter().map(|p| content(p, &mut used)).collect();
    let mut objects: BTreeMap<usize, Vec<u8>> = BTreeMap::new();
    // 1 catalog, 2 pages, 3 info, 4 font resources, then five objects per font, then a page
    // and its content per page.
    let mut next = 5;
    let mut font_refs = String::new();
    for (font, glyphs) in &used {
        let face = font.face().ok_or_else(|| Error::invalid("Eine Schrift für das PDF fehlt"))?;
        let ids = [next, next + 1, next + 2, next + 3, next + 4];
        next += 5;
        let objs = face.pdf_objects(*font, ids, glyphs).ok_or_else(|| Error::invalid("Eine Schrift ließ sich nicht einbetten"))?;
        objects.extend(objs);
        let _ = write!(font_refs, "/F{} {} 0 R ", *font as usize, ids[0]);
    }
    objects.insert(4, format!("<< {font_refs}>>").into_bytes());
    let mut kids = Vec::new();
    for c in &contents {
        let (page, stream) = (next, next + 1);
        next += 2;
        kids.push(format!("{page} 0 R"));
        objects.insert(
            page,
            format!("<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_W} {PAGE_H}] /Resources << /Font 4 0 R >> /Contents {stream} 0 R >>").into_bytes(),
        );
        let packed = font::deflate(c.as_bytes());
        let mut body = format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", packed.len()).into_bytes();
        body.extend_from_slice(&packed);
        body.extend_from_slice(b"\nendstream");
        objects.insert(stream, body);
    }
    objects.insert(1, b"<< /Type /Catalog /Pages 2 0 R /Lang (de) >>".to_vec());
    objects.insert(2, format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), kids.len()).into_bytes());
    objects.insert(3, format!("<< /Title {} /Producer (AIS.ChatCraft) >>", pdf_text_string(title)).into_bytes());
    let mut out: Vec<u8> = b"%PDF-1.7\n%\xe2\xe3\xcf\xd3\n".to_vec();
    let mut offsets = Vec::with_capacity(objects.len());
    for (n, body) in &objects {
        offsets.push(out.len());
        out.extend_from_slice(format!("{n} 0 obj\n").as_bytes());
        out.extend_from_slice(body);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    let mut tail = format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1);
    for o in &offsets {
        let _ = writeln!(tail, "{o:010} 00000 n ");
    }
    let _ = write!(tail, "trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1);
    out.extend_from_slice(tail.as_bytes());
    Ok(out)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    const S: Style = Style::new(FontId::Regular, 11.0, (0.0, 0.0, 0.0));

    #[test]
    fn paragraphs_wrap_and_keep_gaps_with_their_words() {
        let items = vec![
            Inline::Text("Ein Halb ist ".into(), S),
            Inline::Gap { w: 60.0, answer: None, line: (0.5, 0.5, 0.5) },
            Inline::Text(". Weiter geht es mit einem langen Satz, der umbrechen muss.".into(), S),
        ];
        let rows = paragraph(&items, 10.0, 160.0, 16.0);
        assert!(rows.len() >= 2, "{}", rows.len());
        assert!(rows.iter().all(|r| (r.h - 16.0).abs() < 0.01));
        // The full stop stays right after the gap's line.
        let line_end = rows[0].ops.iter().find_map(|o| if let Op::Line { x1, .. } = o { Some(*x1) } else { None }).unwrap();
        let dot = rows[0].ops.iter().find_map(|o| if let Op::Text { x, runs, .. } = o { (runs[0].glyphs[0].1 == '.').then_some(*x) } else { None }).unwrap();
        assert!((dot - line_end).abs() < 2.0, "{dot} {line_end}");
        // A word wider than the line is cut, never drawn past it.
        let rows = paragraph(&[Inline::Text("Donaudampfschifffahrtsgesellschaftskapitänsmütze".into(), S)], 0.0, 60.0, 14.0);
        assert!(rows.len() > 2);
        assert!(paragraph(&[], 0.0, 100.0, 14.0).len() == 1);
    }

    #[test]
    fn blocks_move_to_the_next_page_or_flow() {
        let mut p = Pager::new(50.0, 800.0);
        p.block(vec![Row::space(700.0)], 0).unwrap();
        // 200 pt do not fit on the rest of the page: the block moves as a whole.
        let spans = p.block(vec![Row::space(100.0), Row::space(100.0)], 1).unwrap();
        assert_eq!(spans, vec![(1, 50.0, 250.0)]);
        // A block taller than a page flows.
        let spans = p.block((0..40).map(|_| Row::space(30.0)).collect(), 1).unwrap();
        assert!(spans.len() >= 2 && spans[0].0 == 1);
        let pdf = write_pdf("Täst", &[vec![Op::text(50.0, 50.0, S, "Grüße")]]).unwrap();
        assert!(pdf.starts_with(b"%PDF-1.7"));
        let text = crate::attach::pdf_text::text(&pdf).unwrap();
        assert!(text.contains("Grüße"), "{text}");
    }
}
