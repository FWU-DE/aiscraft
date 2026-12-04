//! Formulas in printed worksheets (#112): LaTeX math (`$…$`, `\(…\)`, `$$…$$`) read by
//! craft-math into one equation tree and laid out as boxes for the PDF canvas: fractions
//! stacked with a rule, scripts raised and lowered, roots with a drawn radical, grown
//! delimiters, operators with TeX's spacing. The same rules as the app's `ui/src/math.rs`,
//! simplified for paper. Matrices and aligned rows are a grid. Hostile input: the source length,
//! nesting depth and number of pieces are capped; what does not fit is cut, never a panic.

use craft_math::math::{self as m, FracKind, MClass, MScr, MSty, ScriptKind};
use craft_math::{MNode, MRun};

use super::canvas::{Formula, Inline, Op, Style};
use super::font::FontId;

/// Longer formulas print as their source.
pub const MAX_TEX: usize = 4000;
const MAX_ITEMS: usize = 3000;
const MAX_NEST: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Level {
    Text,
    Script,
    ScriptScript,
}

impl Level {
    fn scale(self) -> f64 {
        match self {
            Level::Text => 1.0,
            Level::Script => 0.72,
            Level::ScriptScript => 0.58,
        }
    }
    fn sup(self) -> Level {
        match self {
            Level::Text => Level::Script,
            _ => Level::ScriptScript,
        }
    }
}

struct Lx {
    style: Style,
    budget: usize,
}

struct Atom {
    b: Formula,
    class: MClass,
}

fn put(into: &mut Formula, other: Formula, dx: f64, dy: f64) {
    into.asc = into.asc.max(other.asc - dy);
    into.desc = into.desc.max(other.desc + dy);
    into.w = into.w.max(dx + other.w);
    into.ops.extend(other.ops.into_iter().map(|o| o.shifted(dx, dy)));
}

fn append(into: &mut Formula, other: Formula) {
    let x = into.w;
    put(into, other, x, 0.0);
}

fn space(w: f64) -> Formula {
    Formula { w, ..Default::default() }
}

/// TeX's spacing between atoms, in em.
fn gap(prev: Option<MClass>, cur: MClass) -> f64 {
    use MClass::*;
    let Some(p) = prev else { return 0.0 };
    match (p, cur) {
        (Bin, _) | (_, Bin) => 0.22,
        (Rel, Rel) | (Rel, Close | Punct) | (Open, Rel) => 0.0,
        (Rel, _) | (_, Rel) => 0.28,
        (Punct, _) => 0.17,
        (Op, Ord | Op | Inner) | (Ord | Close, Op) => 0.17,
        _ => 0.0,
    }
}

impl Lx {
    fn size(&self, level: Level) -> f64 {
        self.style.size * level.scale()
    }

    fn take(&mut self) -> bool {
        if self.budget == 0 {
            return false;
        }
        self.budget -= 1;
        true
    }

    fn text(&mut self, s: &str, size: f64, italic: bool) -> Formula {
        if s.is_empty() || !self.take() {
            return Formula::default();
        }
        let style = Style { size, oblique: italic, tracking: 0.0, font: FontId::Regular, ..self.style };
        let tall = s.chars().any(|c| "()[]{}|/\\∫∑∏".contains(c) || !c.is_ascii());
        let desc = if tall || s.chars().any(|c| "gjpqy,;".contains(c)) { 0.24 * size } else { 0.06 * size };
        let asc = if tall { 0.78 * size } else { 0.72 * size };
        let w = style.width(s) + if italic { 0.05 * size } else { 0.0 };
        Formula { w, asc, desc, ops: vec![Op::text(0.0, 0.0, style, s)] }
    }

    fn path(&mut self, f: &mut Formula, points: Vec<(f64, f64)>, width: f64) {
        if self.take() {
            f.ops.push(Op::Path { points, width, color: self.style.color, fill: false });
        }
    }

    fn list(&mut self, nodes: &[MNode], level: Level, depth: usize) -> Formula {
        self.list_after(nodes, level, depth, None)
    }

    fn list_after(&mut self, nodes: &[MNode], level: Level, depth: usize, prev: Option<MClass>) -> Formula {
        let mut atoms: Vec<Atom> = Vec::new();
        for n in nodes {
            if self.budget == 0 {
                break;
            }
            self.node(n, level, depth + 1, &mut atoms);
        }
        let s = self.size(level);
        let mut out = Formula { asc: 0.72 * s, desc: 0.06 * s, ..Default::default() };
        let mut last = prev;
        for a in atoms {
            let mut class = a.class;
            if class == MClass::Bin && matches!(last, None | Some(MClass::Bin | MClass::Rel | MClass::Open | MClass::Punct | MClass::Op)) {
                class = MClass::Ord;
            }
            if level == Level::Text {
                out.w += s * gap(last, class);
            }
            append(&mut out, a.b);
            last = Some(class);
        }
        out
    }

    fn upright(&mut self, nodes: &[MNode], level: Level, depth: usize) -> Formula {
        let plain: Vec<MNode> = nodes
            .iter()
            .map(|n| match n {
                MNode::Run(r) if r.sty.is_none() => MNode::Run(MRun { sty: Some(MSty::Plain), ..r.clone() }),
                other => other.clone(),
            })
            .collect();
        self.list(&plain, level, depth)
    }

    fn node(&mut self, n: &MNode, level: Level, depth: usize, out: &mut Vec<Atom>) {
        let s = self.size(level);
        if depth > MAX_NEST {
            let b = self.text("…", s, false);
            out.push(Atom { b, class: MClass::Ord });
            return;
        }
        let ord = |b| Atom { b, class: MClass::Ord };
        match n {
            MNode::Run(r) => self.run(r, level, out),
            MNode::Frac { kind, num, den } => {
                let b = self.frac(*kind, num, den, level, depth);
                out.push(Atom { b, class: MClass::Inner });
            }
            MNode::Script { kind, base, sub, sup } => {
                let b = self.script(*kind, base, sub, sup, level, depth);
                let class = match base.as_slice() {
                    [MNode::Run(r)] if r.text.chars().count() == 1 => r.text.chars().next().map(m::math_class).unwrap_or(MClass::Ord),
                    _ => MClass::Ord,
                };
                out.push(Atom { b, class });
            }
            MNode::Rad { deg, deg_hide, e } => {
                let b = self.rad(if *deg_hide { &[] } else { deg }, e, level, depth);
                out.push(ord(b));
            }
            MNode::Nary { chr, sub_hide, sup_hide, sub, sup, e, .. } => {
                let mut b = self.text(&chr.to_string(), s * 1.25, false);
                let w = b.w;
                if !*sup_hide && !sup.is_empty() {
                    let sb = self.list(sup, level.sup(), depth);
                    put(&mut b, sb, w + 0.05 * s, -0.75 * s);
                }
                if !*sub_hide && !sub.is_empty() {
                    let sb = self.list(sub, level.sup(), depth);
                    put(&mut b, sb, w - if m::is_integral(*chr) { 0.15 * s } else { 0.0 }, 0.3 * s);
                }
                out.push(Atom { b, class: MClass::Op });
                if !e.is_empty() {
                    let eb = self.list_after(e, level, depth, Some(MClass::Op));
                    out.push(Atom { b: eb, class: MClass::Inner });
                }
            }
            MNode::Delim { beg, end, sep, elems, .. } => {
                let b = self.delim(*beg, *end, *sep, elems, level, depth);
                out.push(Atom { b, class: MClass::Inner });
            }
            MNode::Func { name, e } => {
                let mut b = self.upright(name, level, depth);
                b.w += s * 0.17;
                let eb = self.list(e, level, depth);
                append(&mut b, eb);
                out.push(Atom { b, class: MClass::Op });
            }
            MNode::Lim { upper, e, lim } => {
                let mut b = self.upright(e, level, depth);
                let lb = self.list(lim, level.sup(), depth);
                let x = ((b.w - lb.w) / 2.0).max(0.0);
                let dy = if *upper { -b.asc - lb.desc - 0.1 * s } else { b.desc + lb.asc + 0.1 * s };
                if lb.w > b.w {
                    b.ops = b.ops.into_iter().map(|o| o.shifted((lb.w - b.w) / 2.0, 0.0)).collect();
                }
                put(&mut b, lb, x, dy);
                out.push(Atom { b, class: MClass::Op });
            }
            MNode::Acc { chr, e } => {
                let mut b = self.list(e, level, depth);
                let top = -b.asc - 0.08 * s;
                let w = b.w;
                let t = (0.05 * s).max(0.5);
                match chr {
                    '\u{20d7}' | '→' => {
                        let y = top - 0.08 * s;
                        self.path(&mut b, vec![(0.05 * s, y), (w, y)], t);
                        self.path(&mut b, vec![(w - 0.18 * s, y - 0.1 * s), (w, y), (w - 0.18 * s, y + 0.1 * s)], t);
                        b.asc += 0.25 * s;
                    }
                    '\u{305}' | '\u{304}' | '¯' => {
                        self.path(&mut b, vec![(0.0, top), (w, top)], t);
                        b.asc += 0.15 * s;
                    }
                    c => {
                        let shown = match c {
                            '\u{302}' => '^',
                            '\u{303}' => '~',
                            '\u{307}' => '·',
                            '\u{308}' => '¨',
                            c => *c,
                        };
                        let ab = self.text(&shown.to_string(), s * 0.8, false);
                        let x = ((w - ab.w) / 2.0).max(0.0);
                        put(&mut b, ab, x, top + 0.45 * s);
                    }
                }
                out.push(ord(b));
            }
            MNode::Bar { top, e } => {
                let mut b = self.list(e, level, depth);
                let t = (0.05 * s).max(0.5);
                let y = if *top { -b.asc - 0.12 * s } else { b.desc + 0.12 * s };
                let w = b.w;
                self.path(&mut b, vec![(0.0, y), (w, y)], t);
                if *top {
                    b.asc += 0.15 * s;
                } else {
                    b.desc += 0.15 * s;
                }
                out.push(ord(b));
            }
            MNode::BorderBox { e, .. } | MNode::Boxed { e } => {
                let inner = self.list(e, level, depth);
                let pad = 0.18 * s;
                let mut b = Formula::default();
                put(&mut b, inner, pad, 0.0);
                b.w += pad;
                b.asc += pad;
                b.desc += pad;
                if matches!(n, MNode::BorderBox { .. }) && self.take() {
                    b.ops.push(Op::Rect {
                        x: 0.0,
                        y: -b.asc,
                        w: b.w,
                        h: b.asc + b.desc,
                        radius: 0.0,
                        fill: None,
                        stroke: Some((self.style.color, (0.05 * s).max(0.5))),
                    });
                }
                out.push(ord(b));
            }
            MNode::GroupChr { top, e, .. } => {
                let mut b = self.list(e, level, depth);
                let t = (0.05 * s).max(0.5);
                let w = b.w;
                let y = if *top { -b.asc - 0.1 * s } else { b.desc + 0.1 * s };
                let tip = if *top { y - 0.12 * s } else { y + 0.12 * s };
                self.path(&mut b, vec![(0.0, tip), (0.0, y), (w, y), (w, tip)], t);
                if *top {
                    b.asc += 0.25 * s;
                } else {
                    b.desc += 0.25 * s;
                }
                out.push(Atom { b, class: MClass::Op });
            }
            MNode::EqArr { rows } => {
                let grid: Vec<Vec<Vec<MNode>>> = rows.iter().map(|r| split_columns(r)).collect();
                let b = self.grid(&grid, level, depth);
                out.push(ord(b));
            }
            MNode::Matrix { rows, .. } => {
                let b = self.grid(rows, level, depth);
                out.push(ord(b));
            }
            MNode::Phant { show, zero_wid, zero_asc, zero_desc, e } => {
                let mut b = self.list(e, level, depth);
                if !*show {
                    b.ops.clear();
                }
                if *zero_wid {
                    b.w = 0.0;
                }
                if *zero_asc {
                    b.asc = 0.0;
                }
                if *zero_desc {
                    b.desc = 0.0;
                }
                out.push(ord(b));
            }
        }
    }

    fn run(&mut self, r: &MRun, level: Level, out: &mut Vec<Atom>) {
        let s = self.size(level) * r.size.map(|p| (f64::from(p) / 11.0).clamp(0.5, 2.0)).unwrap_or(1.0);
        if r.nor {
            let b = self.text(&r.text, s, false);
            out.push(Atom { b, class: MClass::Ord });
            return;
        }
        let italic_style = matches!(r.sty, Some(MSty::Italic | MSty::BoldItalic));
        let plain_style = matches!(r.sty, Some(MSty::Plain | MSty::Bold));
        let mut word = String::new();
        let mut word_italic = false;
        for c in r.text.chars().take(2000) {
            let spacing = match c {
                ' ' => Some(0.0),
                '\u{2009}' | '\u{2006}' | '\u{202f}' => Some(0.17),
                '\u{2005}' | '\u{205f}' => Some(0.22),
                '\u{2004}' | '\u{a0}' => Some(0.28),
                '\u{2002}' => Some(0.5),
                '\u{2003}' => Some(1.0),
                '\u{2001}' => Some(2.0),
                _ => None,
            };
            if let Some(em) = spacing {
                if em > 0.0 {
                    let b = self.text(&word, s, word_italic);
                    word.clear();
                    out.push(Atom { b, class: MClass::Ord });
                    out.push(Atom { b: space(em * s), class: MClass::Ord });
                }
                continue;
            }
            let class = m::math_class(c);
            if class != MClass::Ord {
                let b = self.text(&word, s, word_italic);
                word.clear();
                out.push(Atom { b, class: MClass::Ord });
                let shown = match c {
                    '-' => '−',
                    '*' => '∗',
                    c => c,
                };
                let b = self.text(&shown.to_string(), if m::is_nary_char(c) { s * 1.1 } else { s }, false);
                out.push(Atom { b, class });
                continue;
            }
            // Math alphabets (ℝ, 𝒜 …) only where a face has the letter; else the plain letter.
            let c = if r.scr == MScr::DoubleStruck {
                let mapped = m::math_alnum(c, false, false, r.scr);
                if FontId::ALL.iter().any(|f| f.face().is_some_and(|face| face.glyph(mapped).is_some())) { mapped } else { c }
            } else {
                c
            };
            let italic = if italic_style {
                true
            } else if plain_style || r.scr != MScr::Roman {
                false
            } else {
                c.is_ascii_alphabetic() || ('α'..='ω').contains(&c)
            };
            if italic != word_italic && !word.is_empty() {
                let b = self.text(&word, s, word_italic);
                word.clear();
                out.push(Atom { b, class: MClass::Ord });
            }
            word_italic = italic;
            word.push(c);
        }
        if !word.is_empty() {
            let b = self.text(&word, s, word_italic);
            out.push(Atom { b, class: MClass::Ord });
        }
    }

    fn frac(&mut self, kind: FracKind, num: &[MNode], den: &[MNode], level: Level, depth: usize) -> Formula {
        let s = self.size(level);
        if matches!(kind, FracKind::Linear | FracKind::Skewed) {
            let mut b = self.list(num, level, depth);
            let slash = self.text("/", s, false);
            append(&mut b, slash);
            let d = self.list(den, level, depth);
            append(&mut b, d);
            return b;
        }
        // On paper a fraction in running text stays readable: numerator and denominator at 85 %.
        let inner = if level == Level::Text { Level::Text } else { Level::ScriptScript };
        let saved = self.style.size;
        if level == Level::Text {
            self.style.size = saved * 0.92;
        }
        let n = self.list(num, inner, depth);
        let d = self.list(den, inner, depth);
        self.style.size = saved;
        let axis = 0.27 * s;
        let t = (0.05 * s).max(0.6);
        let g = 0.14 * s;
        let pad = 0.1 * s;
        let w = n.w.max(d.w) + pad * 2.0;
        let mut b = Formula { w, ..Default::default() };
        let (nw, dw) = (n.w, d.w);
        let ny = -axis - g - n.desc;
        let dy = -axis + g + d.asc;
        put(&mut b, n, (w - nw) / 2.0, ny);
        put(&mut b, d, (w - dw) / 2.0, dy);
        if kind == FracKind::Bar {
            self.path(&mut b, vec![(pad * 0.5, -axis), (w - pad * 0.5, -axis)], t);
        }
        b.w = w + 0.08 * s;
        b
    }

    fn script(&mut self, kind: ScriptKind, base: &[MNode], sub: &[MNode], sup: &[MNode], level: Level, depth: usize) -> Formula {
        let s = self.size(level);
        let small = level.sup();
        let sub_b = (!sub.is_empty()).then(|| self.list(sub, small, depth));
        let sup_b = (!sup.is_empty()).then(|| self.list(sup, small, depth));
        let mut b = Formula::default();
        let mut x = 0.0;
        if kind == ScriptKind::Pre {
            let w = sub_b.as_ref().map(|f| f.w).unwrap_or(0.0).max(sup_b.as_ref().map(|f| f.w).unwrap_or(0.0));
            if let Some(f) = sup_b.clone() {
                put(&mut b, f, 0.0, -0.42 * s);
            }
            if let Some(f) = sub_b.clone() {
                put(&mut b, f, 0.0, 0.22 * s);
            }
            x = w + 0.05 * s;
        }
        let base_b = self.list(base, level, depth);
        let base_asc = base_b.asc;
        let bw = base_b.w;
        put(&mut b, base_b, x, 0.0);
        if kind != ScriptKind::Pre {
            let after = x + bw + 0.03 * s;
            if let Some(f) = sup_b {
                let up = (base_asc - 0.32 * s).max(0.38 * s);
                put(&mut b, f, after, -up);
            }
            if let Some(f) = sub_b {
                put(&mut b, f, after, 0.22 * s);
            }
        }
        b
    }

    fn rad(&mut self, deg: &[MNode], e: &[MNode], level: Level, depth: usize) -> Formula {
        let s = self.size(level);
        let inner = self.list(e, level, depth);
        let t = (0.05 * s).max(0.6);
        let mut b = Formula::default();
        let mut x = 0.0;
        if !deg.is_empty() {
            let d = self.list(deg, Level::ScriptScript, depth);
            x = (d.w - 0.25 * s).max(0.0);
            put(&mut b, d, 0.0, -0.45 * s);
        }
        let top = -inner.asc - 0.14 * s;
        let bottom = inner.desc;
        let mid = 0.05 * s - 0.25 * s;
        let iw = inner.w;
        let left = x + 0.55 * s;
        // The sign is drawn as lines; an invisible √ keeps it in copied text.
        if self.take() {
            let style = Style { size: s, oblique: false, tracking: 0.0, font: FontId::Regular, ..self.style };
            b.ops.push(Op::Text { x, y: 0.0, style, runs: super::font::shape("√", FontId::Regular), hidden: true });
        }
        put(&mut b, inner, left + 0.08 * s, 0.0);
        self.path(&mut b, vec![(x, mid + 0.04 * s), (x + 0.15 * s, mid - 0.02 * s), (x + 0.3 * s, bottom), (left, top), (left + iw + 0.14 * s, top)], t);
        b.asc = b.asc.max(-top + t);
        b.w = left + iw + 0.2 * s;
        b
    }

    fn delim(&mut self, beg: Option<char>, end: Option<char>, sep: Option<char>, elems: &[Vec<MNode>], level: Level, depth: usize) -> Formula {
        let s = self.size(level);
        let mut inner = Formula { asc: 0.72 * s, desc: 0.06 * s, ..Default::default() };
        for (i, e) in elems.iter().enumerate() {
            if i > 0 {
                let c = sep.unwrap_or('|');
                let sb = self.text(&c.to_string(), s, false);
                append(&mut inner, sb);
                inner.w += 0.1 * s;
            }
            let eb = self.list(e, level, depth);
            append(&mut inner, eb);
        }
        let tall = inner.asc + inner.desc > 1.15 * s;
        let mut b = Formula::default();
        let (top, bottom) = (-inner.asc, inner.desc);
        if let Some(c) = beg {
            let d = self.delimiter(c, tall, top, bottom, s);
            append(&mut b, d);
        }
        b.w += 0.04 * s;
        append(&mut b, inner);
        b.w += 0.04 * s;
        if let Some(c) = end {
            let d = self.delimiter(c, tall, top, bottom, s);
            append(&mut b, d);
        }
        b
    }

    /// A delimiter: the character for one line, a drawn shape when the content is taller.
    fn delimiter(&mut self, c: char, tall: bool, top: f64, bottom: f64, s: f64) -> Formula {
        if !tall {
            return self.text(&c.to_string(), s, false);
        }
        let t = (0.05 * s).max(0.6);
        let w = 0.38 * s;
        let mut b = Formula { w, asc: -top + 0.05 * s, desc: bottom + 0.05 * s, ..Default::default() };
        let (y0, y1) = (top, bottom);
        let ym = (y0 + y1) / 2.0;
        let pts: Vec<(f64, f64)> = match c {
            '(' => (0..=16).map(|i| f64::from(i) / 16.0).map(|k| (w * 0.8 - w * 0.5 * (std::f64::consts::PI * k).sin(), y0 + (y1 - y0) * k)).collect(),
            ')' => (0..=16).map(|i| f64::from(i) / 16.0).map(|k| (w * 0.2 + w * 0.5 * (std::f64::consts::PI * k).sin(), y0 + (y1 - y0) * k)).collect(),
            '[' => vec![(w * 0.7, y0), (w * 0.25, y0), (w * 0.25, y1), (w * 0.7, y1)],
            ']' => vec![(w * 0.3, y0), (w * 0.75, y0), (w * 0.75, y1), (w * 0.3, y1)],
            '{' => vec![
                (w * 0.75, y0),
                (w * 0.45, y0 + 0.1 * s),
                (w * 0.45, ym - 0.1 * s),
                (w * 0.15, ym),
                (w * 0.45, ym + 0.1 * s),
                (w * 0.45, y1 - 0.1 * s),
                (w * 0.75, y1),
            ],
            '}' => vec![
                (w * 0.25, y0),
                (w * 0.55, y0 + 0.1 * s),
                (w * 0.55, ym - 0.1 * s),
                (w * 0.85, ym),
                (w * 0.55, ym + 0.1 * s),
                (w * 0.55, y1 - 0.1 * s),
                (w * 0.25, y1),
            ],
            '|' | '‖' | '∣' => vec![(w * 0.5, y0), (w * 0.5, y1)],
            _ => return self.text(&c.to_string(), s, false),
        };
        self.path(&mut b, pts, t);
        b
    }

    fn grid(&mut self, rows: &[Vec<Vec<MNode>>], level: Level, depth: usize) -> Formula {
        let s = self.size(level);
        let cells: Vec<Vec<Formula>> = rows.iter().take(40).map(|r| r.iter().take(20).map(|c| self.list(c, level, depth)).collect()).collect();
        let cols = cells.iter().map(Vec::len).max().unwrap_or(0);
        let widths: Vec<f64> = (0..cols).map(|c| cells.iter().filter_map(|r| r.get(c)).map(|f| f.w).fold(0.0, f64::max)).collect();
        let heights: Vec<(f64, f64)> =
            cells.iter().map(|r| (r.iter().map(|f| f.asc).fold(0.72 * s, f64::max), r.iter().map(|f| f.desc).fold(0.06 * s, f64::max))).collect();
        let total: f64 = heights.iter().map(|(a, d)| a + d + 0.3 * s).sum::<f64>() - 0.3 * s;
        let mut b = Formula::default();
        let mut y = -total / 2.0 - 0.27 * s;
        for (r, row) in cells.into_iter().enumerate() {
            let (a, d) = heights.get(r).copied().unwrap_or((0.72 * s, 0.06 * s));
            y += a;
            let mut x = 0.0;
            for (c, cell) in row.into_iter().enumerate() {
                let cw = widths.get(c).copied().unwrap_or(0.0);
                let fw = cell.w;
                put(&mut b, cell, x + (cw - fw) / 2.0, y);
                x += cw + 0.8 * s;
            }
            y += d + 0.3 * s;
        }
        b
    }
}

/// Splits an aligned row at its `&` signs.
fn split_columns(row: &[MNode]) -> Vec<Vec<MNode>> {
    let mut cols: Vec<Vec<MNode>> = vec![Vec::new()];
    for n in row {
        match n {
            MNode::Run(r) if r.text.contains('&') && !r.nor => {
                for (i, piece) in r.text.split('&').enumerate() {
                    if i > 0 {
                        cols.push(Vec::new());
                    }
                    if !piece.is_empty()
                        && let Some(c) = cols.last_mut()
                    {
                        c.push(MNode::Run(MRun { text: piece.to_string(), ..r.clone() }));
                    }
                }
            }
            other => {
                if let Some(c) = cols.last_mut() {
                    c.push(other.clone());
                }
            }
        }
    }
    cols
}

/// A formula in `style` (size and colour); `None` for empty or overlong sources.
pub fn layout(tex: &str, style: Style) -> Option<Formula> {
    if tex.trim().is_empty() || tex.len() > MAX_TEX {
        return None;
    }
    let tree = craft_math::math_latex::parse_latex(tex);
    let mut lx = Lx { style: Style { oblique: false, tracking: 0.0, ..style }, budget: MAX_ITEMS };
    let mut f = lx.list(&tree, Level::Text, 0);
    f.w += 0.05 * style.size;
    Some(f)
}

/// The formulas in `s` as byte ranges: (whole span, the TeX inside). `$…$` needs no space
/// inside its edges and no digit after it (so prices stay text), `\(…\)` and `$$…$$` always count.
pub fn spans(s: &str) -> Vec<((usize, usize), (usize, usize))> {
    let b = s.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&c) = b.get(i) {
        if out.len() >= 500 {
            break;
        }
        match c {
            b'\\' if b.get(i + 1) == Some(&b'(') => {
                let from = i + 2;
                match s.get(from..).and_then(|r| r.find("\\)")) {
                    Some(k) if k > 0 && k <= MAX_TEX => {
                        out.push(((i, from + k + 2), (from, from + k)));
                        i = from + k + 2;
                    }
                    _ => i += 2,
                }
            }
            b'\\' => i += 2,
            b'$' if b.get(i + 1) == Some(&b'$') => {
                let from = i + 2;
                match s.get(from..).and_then(|r| r.find("$$")) {
                    Some(k) if k > 0 && k <= MAX_TEX => {
                        out.push(((i, from + k + 2), (from, from + k)));
                        i = from + k + 2;
                    }
                    _ => i += 2,
                }
            }
            b'$' => {
                let next = b.get(i + 1).copied();
                if next.is_none_or(|n| n.is_ascii_whitespace()) {
                    i += 1;
                    continue;
                }
                let mut j = i + 1;
                let mut found = None;
                while let Some(&d) = b.get(j) {
                    if j - i > MAX_TEX || d == b'\n' {
                        break;
                    }
                    if d == b'\\' {
                        j += 2;
                        continue;
                    }
                    if d == b'$' {
                        let before = b.get(j - 1).copied().unwrap_or(b' ');
                        let after = b.get(j + 1).copied();
                        if !before.is_ascii_whitespace() && !after.is_some_and(|a| a.is_ascii_digit()) {
                            found = Some(j);
                        }
                        break;
                    }
                    j += 1;
                }
                match found {
                    Some(j) => {
                        out.push(((i, j + 1), (i + 1, j)));
                        i = j + 1;
                    }
                    None => i += 1,
                }
            }
            _ => i += 1,
        }
    }
    out
}

/// Text with its formulas laid out, for a paragraph.
pub fn inline(text: &str, style: Style) -> Vec<Inline> {
    let mut out = Vec::new();
    let mut last = 0;
    for ((start, end), (a, b)) in spans(text) {
        let tex = text.get(a..b).unwrap_or("");
        let Some(f) = layout(tex, style) else { continue };
        if start > last {
            out.push(Inline::Text(text.get(last..start).unwrap_or("").to_string(), style));
        }
        out.push(Inline::Formula(f));
        last = end;
    }
    if last < text.len() {
        out.push(Inline::Text(text.get(last..).unwrap_or("").to_string(), style));
    }
    out
}

/// Text with formulas as plain Unicode (for places that measure words only, like word banks).
pub fn plain(text: &str) -> String {
    let mut out = String::new();
    let mut last = 0;
    for ((start, end), (a, b)) in spans(text) {
        out.push_str(text.get(last..start).unwrap_or(""));
        let tex = text.get(a..b).unwrap_or("");
        out.push_str(&craft_math::math::to_linear(&craft_math::math_latex::parse_latex(tex)));
        last = end;
    }
    out.push_str(text.get(last..).unwrap_or(""));
    out
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    const S: Style = Style::new(FontId::Regular, 11.0, (0.0, 0.0, 0.0));

    #[test]
    fn school_formulas_lay_out() {
        let x = layout("x", S).unwrap();
        let q = layout(r"x = \frac{-b \pm \sqrt{b^2-4ac}}{2a}", S).unwrap();
        assert!(q.w > x.w * 5.0);
        assert!(q.asc + q.desc > (x.asc + x.desc) * 1.8, "a fraction is taller than a letter");
        for tex in [
            r"\int_0^1 x^2\,dx",
            r"\lim_{x\to 0} \frac{\sin x}{x} = 1",
            r"\begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
            r"\sum_{i=1}^{n} i",
            r"\vec{v} + \overline{AB} + \hat{x}",
            r"\left( \frac{a}{b} \right)^2 \cdot \sqrt[3]{8} \neq \mathbb{R}",
        ] {
            let f = layout(tex, S).unwrap();
            assert!(f.w > 10.0 && (f.asc + f.desc).is_finite() && !f.ops.is_empty(), "{tex}");
        }
    }

    #[test]
    fn hostile_formulas_are_cut_and_prices_stay_text() {
        assert!(layout("", S).is_none());
        assert!(layout(&"x".repeat(MAX_TEX + 1), S).is_none());
        let deep = format!("{}x{}", r"\frac{".repeat(200), "}{2}".repeat(200));
        assert!(layout(&deep, S).is_some());
        let wide = layout(&"x+".repeat(1900), S).unwrap();
        assert!(wide.ops.len() <= MAX_ITEMS);
        for tex in [r"\frac", r"^^^", r"\sqrt", r"\left(", r"\begin{matrix}", "}}}{{{", r"\\\\&&&", r"\unknown{x}", "$", r"\text{"] {
            let _ = layout(tex, S);
        }
        assert_eq!(spans("Es gilt $a^2 + b^2 = c^2$ und \\(x\\).").len(), 2);
        assert!(spans("Das kostet 5 $ und 10 $.").is_empty());
        assert!(spans("Preis: $5$10").is_empty());
        assert_eq!(inline("Ein $\\frac{1}{2}$ Kuchen", S).len(), 3);
        assert_eq!(plain("Es ist $x^2$."), "Es ist x^2.");
    }
}
