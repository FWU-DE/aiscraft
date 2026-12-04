//! Worksheets on paper: the sheet (answer lines and boxes, gaps as lines) and the solution
//! sheet. The PDF is drawn directly by `sheet_pdf.rs` (#112: check boxes, writing lines, page
//! layout, embedded Unicode font); the Markdown here feeds the Word and Markdown exports.

use aiscraft_core::Result;
use aiscraft_core::worksheet::{ClozePart, TaskBody, Worksheet, category_items, cloze_parts, cloze_word_bank, display_order, points_text as points};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    /// For pupils: empty lines and boxes.
    Sheet,
    /// For the teacher: the solutions filled in.
    Solution,
}

impl Variant {
    pub fn label(self) -> &'static str {
        match self {
            Variant::Sheet => "Arbeitsblatt",
            Variant::Solution => "Lösungsblatt",
        }
    }
}

/// An answer line of `n` escaped underscores (a bare `___` line would be a Markdown rule).
fn line(n: usize) -> String {
    "\\_".repeat(n)
}

/// Text as Markdown that cannot start a heading, list or block by accident.
fn md(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        if matches!(ch, '\\' | '`' | '*' | '_' | '[' | ']' | '<' | '>' | '#' | '|') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.replace('\n', "  \n")
}

fn letter(i: usize) -> char {
    char::from(b'A' + (i % 26) as u8)
}

/// The worksheet as Markdown for printing.
pub fn worksheet_markdown(ws: &Worksheet, v: Variant) -> String {
    let sol = v == Variant::Solution;
    let mut o = String::new();
    let title = if sol { format!("{} – Lösungen", ws.title) } else { ws.title.clone() };
    o.push_str(&format!("# {}\n\n", md(&title)));
    let meta: Vec<String> =
        [("Fach", &ws.subject), ("Klasse", &ws.grade)].iter().filter(|(_, x)| !x.trim().is_empty()).map(|(k, x)| format!("{k}: {}", md(x))).collect();
    if !meta.is_empty() {
        o.push_str(&format!("{}\n\n", meta.join(" · ")));
    }
    if !sol {
        o.push_str(&format!("Name: {}   Datum: {}\n\n", line(24), line(12)));
    }
    if !ws.instructions.trim().is_empty() {
        o.push_str(&format!("*{}*\n\n", md(ws.instructions.trim())));
    }
    let mut n = 0;
    let total: f64 = ws.tasks.iter().filter(|t| !matches!(t.body, TaskBody::Info { .. })).map(|t| t.points).sum();
    for t in &ws.tasks {
        if let TaskBody::Info { text } = &t.body {
            if !t.prompt.trim().is_empty() {
                o.push_str(&format!("### {}\n\n", md(&t.prompt)));
            }
            o.push_str(&format!("> {}\n\n", md(text).replace("  \n", "  \n> ")));
            continue;
        }
        n += 1;
        let prompt = if t.prompt.trim().is_empty() { t.body.label().to_string() } else { t.prompt.trim().to_string() };
        if ws.points {
            o.push_str(&format!("**{n}. {}** ({})\n\n", md(&prompt), points(t.points)));
        } else {
            o.push_str(&format!("**{n}. {}**\n\n", md(&prompt)));
        }
        if let Some(img) = &t.image {
            o.push_str(&format!("(Bild: {})\n\n", md(img)));
        }
        match &t.body {
            TaskBody::Info { .. } => {}
            TaskBody::Choice { options, multiple } => {
                for opt in options {
                    let mark = match (multiple, sol && opt.correct) {
                        (true, true) => "[x]",
                        (true, false) => "[ ]",
                        (false, true) => "(x)",
                        (false, false) => "( )",
                    };
                    let mut text = if sol && opt.correct { format!("**{}**", md(&opt.text)) } else { md(&opt.text) };
                    if sol && !opt.feedback.trim().is_empty() {
                        text.push_str(&format!(" – *{}*", md(opt.feedback.trim())));
                    }
                    o.push_str(&format!("{} {text}  \n", mark.replace('[', "\\[").replace(']', "\\]")));
                }
                o.push('\n');
            }
            TaskBody::TrueFalse { answer } => {
                let (r, f) = match (sol, answer) {
                    (true, true) => ("(x) **richtig**", "( ) falsch"),
                    (true, false) => ("( ) richtig", "(x) **falsch**"),
                    _ => ("( ) richtig", "( ) falsch"),
                };
                o.push_str(&format!("{r}     {f}\n\n"));
            }
            TaskBody::Cloze { text, word_bank, distractors } => {
                if *word_bank && !sol {
                    let words: Vec<String> = cloze_word_bank(text, distractors, &t.id).iter().map(|w| md(w)).collect();
                    o.push_str(&format!("Wörter: {}\n\n", words.join("  ·  ")));
                }
                let mut s = String::new();
                for part in cloze_parts(text) {
                    match part {
                        ClozePart::Text(x) => s.push_str(&md(x)),
                        ClozePart::Gap(answers) => {
                            if sol {
                                s.push_str(&format!("**{}**", md(&answers.join(" / "))));
                            } else {
                                s.push_str(&line(answers.first().map(|a| a.chars().count()).unwrap_or(8).clamp(8, 20)));
                            }
                        }
                    }
                }
                o.push_str(&format!("{s}\n\n"));
            }
            TaskBody::Matching { pairs } => {
                let order = display_order(pairs.len(), &t.id);
                // The right column shuffled and lettered; pupils write the letter.
                o.push_str("| | Zuordnung | |\n|---|---|---|\n");
                for (row, (i, p)) in pairs.iter().enumerate().enumerate() {
                    let right = order.get(row).and_then(|r| pairs.get(*r)).map(|x| md(&x.right)).unwrap_or_default();
                    let answer = if sol { order.iter().position(|r| *r == i).map(|pos| format!("**{}**", letter(pos))).unwrap_or_default() } else { line(4) };
                    o.push_str(&format!("| {} | {answer} | {}) {right} |\n", md(&p.left), letter(row)));
                }
                o.push('\n');
            }
            TaskBody::Ordering { items } => {
                if sol {
                    for (i, it) in items.iter().enumerate() {
                        o.push_str(&format!("{}. {}  \n", i + 1, md(it)));
                    }
                } else {
                    for i in display_order(items.len(), &t.id) {
                        if let Some(it) = items.get(i) {
                            o.push_str(&format!("{} {}  \n", line(3), md(it)));
                        }
                    }
                }
                o.push('\n');
            }
            TaskBody::Categorize { categories } => {
                let items = category_items(categories);
                if !sol {
                    let words: Vec<String> = display_order(items.len(), &t.id).into_iter().filter_map(|i| items.get(i)).map(|(_, w)| md(w)).collect();
                    o.push_str(&format!("Wörter: {}\n\n", words.join("  ·  ")));
                }
                // One column per group; on the sheet as many empty rows as the largest group.
                let head: Vec<String> = categories.iter().map(|c| md(&c.name)).collect();
                o.push_str(&format!("| {} |\n|{}\n", head.join(" | "), "---|".repeat(head.len())));
                let columns: Vec<Vec<&str>> = (0..categories.len()).map(|c| items.iter().filter(|(k, _)| *k == c).map(|(_, w)| *w).collect()).collect();
                let rows = columns.iter().map(Vec::len).max().unwrap_or(0).max(1);
                for r in 0..rows {
                    let cells: Vec<String> = columns.iter().map(|col| if sol { col.get(r).map(|x| md(x)).unwrap_or_default() } else { line(10) }).collect();
                    o.push_str(&format!("| {} |\n", cells.join(" | ")));
                }
                o.push('\n');
            }
            TaskBody::ShortAnswer { accepted, .. } => {
                if sol {
                    o.push_str(&format!("Antwort: **{}**\n\n", md(&accepted.join(" / "))));
                } else {
                    o.push_str(&format!("Antwort: {}\n\n", line(40)));
                }
            }
            TaskBody::Numeric { answer, tolerance, unit } => {
                if sol {
                    let num = format!("{answer}").replace('.', ",");
                    let tol = if *tolerance > 0.0 { format!(" (±{})", format!("{tolerance}").replace('.', ",")) } else { String::new() };
                    o.push_str(&format!("Ergebnis: **{num}** {}{tol}\n\n", md(unit)));
                } else {
                    o.push_str(&format!("Ergebnis: {} {}\n\n", line(16), md(unit)));
                }
            }
            TaskBody::FreeText { sample, rubric, lines } => {
                if sol {
                    if !sample.trim().is_empty() {
                        o.push_str(&format!("Musterlösung: {}\n\n", md(sample)));
                    }
                    if !rubric.trim().is_empty() {
                        o.push_str(&format!("Bewertung: {}\n\n", md(rubric)));
                    }
                } else {
                    for _ in 0..(*lines).clamp(1, 30) {
                        o.push_str(&format!("{}\n\n", line(60)));
                    }
                }
            }
        }
        // On paper nothing can be uncovered: the sheet prints the first hint only, the solutions all.
        let hints: Vec<&String> = t.hints.iter().filter(|h| !h.trim().is_empty()).collect();
        if !sol && let Some(h) = hints.first() {
            o.push_str(&format!("*Tipp: {}*\n\n", md(h)));
        }
        if sol && !hints.is_empty() {
            let list: Vec<String> = hints.iter().enumerate().map(|(i, h)| format!("{}. {}", i + 1, md(h))).collect();
            o.push_str(&format!("*Tipps: {}*\n\n", list.join("  ")));
        }
        if sol && !t.feedback.trim().is_empty() {
            o.push_str(&format!("*Erklärung: {}*\n\n", md(&t.feedback)));
        }
    }
    if n > 0 && ws.points {
        o.push_str(&format!("---\n\nGesamt: {} {}\n", if sol { "" } else { "      von" }, points(total)));
    }
    o
}

/// The printed sheet as PDF, without the AI note.
pub fn worksheet_pdf(ws: &Worksheet, v: Variant) -> Result<Vec<u8>> {
    super::sheet_pdf::render(ws, v, None)
}

/// The printed sheet as PDF with the AI note (#57) in the footer.
pub fn worksheet_pdf_noted(ws: &Worksheet, v: Variant, note: Option<&crate::ai_label::Note>) -> Result<Vec<u8>> {
    super::sheet_pdf::render(ws, v, note)
}

/// One page of the print preview: `width` × `height` RGBA8 pixels, opaque.
#[derive(Debug, Clone)]
pub struct PreviewPage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Pages the print preview shows at most.
pub const MAX_PREVIEW_PAGES: usize = 30;

/// The sheet's pages as pictures `width` pixels wide, rendered from the very PDF that prints, so
/// the preview shows exactly what comes out of the printer.
pub fn worksheet_preview(ws: &Worksheet, v: Variant, width: u32) -> Result<Vec<PreviewPage>> {
    use aiscraft_core::Error;
    use craft_pdf::{interpret::InterpreterSettings, raster};
    let pdf = worksheet_pdf(ws, v)?;
    let doc = craft_pdf::open_slice(&pdf, None).map_err(|e| Error::invalid(format!("PDF für die Vorschau: {e}")))?;
    let cache = raster::RenderCache::new();
    let settings = InterpreterSettings::default();
    let mut out = Vec::new();
    for page in doc.pages().iter().take(MAX_PREVIEW_PAGES) {
        let (w, _) = page.render_dimensions();
        if !w.is_finite() || w <= 0.0 {
            return Err(Error::invalid("PDF-Seite ohne Größe"));
        }
        let scale = width.clamp(100, 3000) as f32 / w;
        // White, opaque paper: premultiplied pixels are then the same as straight ones.
        let options = raster::Options { scale: [scale, scale], background: [255, 255, 255, 255], ..Default::default() };
        let r = raster::render(page, &cache, &settings, &options).map_err(|e| Error::invalid(format!("Vorschau: {e}")))?;
        out.push(PreviewPage { width: r.width, height: r.height, rgba: r.bytes().to_vec() });
    }
    Ok(out)
}

pub fn worksheet_docx(ws: &Worksheet, v: Variant) -> Result<Vec<u8>> {
    crate::office::markdown_docx(&format!("{} ({})", ws.title, v.label()), &worksheet_markdown(ws, v))
}

#[cfg(test)]
#[path = "print_tests.rs"]
mod tests;
