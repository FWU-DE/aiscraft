//! The printed worksheet (#112), drawn directly as PDF: a header with title, subject and fields
//! for name, class and date; numbered tasks with a side bar and a points field; real check
//! boxes and circles, writing lines spaced for the grade, cloze gaps as long as the word, word
//! boxes, dots to connect for matching, tables with borders, numbered boxes for ordering;
//! formulas through craft-math; total and grade at the end; page numbers and the AI note in
//! the footer. The solution sheet has the same layout with the solutions in colour, slanted,
//! in the fields. Text is Barlow (the font of AIS.chat) with Noto fallbacks, embedded, so
//! umlauts and special characters print and copy (`office/font.rs`).
//!
//! A task never breaks across a page unless it is taller than a page. Every text of the
//! worksheet goes into the PDF; nothing of a task is left out (images print as their name:
//! the attachment's bytes are not read here).

use aiscraft_core::Result;
use aiscraft_core::worksheet::{ClozePart, Task, TaskBody, Worksheet, category_items, cloze_parts, cloze_word_bank, display_order, number_text};

use super::print::Variant;
use crate::ai_label::Note;
use crate::office::canvas::{self, Inline, Op, PAGE_H, PAGE_W, Pager, Rgb, Row, Style, rgb};
use crate::office::font::FontId;
use crate::office::formula;

const LEFT: f64 = 48.0;
const WIDTH: f64 = PAGE_W - 2.0 * LEFT;
const TOP: f64 = 46.0;
const BOTTOM: f64 = PAGE_H - 62.0;
/// Task bodies start this far right of the margin (the number badge and the side bar).
const GUTTER: f64 = 34.0;
const BODY_X: f64 = LEFT + GUTTER;
const BODY_W: f64 = WIDTH - GUTTER;
const POINTS_W: f64 = 70.0;

const INK: Rgb = rgb(0x0D1B2A);
const TEXT2: Rgb = rgb(0x33445A);
const MUTED: Rgb = rgb(0x5E6D80);
const ACCENT: Rgb = rgb(0x107FAD);
const NIGHT: Rgb = rgb(0x0C2E4E);
const TINT: Rgb = rgb(0xEEF6FB);
const TINT_LINE: Rgb = rgb(0xCDE5F2);
const RULE: Rgb = rgb(0xC3CDD8);
const WRITE: Rgb = rgb(0x95A3B3);
const WHITE: Rgb = rgb(0xFFFFFF);
/// Solutions: the dark coral of the app's palette.
const SOL: Rgb = rgb(0xB23C17);
const SOL_TINT: Rgb = rgb(0xFDF1EC);

const BODY: Style = Style::new(FontId::Regular, 11.0, INK);
const PROMPT: Style = Style::new(FontId::SemiBold, 11.5, INK);
const SMALL: Style = Style::new(FontId::Regular, 9.0, MUTED);
const LABEL: Style = Style { font: FontId::SemiBold, size: 7.5, color: ACCENT, oblique: false, tracking: 0.9 };
const ANSWER: Style = Style { font: FontId::SemiBold, size: 11.0, color: SOL, oblique: true, tracking: 0.0 };
const LINE_H: f64 = 16.0;

struct Sheet<'a> {
    ws: &'a Worksheet,
    sol: bool,
    /// Room between writing lines, by grade.
    write_gap: f64,
}

/// Writing lines: wider for the youngest.
fn write_gap(grade: &str) -> f64 {
    let n: Option<u32> = grade.split(|c: char| !c.is_ascii_digit()).find(|s| !s.is_empty()).and_then(|s| s.parse().ok());
    match n {
        Some(1..=2) => 32.0,
        Some(3..=4) => 27.0,
        Some(5..=7) => 24.0,
        Some(_) => 22.0,
        None => 24.0,
    }
}

/// `text` cut to `width` with an ellipsis.
fn fit(text: &str, style: Style, width: f64) -> String {
    if style.width(text) <= width {
        return text.to_string();
    }
    let mut s: String = text.chars().take(400).collect();
    while !s.is_empty() && style.width(&format!("{s}…")) > width {
        s.pop();
    }
    format!("{}…", s.trim_end())
}

/// A paragraph of plain text with formulas.
fn para(text: &str, style: Style, x: f64, w: f64, line_h: f64) -> Vec<Row> {
    canvas::paragraph(&formula::inline(text, style), x, w, line_h)
}

fn single_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Sheet<'_> {
    fn header(&self) -> Vec<Row> {
        let ws = self.ws;
        let mut rows = Vec::new();
        // Seam (#112): a school logo would go top right of this first row.
        let mut label: Vec<String> = vec![if self.sol { "Lösungsblatt".into() } else { "Arbeitsblatt".into() }];
        if !ws.subject.trim().is_empty() {
            label.push(single_line(&ws.subject));
        }
        if !ws.grade.trim().is_empty() {
            let g = single_line(&ws.grade);
            label.push(if g.to_lowercase().contains("klasse") { g } else { format!("Klasse {g}") });
        }
        let label = fit(&label.join("  ·  ").to_uppercase(), LABEL, WIDTH);
        let label_style = if self.sol { LABEL.colored(SOL) } else { LABEL };
        rows.push(Row::with(16.0, vec![Op::text(LEFT, 10.0, label_style, &label)]));
        let title_style = Style::new(FontId::Bold, 22.0, NIGHT);
        let title = if ws.title.trim().is_empty() { "Arbeitsblatt".to_string() } else { ws.title.trim().to_string() };
        let mut title_rows = para(&title, title_style, LEFT, WIDTH, 26.0);
        if let Some(last) = title_rows.last_mut() {
            last.h += 4.0;
        }
        rows.push(Row::stack(title_rows));
        rows.push(Row::with(
            12.0,
            vec![Op::Line { x0: LEFT, y0: 2.0, x1: LEFT + 44.0, y1: 2.0, width: 2.4, color: if self.sol { SOL } else { ACCENT }, dash: None }],
        ));
        if self.sol {
            let text = "Lösungen für die Lehrkraft: Sie stehen farbig und schräg in den Feldern.";
            rows.push(Row::with(
                30.0,
                vec![
                    Op::Rect { x: LEFT, y: 0.0, w: WIDTH, h: 24.0, radius: 6.0, fill: Some(SOL_TINT), stroke: None },
                    Op::text(LEFT + 10.0, 15.8, Style::new(FontId::SemiBold, 9.5, SOL), &fit(text, Style::new(FontId::SemiBold, 9.5, SOL), WIDTH - 20.0)),
                ],
            ));
        } else {
            // Name, class, date.
            let h = 32.0;
            let cells = [("Name", 0.56), ("Klasse", 0.17), ("Datum", 0.27)];
            let mut ops = vec![Op::Rect { x: LEFT, y: 0.0, w: WIDTH, h, radius: 6.0, fill: None, stroke: Some((RULE, 0.8)) }];
            let mut x = LEFT;
            for (i, (name, share)) in cells.iter().enumerate() {
                if i > 0 {
                    ops.push(Op::line(x, 0.0, x, h, 0.8, RULE));
                }
                ops.push(Op::text(x + 9.0, 10.5, LABEL.colored(MUTED).sized(6.8), &name.to_uppercase()));
                x += WIDTH * share;
            }
            rows.push(Row::with(h + 8.0, ops));
        }
        if !ws.instructions.trim().is_empty() {
            let style = Style::new(FontId::Regular, 10.5, TEXT2).oblique();
            let mut body = para(ws.instructions.trim(), style, LEFT + 12.0, WIDTH - 12.0, 15.0);
            let n = body.len();
            for (i, r) in body.iter_mut().enumerate() {
                let h = r.h;
                r.ops
                    .insert(0, Op::Rect { x: LEFT, y: 0.0, w: 2.4, h: if i + 1 == n { h - 2.0 } else { h }, radius: 0.0, fill: Some(TINT_LINE), stroke: None });
            }
            rows.push(Row::space(4.0));
            rows.extend(body);
            rows.push(Row::space(4.0));
        }
        rows.push(Row::space(14.0));
        rows
    }

    /// The task's first row: number badge, prompt, points field.
    fn task_head(&self, n: usize, t: &Task) -> Row {
        let prompt = if t.prompt.trim().is_empty() { t.body.label().to_string() } else { t.prompt.trim().to_string() };
        let points = self.ws.points;
        let w = BODY_W - if points { POINTS_W + 10.0 } else { 0.0 };
        let mut rows = para(&prompt, PROMPT, BODY_X, w, LINE_H);
        if let TaskBody::Choice { multiple: true, .. } = t.body {
            rows.extend(para("Mehrere Antworten können richtig sein.", SMALL.oblique(), BODY_X, w, 13.0));
        }
        let mut head = Row::stack(rows);
        head.h = head.h.max(24.0);
        // Line the first baseline up with the badge.
        head.ops = head.ops.into_iter().map(|o| o.shifted(0.0, 3.5)).collect();
        head.h += 3.5;
        let num = n.to_string();
        let badge_text = Style::new(FontId::Bold, 11.0, WHITE);
        head.ops.push(Op::Rect { x: LEFT, y: 1.0, w: 22.0, h: 22.0, radius: 5.0, fill: Some(ACCENT), stroke: None });
        head.ops.push(Op::text(LEFT + (22.0 - badge_text.width(&num)) / 2.0, 16.0, badge_text, &num));
        if points {
            let max = number_text(t.points);
            let x = LEFT + WIDTH - POINTS_W;
            let s = Style::new(FontId::Regular, 9.0, MUTED);
            if self.sol {
                let text = format!("{max} P.");
                head.ops.push(Op::text(x + POINTS_W - 8.0 - s.width(&text), 16.0, s, &text));
            } else {
                head.ops.push(Op::Rect { x, y: 2.0, w: POINTS_W, h: 20.0, radius: 4.0, fill: None, stroke: Some((RULE, 0.8)) });
                let text = format!("/ {max} P.");
                head.ops.push(Op::text(x + POINTS_W - 8.0 - s.width(&text), 15.8, s, &text));
            }
        }
        head.h += 4.0;
        head
    }

    fn task(&self, t: &Task) -> Vec<Row> {
        let sol = self.sol;
        let mut rows: Vec<Row> = Vec::new();
        if let Some(img) = &t.image {
            rows.extend(para(&format!("Bild: {}", single_line(img)), SMALL.oblique(), BODY_X, BODY_W, 13.0));
            rows.push(Row::space(4.0));
        }
        match &t.body {
            TaskBody::Info { .. } => {}
            TaskBody::Choice { options, multiple } => rows.extend(self.choice(options, *multiple)),
            TaskBody::TrueFalse { answer } => {
                let mut ops = Vec::new();
                let mut x = BODY_X;
                for (label, value) in [("richtig", true), ("falsch", false)] {
                    let mark = sol && *answer == value;
                    ops.extend(control(x, 9.0, false, mark));
                    let st = if mark { ANSWER } else { BODY };
                    ops.push(Op::text(x + 18.0, 12.8, st, label));
                    x += 18.0 + st.width(label) + 34.0;
                }
                rows.push(Row::with(20.0, ops));
            }
            TaskBody::Cloze { text, word_bank, distractors } => {
                if *word_bank && !sol {
                    rows.push(word_box(&cloze_word_bank(text, distractors, &t.id)));
                    rows.push(Row::space(8.0));
                }
                let mut items = Vec::new();
                for part in cloze_parts(text) {
                    match part {
                        ClozePart::Text(x) => items.extend(formula::inline(x, BODY)),
                        ClozePart::Gap(answers) => {
                            let longest = answers.iter().map(|a| BODY.width(&formula::plain(a))).fold(0.0, f64::max);
                            let w = (longest * 1.15 + 18.0).clamp(52.0, BODY_W * 0.7);
                            let answer = sol.then(|| (answers.join(" / "), ANSWER.sized(10.5)));
                            let w = match &answer {
                                Some((a, s)) => w.max(s.width(a) + 10.0).min(BODY_W),
                                None => w,
                            };
                            items.push(Inline::Gap { w, answer, line: WRITE });
                        }
                    }
                }
                rows.extend(canvas::paragraph(&items, BODY_X, BODY_W, self.write_gap.max(24.0)));
            }
            TaskBody::Matching { pairs } => rows.push(self.matching(pairs, &t.id)),
            TaskBody::Ordering { items } => {
                for i in display_order(items.len(), &t.id) {
                    let Some(it) = items.get(i) else { continue };
                    let text = para(it, BODY, BODY_X + 32.0, BODY_W - 32.0, LINE_H);
                    let mut row = Row::stack(text);
                    row.ops = row.ops.into_iter().map(|o| o.shifted(0.0, 4.0)).collect();
                    row.h = (row.h + 8.0).max(28.0);
                    row.ops.push(Op::Rect { x: BODY_X, y: 1.5, w: 21.0, h: 21.0, radius: 3.0, fill: None, stroke: Some((NIGHT, 0.9)) });
                    if sol {
                        let n = (i + 1).to_string();
                        row.ops.push(Op::text(BODY_X + (21.0 - ANSWER.width(&n)) / 2.0, 16.3, ANSWER, &n));
                    }
                    rows.push(row);
                }
            }
            TaskBody::Categorize { categories } => {
                let items = category_items(categories);
                if !sol {
                    let words: Vec<String> = display_order(items.len(), &t.id).into_iter().filter_map(|i| items.get(i)).map(|(_, w)| w.to_string()).collect();
                    rows.push(word_box(&words));
                    rows.push(Row::space(8.0));
                }
                rows.extend(self.groups(categories.len(), &categories.iter().map(|c| c.name.as_str()).collect::<Vec<_>>(), &items));
            }
            TaskBody::ShortAnswer { accepted, .. } => rows.push(self.answer_line("Antwort:", &accepted.join(" / "), BODY_W - 62.0, "")),
            TaskBody::Numeric { answer, tolerance, unit } => {
                let mut num = number_text(*answer);
                if (answer - answer.round()).abs() >= 1e-9 {
                    num = format!("{answer}").replace('.', ",");
                }
                if *tolerance > 0.0 {
                    num.push_str(&format!(" (±{})", format!("{tolerance}").replace('.', ",")));
                }
                rows.push(self.answer_line("Ergebnis:", &num, 150.0, unit));
            }
            TaskBody::FreeText { sample, rubric, lines } => {
                if sol {
                    if !sample.trim().is_empty() {
                        rows.extend(tinted(&para(sample.trim(), ANSWER.sized(10.5), BODY_X + 10.0, BODY_W - 20.0, 15.0), "MUSTERLÖSUNG", SOL, SOL_TINT));
                    }
                    if !rubric.trim().is_empty() {
                        rows.push(Row::space(6.0));
                        rows.extend(labelled("Bewertung:", rubric.trim(), Style::new(FontId::Regular, 10.0, TEXT2)));
                    }
                } else {
                    for _ in 0..(*lines).clamp(1, 30) {
                        let g = self.write_gap;
                        rows.push(Row::with(g, vec![Op::line(BODY_X, g - 3.0, LEFT + WIDTH, g - 3.0, 0.6, WRITE)]));
                    }
                }
            }
        }
        // Hints: on paper nothing can be uncovered, so the sheet has the first, the solutions all.
        let hints: Vec<&String> = t.hints.iter().filter(|h| !h.trim().is_empty()).collect();
        let hint_style = Style::new(FontId::Regular, 9.5, MUTED).oblique();
        if !sol && let Some(h) = hints.first() {
            rows.push(Row::space(6.0));
            rows.extend(labelled("Tipp:", h.trim(), hint_style));
        }
        if sol && !hints.is_empty() {
            rows.push(Row::space(6.0));
            let list: Vec<String> = hints.iter().enumerate().map(|(i, h)| format!("{}. {}", i + 1, h.trim())).collect();
            rows.extend(labelled(if hints.len() == 1 { "Tipp:" } else { "Tipps:" }, &list.join("   "), hint_style));
        }
        if sol && !t.feedback.trim().is_empty() {
            rows.push(Row::space(6.0));
            rows.extend(labelled("Erklärung:", t.feedback.trim(), ANSWER.sized(10.0).face(FontId::Regular)));
        }
        rows
    }

    fn choice(&self, options: &[aiscraft_core::worksheet::ChoiceOption], multiple: bool) -> Vec<Row> {
        let sol = self.sol;
        let col_w = (BODY_W - 16.0) / 2.0;
        let has_feedback = sol && options.iter().any(|o| !o.feedback.trim().is_empty());
        let two = options.len() >= 2
            && !has_feedback
            && options.iter().all(|o| !o.text.contains('\n') && BODY.width(&formula::plain(&o.text)) + 22.0 < col_w)
            && options.iter().all(|o| !o.text.contains('$') || BODY.width(&formula::plain(&o.text)) * 1.4 + 22.0 < col_w);
        let cell = |o: &aiscraft_core::worksheet::ChoiceOption, x: f64, w: f64| -> Row {
            let mark = sol && o.correct;
            let st = if mark { ANSWER } else { BODY };
            let mut lines = para(&o.text, st, x + 20.0, w - 20.0, LINE_H);
            if sol && !o.feedback.trim().is_empty() {
                lines.extend(para(&format!("– {}", o.feedback.trim()), Style::new(FontId::Regular, 9.5, MUTED).oblique(), x + 20.0, w - 20.0, 13.0));
            }
            let mut row = Row::stack(lines);
            let base = row.ops.iter().find_map(|op| if let Op::Text { y, .. } = op { Some(*y) } else { None }).unwrap_or(11.5);
            row.ops.extend(control(x, base - 3.6, multiple, mark));
            row.h += 5.0;
            row
        };
        let mut rows = Vec::new();
        if two {
            for pair in options.chunks(2) {
                let mut cells: Vec<Row> = pair.iter().enumerate().map(|(i, o)| cell(o, BODY_X + i as f64 * (col_w + 16.0), col_w)).collect();
                let h = cells.iter().map(|r| r.h).fold(0.0, f64::max);
                let mut row = Row::space(h);
                for c in cells.iter_mut() {
                    row.ops.append(&mut c.ops);
                }
                rows.push(row);
            }
        } else {
            rows.extend(options.iter().map(|o| cell(o, BODY_X, BODY_W)));
        }
        rows
    }

    /// Matching: cards left and right with dots to connect; the solution draws the lines.
    fn matching(&self, pairs: &[aiscraft_core::worksheet::Pair], seed: &str) -> Row {
        let order = display_order(pairs.len(), seed);
        let gap = 70.0;
        let col_w = (BODY_W - gap) / 2.0;
        let right_x = BODY_X + col_w + gap;
        let style = BODY.sized(10.5);
        let mut out = Row::default();
        let mut left_dots = Vec::new();
        let mut right_dots = Vec::new();
        for (row, p) in pairs.iter().enumerate() {
            let right = order.get(row).and_then(|r| pairs.get(*r)).map(|x| x.right.as_str()).unwrap_or("");
            let l = Row::stack(para(&p.left, style, BODY_X + 8.0, col_w - 16.0, 14.0));
            let r = Row::stack(para(right, style, right_x + 8.0, col_w - 16.0, 14.0));
            let h = l.h.max(r.h) + 10.0;
            let y = out.h;
            let mut ops = vec![
                Op::Rect { x: BODY_X, y: 0.0, w: col_w, h, radius: 5.0, fill: Some(WHITE), stroke: Some((RULE, 0.8)) },
                Op::Rect { x: right_x, y: 0.0, w: col_w, h, radius: 5.0, fill: Some(WHITE), stroke: Some((RULE, 0.8)) },
                Op::Circle { cx: BODY_X + col_w + 9.0, cy: h / 2.0, r: 2.8, fill: Some(NIGHT), stroke: None },
                Op::Circle { cx: right_x - 9.0, cy: h / 2.0, r: 2.8, fill: Some(NIGHT), stroke: None },
            ];
            ops.extend(l.ops.into_iter().map(|o| o.shifted(0.0, (h - l.h) / 2.0)));
            ops.extend(r.ops.into_iter().map(|o| o.shifted(0.0, (h - r.h) / 2.0)));
            left_dots.push(y + h / 2.0);
            right_dots.push(y + h / 2.0);
            out.ops.extend(ops.into_iter().map(|o| o.shifted(0.0, y)));
            out.h += h + 7.0;
        }
        if self.sol {
            for (i, ly) in left_dots.iter().enumerate() {
                if let Some(ry) = order.iter().position(|r| *r == i).and_then(|pos| right_dots.get(pos)) {
                    out.ops.push(Op::line(BODY_X + col_w + 9.0, *ly, right_x - 9.0, *ry, 1.3, SOL));
                }
            }
        }
        out
    }

    /// Groups as a table: dark header, one column each; empty rows on the sheet.
    fn groups(&self, n: usize, names: &[&str], items: &[(usize, &str)]) -> Vec<Row> {
        let n = n.max(1);
        let col_w = BODY_W / n as f64;
        let mut rows = Vec::new();
        let head_style = Style::new(FontId::SemiBold, 10.0, WHITE);
        let heads: Vec<Row> =
            names.iter().enumerate().map(|(i, name)| Row::stack(para(name, head_style, BODY_X + i as f64 * col_w + 7.0, col_w - 14.0, 14.0))).collect();
        let hh = heads.iter().map(|r| r.h).fold(0.0, f64::max) + 8.0;
        let mut head = Row::with(hh, vec![Op::Rect { x: BODY_X, y: 0.0, w: BODY_W, h: hh, radius: 0.0, fill: Some(NIGHT), stroke: None }]);
        for h in heads {
            head.ops.extend(h.ops.into_iter().map(|o| o.shifted(0.0, 4.0)));
        }
        rows.push(head);
        let columns: Vec<Vec<&str>> = (0..n).map(|c| items.iter().filter(|(k, _)| *k == c).map(|(_, w)| *w).collect()).collect();
        let count = columns.iter().map(Vec::len).max().unwrap_or(0).max(1);
        for r in 0..count {
            let cells: Vec<Row> = (0..n)
                .map(|c| {
                    let text = if self.sol { columns.get(c).and_then(|col| col.get(r)).copied().unwrap_or("") } else { "" };
                    Row::stack(para(text, ANSWER.sized(10.5), BODY_X + c as f64 * col_w + 7.0, col_w - 14.0, 14.0))
                })
                .collect();
            let h = (cells.iter().map(|c| c.h).fold(0.0, f64::max) + 8.0).max(self.write_gap);
            let mut row = Row::space(h);
            for c in 0..n {
                row.ops.push(Op::Rect { x: BODY_X + c as f64 * col_w, y: 0.0, w: col_w, h, radius: 0.0, fill: None, stroke: Some((RULE, 0.7)) });
            }
            for c in cells {
                let ch = c.h;
                row.ops.extend(c.ops.into_iter().map(|o| o.shifted(0.0, (h - ch) / 2.0)));
            }
            rows.push(row);
        }
        rows
    }

    /// „Antwort:“ and a line (the answer on it on the solution sheet), a unit after it.
    fn answer_line(&self, label: &str, answer: &str, w: f64, unit: &str) -> Row {
        let h = self.write_gap.max(24.0);
        let base = h - 7.0;
        let ls = Style::new(FontId::SemiBold, 9.5, MUTED);
        let x = BODY_X + ls.width(label) + 8.0;
        let w = w.min(LEFT + WIDTH - x - BODY.width(unit) - 8.0).max(60.0);
        let mut ops = vec![Op::text(BODY_X, base, ls, label), Op::line(x, base + 3.0, x + w, base + 3.0, 0.7, WRITE)];
        if self.sol {
            ops.push(Op::text(x + 6.0, base, ANSWER, &fit(&formula::plain(answer), ANSWER, w - 10.0)));
        }
        if !unit.trim().is_empty() {
            ops.push(Op::text(x + w + 6.0, base, BODY, &single_line(unit)));
        }
        Row::with(h, ops)
    }

    fn total(&self, total: f64) -> Vec<Row> {
        let w = 230.0;
        let x = LEFT + WIDTH - w;
        let ls = Style::new(FontId::SemiBold, 10.0, NIGHT);
        let s = Style::new(FontId::Regular, 10.0, MUTED);
        let max = number_text(total);
        let mut ops = vec![Op::Rect { x, y: 0.0, w, h: if self.sol { 30.0 } else { 58.0 }, radius: 6.0, fill: Some(TINT), stroke: Some((TINT_LINE, 0.8)) }];
        ops.push(Op::text(x + 12.0, 19.0, ls, "Gesamt"));
        if self.sol {
            let text = format!("{max} P.");
            ops.push(Op::text(x + w - 12.0 - ANSWER.width(&text), 19.0, ANSWER, &text));
            return vec![Row::space(10.0), Row::with(34.0, ops)];
        }
        let text = format!("/ {max} P.");
        let tx = x + w - 12.0 - s.width(&text);
        ops.push(Op::line(tx - 54.0, 21.0, tx - 6.0, 21.0, 0.7, WRITE));
        ops.push(Op::text(tx, 19.0, s, &text));
        ops.push(Op::text(x + 12.0, 45.0, ls, "Note"));
        ops.push(Op::line(tx - 54.0, 47.0, x + w - 12.0, 47.0, 0.7, WRITE));
        vec![Row::space(10.0), Row::with(62.0, ops)]
    }
}

/// A check box (square) or circle with its centre line at `cy`; marked on the solution sheet.
fn control(x: f64, cy: f64, square: bool, mark: bool) -> Vec<Op> {
    let size = 11.0;
    let mut ops = Vec::new();
    if square {
        ops.push(Op::Rect { x, y: cy - size / 2.0, w: size, h: size, radius: 2.0, fill: Some(WHITE), stroke: Some((NIGHT, 0.9)) });
        if mark {
            ops.push(Op::Path { points: vec![(x + 2.3, cy + 0.2), (x + 4.6, cy + 2.8), (x + 9.2, cy - 3.6)], width: 1.7, color: SOL, fill: false });
        }
    } else {
        ops.push(Op::Circle { cx: x + size / 2.0, cy, r: size / 2.0, fill: Some(WHITE), stroke: Some((NIGHT, 0.9)) });
        if mark {
            ops.push(Op::Circle { cx: x + size / 2.0, cy, r: 3.1, fill: Some(SOL), stroke: None });
        }
    }
    ops
}

/// A word box: the words as chips in a tinted box.
fn word_box(words: &[String]) -> Row {
    let style = BODY.sized(10.5);
    let pad = 10.0;
    let chip_h = 19.0;
    let inner_w = BODY_W - 2.0 * pad;
    let mut ops = Vec::new();
    let top = 22.0;
    let (mut x, mut y) = (0.0, 0.0);
    for w in words {
        let w = formula::plain(w);
        let w = fit(&single_line(&w), style, inner_w - 16.0);
        let cw = style.width(&w) + 16.0;
        if x > 0.0 && x + cw > inner_w {
            x = 0.0;
            y += chip_h + 6.0;
        }
        let (cx, cy) = (BODY_X + pad + x, top + y);
        ops.push(Op::Rect { x: cx, y: cy, w: cw, h: chip_h, radius: chip_h / 2.0, fill: Some(WHITE), stroke: Some((TINT_LINE, 0.9)) });
        ops.push(Op::text(cx + 8.0, cy + 13.2, style, &w));
        x += cw + 7.0;
    }
    let h = top + y + chip_h + pad;
    let mut all = vec![
        Op::Rect { x: BODY_X, y: 0.0, w: BODY_W, h, radius: 7.0, fill: Some(TINT), stroke: None },
        Op::text(BODY_X + pad, 14.0, LABEL.sized(7.0), "WÖRTERKASTEN"),
    ];
    all.append(&mut ops);
    Row::with(h, all)
}

/// Rows on a tinted background with a label on top.
fn tinted(body: &[Row], label: &str, color: Rgb, tint: Rgb) -> Vec<Row> {
    let mut rows = vec![Row::with(18.0, vec![Op::text(BODY_X + 10.0, 13.0, LABEL.colored(color).sized(7.0), label)])];
    rows.extend(body.iter().cloned());
    rows.push(Row::space(7.0));
    rows.into_iter()
        .map(|r| {
            let h = r.h;
            r.under(vec![Op::Rect { x: BODY_X, y: 0.0, w: BODY_W, h: h + 0.3, radius: 0.0, fill: Some(tint), stroke: None }])
        })
        .collect()
}

/// „Label: text“ with the label in SemiBold.
fn labelled(label: &str, text: &str, style: Style) -> Vec<Row> {
    let ls = style.face(FontId::SemiBold);
    let mut items = vec![Inline::Text(format!("{label} "), ls)];
    items.extend(formula::inline(text, style));
    canvas::paragraph(&items, BODY_X, BODY_W, style.size * 1.45)
}

/// The sheet as PDF pages; `note`: the AI note (#57) for the footer, with the prompt at the end.
pub fn render(ws: &Worksheet, v: Variant, note: Option<&Note>) -> Result<Vec<u8>> {
    let sheet = Sheet { ws, sol: v == Variant::Solution, write_gap: write_gap(&ws.grade) };
    let mut pager = Pager::new(TOP, BOTTOM);
    let header = sheet.header();
    pager.block(header, usize::MAX)?;
    let mut n = 0;
    let mut total = 0.0;
    for t in &ws.tasks {
        if let TaskBody::Info { text } = &t.body {
            let mut rows = Vec::new();
            if !t.prompt.trim().is_empty() {
                rows.extend(para(t.prompt.trim(), PROMPT, LEFT + 14.0, WIDTH - 28.0, LINE_H));
            }
            rows.extend(para(text, BODY, LEFT + 14.0, WIDTH - 28.0, 15.5));
            if let Some(img) = &t.image {
                rows.extend(para(&format!("Bild: {}", single_line(img)), SMALL.oblique(), LEFT + 14.0, WIDTH - 28.0, 13.0));
            }
            let mut boxed = vec![Row::space(9.0)];
            boxed.extend(rows);
            boxed.push(Row::space(9.0));
            let boxed: Vec<Row> = boxed
                .into_iter()
                .map(|r| {
                    let h = r.h;
                    r.under(vec![
                        Op::Rect { x: LEFT, y: 0.0, w: WIDTH, h: h + 0.3, radius: 0.0, fill: Some(TINT), stroke: None },
                        Op::Rect { x: LEFT, y: 0.0, w: 3.0, h: h + 0.3, radius: 0.0, fill: Some(ACCENT), stroke: None },
                    ])
                })
                .collect();
            pager.block(boxed, 2)?;
            pager.y = (pager.y + 18.0).min(BOTTOM);
            continue;
        }
        n += 1;
        total += t.points;
        let mut rows = vec![sheet.task_head(n, t)];
        rows.push(Row::space(4.0));
        rows.extend(sheet.task(t));
        let spans = pager.block(rows, 2)?;
        // The side bar beside the task's body, on every page it covers.
        for (i, (page, top, bottom)) in spans.into_iter().enumerate() {
            let from = if i == 0 { top + 30.0 } else { top };
            if bottom - from > 6.0 {
                pager.draw(page, vec![Op::line(LEFT + 11.0, from, LEFT + 11.0, bottom - 2.0, 1.6, TINT_LINE)]);
            }
        }
        pager.y = (pager.y + 20.0).min(BOTTOM);
    }
    if n > 0 && ws.points {
        pager.block(sheet.total(total), usize::MAX)?;
    }
    if let Some(prompt) = note.and_then(|n| n.prompt.as_deref()) {
        let style = Style::new(FontId::Regular, 8.5, MUTED);
        let mut rows = vec![Row::space(14.0)];
        let mut items = vec![Inline::Text("Prompt: ".into(), style.face(FontId::SemiBold))];
        items.push(Inline::Text(prompt.chars().take(4000).collect(), style));
        rows.extend(canvas::paragraph(&items, LEFT, WIDTH, 12.0));
        pager.block(rows, 2)?;
    }
    let count = pager.pages.len();
    let left_text = format!("{} · {}", single_line(&ws.title), v.label());
    let foot = Style::new(FontId::Regular, 7.5, MUTED);
    for page in 0..count {
        let label = format!("Seite {} von {count}", page + 1);
        let ls = Style::new(FontId::Regular, 8.0, MUTED);
        let y = PAGE_H - 42.0;
        let mut ops = vec![
            Op::line(LEFT, y, LEFT + WIDTH, y, 0.5, RULE),
            Op::text(LEFT + WIDTH - ls.width(&label), y + 14.0, ls, &label),
            Op::text(LEFT, y + 14.0, foot, &fit(&left_text, foot, WIDTH - 110.0)),
        ];
        if let Some(note) = note {
            let line = format!("{}.", note.line);
            ops.push(Op::text(LEFT, y + 25.0, foot.sized(7.0), &fit(&line, foot.sized(7.0), WIDTH - 110.0)));
        }
        pager.draw(page, ops);
    }
    canvas::write_pdf(&format!("{} ({})", ws.title, v.label()), &pager.pages)
}
