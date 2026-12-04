//! Printed worksheets (#112): every task type on the sheet and the solution sheet, the text
//! (umlauts, formulas) extracted from the PDF, the print preview's pixels, pages and points.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]
use super::*;
use aiscraft_core::worksheet::from_value;
use serde_json::json;

fn sheet(extra: usize) -> Worksheet {
    let mut tasks = vec![
        json!({"type": "choice", "prompt": "Welcher Bruch ist größer?", "options": [{"text": "Einhalb", "correct": true}, {"text": "Eindrittel"}]}),
        json!({"type": "cloze", "prompt": "Ergänze", "text": "Ein Halb ist [[Zweiviertel]]."}),
        json!({"type": "matching", "prompt": "Ordne zu", "pairs": [["Hälfte", "Einhalb"], ["Viertel", "Einviertel"], ["Drittel", "Eindrittel"]]}),
        json!({"type": "ordering", "prompt": "Sortiere", "items": ["klein", "mittel", "groß"]}),
        json!({"type": "numeric", "prompt": "Dezimal", "answer": 0.75, "unit": "m"}),
        json!({"type": "free_text", "prompt": "Erkläre", "sample": "Musterantwort", "lines": 3}),
    ];
    for i in 0..extra {
        tasks.push(json!({"type": "free_text", "prompt": format!("Zusatzaufgabe {i}"), "lines": 8}));
    }
    from_value(&json!({"title": "Brüche", "subject": "Mathe", "grade": "6", "tasks": tasks})).unwrap().0
}

/// One worksheet with every task type, formulas and characters outside Latin-1.
fn every_type() -> Worksheet {
    from_value(&json!({"title": "Brüche, Größen und Tiere", "subject": "Mathematik", "grade": "6", "instructions": "Bearbeite alle Aufgaben sorgfältig. Schreibe deutlich.",
        "tasks": [
            {"type": "info", "prompt": "Wissen", "text": "Ein Bruch $\\frac{a}{b}$ hat Zähler und Nenner; π ≈ 3,14."},
            {"type": "choice", "prompt": "Welcher Bruch ist größer?", "points": 1, "options": [{"text": "$\\frac{1}{2}$", "correct": true}, {"text": "$\\frac{1}{3}$", "feedback": "Drittel sind kleiner"}, {"text": "$\\frac{1}{4}$"}, {"text": "$\\frac{1}{5}$"}]},
            {"type": "choice", "multiple": true, "prompt": "Welche Tiere sind Säugetiere?", "points": 2, "options": [{"text": "Wal", "correct": true}, {"text": "Hai"}, {"text": "Fledermaus", "correct": true}]},
            {"type": "true_false", "prompt": "Die Fläche eines Quadrats mit $a = 3$ ist $a^2 = 9$.", "answer": true},
            {"type": "cloze", "prompt": "Ergänze den Lückentext.", "points": 3, "word_bank": true, "distractors": ["Fisch"], "text": "Der Wal ist ein [[Säugetier]]. Er atmet mit der [[Lunge]] und lebt im [[Meer|Ozean]]."},
            {"type": "matching", "prompt": "Ordne die Brüche zu.", "points": 3, "pairs": [["Hälfte", "$\\frac{1}{2}$"], ["Viertel", "0,25"], ["Drittel", "$\\frac{1}{3}$"]]},
            {"type": "ordering", "prompt": "Bringe die Schritte in die richtige Reihenfolge.", "points": 2, "items": ["Zähler und Nenner bestimmen", "Kürzen", "Ergebnis prüfen"]},
            {"type": "categorize", "prompt": "Sortiere die Tiere.", "points": 2, "categories": [{"name": "Säugetiere", "items": ["Wal", "Igel"]}, {"name": "Fische", "items": ["Hai", "Forelle"]}]},
            {"type": "short_answer", "prompt": "Wie heißt der Strich im Bruch?", "accepted": ["Bruchstrich"], "hints": ["Er trennt Zähler und Nenner.", "Bruch…"]},
            {"type": "numeric", "prompt": "Berechne $\\sqrt{2} \\cdot \\sqrt{8}$.", "answer": 4, "unit": "", "feedback": "√16 = 4"},
            {"type": "free_text", "prompt": "Erkläre, warum $\\frac{2}{4} = \\frac{1}{2}$ gilt.", "points": 3, "lines": 4, "sample": "Man kürzt Zähler und Nenner mit 2.", "rubric": "Kürzen erwähnt: 2 P., Begründung: 1 P."}
        ]}))
    .unwrap()
    .0
}

fn text(pdf: &[u8]) -> String {
    crate::attach::pdf_text::text(pdf).unwrap()
}

fn pages(pdf: &[u8]) -> usize {
    craft_pdf::open_slice(pdf, None).unwrap().pages().len()
}

#[test]
fn sheet_and_solution_differ() {
    let ws = sheet(0);
    let a = worksheet_markdown(&ws, Variant::Sheet);
    let l = worksheet_markdown(&ws, Variant::Solution);
    assert!(a.contains("( ) Einhalb") && !a.contains("Zweiviertel") && !a.contains("Musterantwort"));
    assert!(l.contains("(x) **Einhalb**") && l.contains("**Zweiviertel**") && l.contains("Musterantwort"));
    assert!(a.contains("Name:"));
    let pdf = worksheet_pdf(&ws, Variant::Sheet).unwrap();
    let t = text(&pdf);
    let packed = t.replace(' ', "");
    assert!(t.contains("Welcher Bruch ist größer?") && packed.contains("NAMEKLASSEDATUM"), "{t}");
    assert!(!t.contains("Zweiviertel") && !t.contains("Musterantwort"));
    assert!(pages(&pdf) <= 2);
    let t = text(&worksheet_pdf(&ws, Variant::Solution).unwrap());
    assert!(t.contains("Zweiviertel") && t.contains("Musterantwort") && t.replace(' ', "").contains("LÖSUNGSBLATT"), "{t}");
    let docx = worksheet_docx(&ws, Variant::Solution).unwrap();
    assert!(docx.starts_with(b"PK"));
}

#[test]
fn every_task_type_prints_its_text_with_umlauts_and_formulas() {
    let ws = every_type();
    let sheet = worksheet_pdf(&ws, Variant::Sheet).unwrap();
    let solution = worksheet_pdf(&ws, Variant::Solution).unwrap();
    // The font is embedded (Type0 / TrueType subset with ToUnicode), no standard font is used.
    let raw = String::from_utf8_lossy(&sheet).into_owned();
    assert!(raw.contains("/CIDFontType2") && raw.contains("/FontFile2") && raw.contains("/ToUnicode") && raw.contains("+Barlow-Regular"));
    assert!(!raw.contains("/Helvetica"));
    assert!(sheet.len() < 300_000, "fonts are subset: {} bytes", sheet.len());
    let a = text(&sheet);
    let l = text(&solution);
    for want in [
        "Brüche, Größen und Tiere",
        "Bearbeite alle Aufgaben sorgfältig.",
        "Zähler und Nenner",
        "π ≈ 3,14",
        "Welcher Bruch ist größer?",
        "Säugetiere",
        "Fledermaus",
        "richtig",
        "falsch",
        "Ergänze den Lückentext.",
        "Hälfte",
        "0,25",
        "Kürzen",
        "Wie heißt der Strich im Bruch?",
        "Erkläre, warum",
        "Seite 1 von",
    ] {
        assert!(a.contains(want), "sheet lacks {want:?}:\n{a}");
        assert!(l.contains(want), "solution lacks {want:?}:\n{l}");
    }
    // Word box on the sheet (with the distractor), points fields, total and grade.
    // (Labels in spaced capitals come out with extra spaces from the simple text reader.)
    assert!(a.replace(' ', "").contains("WÖRTERKASTEN") && !l.replace(' ', "").contains("WÖRTERKASTEN") && l.replace(' ', "").contains("MUSTERLÖSUNG"));
    assert!(a.contains("Fisch") && a.contains("Lunge") && a.contains("Forelle"), "{a}");
    assert!(a.contains("/ 3 P.") && a.contains("Gesamt") && a.contains("Note") && a.contains("/ 19 P."), "{a}");
    assert!(a.contains("Mehrere Antworten können richtig sein."));
    assert!(a.contains("Tipp: Er trennt Zähler und Nenner.") && !a.contains("Bruch…"), "first hint only on the sheet: {a}");
    // Solutions only on the solution sheet.
    for only in ["Bruchstrich", "Man kürzt Zähler und Nenner mit 2.", "Kürzen erwähnt", "Drittel sind kleiner", "√16 = 4", "Ozean", "Forelle"] {
        assert!(l.contains(only), "solution lacks {only:?}:\n{l}");
    }
    for only in ["Bruchstrich", "Man kürzt Zähler und Nenner mit 2.", "Kürzen erwähnt", "Drittel sind kleiner", "√16 = 4", "Ozean"] {
        assert!(!a.contains(only), "sheet shows {only:?}");
    }
    assert!(l.contains("19 P.") && l.contains("Bruch…"), "{l}");
    // Formulas are drawn, not printed as their source.
    assert!(!a.contains("\\frac") && !a.contains('$'), "{a}");
    assert!(a.contains('√'), "{a}");
}

#[test]
fn preview_renders_every_printed_page() {
    let ws = sheet(12);
    let pdf = worksheet_pdf(&ws, Variant::Sheet).unwrap();
    let count = pages(&pdf);
    let pages = worksheet_preview(&ws, Variant::Sheet, 600).unwrap();
    assert_eq!(pages.len(), count, "one picture per printed page");
    let ink = |p: &PreviewPage| p.rgba.as_chunks::<4>().0.iter().filter(|px| px[0] < 128).count();
    for p in &pages {
        assert_eq!(p.width, 600);
        assert!(p.height > p.width, "portrait paper");
        assert_eq!(p.rgba.len(), (p.width * p.height * 4) as usize);
        assert!(p.rgba.as_chunks::<4>().0.iter().all(|px| px[3] == 255), "opaque paper");
    }
    assert!(ink(&pages[0]) > 500, "text drawn on the first page");
    // The solution sheet looks different from the worksheet.
    let sol = worksheet_preview(&ws, Variant::Solution, 600).unwrap();
    assert!(sol.first().map(|p| &p.rgba) != pages.first().map(|p| &p.rgba));
    // Absurd widths are clamped, never a huge allocation.
    assert_eq!(worksheet_preview(&ws, Variant::Sheet, u32::MAX).unwrap()[0].width, 3000);
}

/// The print preview of the sheet with every task type: deterministic, the app's colours where
/// the design puts them, the solutions in coral only on the solution sheet, white margins. With
/// `AISCRAFT_SHEET_PNG_DIR` set, the first two pages of both are saved there to look at.
#[test]
fn preview_of_sheet_and_solution_shows_the_design() {
    let ws = every_type();
    let a = worksheet_preview(&ws, Variant::Sheet, 900).unwrap();
    let l = worksheet_preview(&ws, Variant::Solution, 900).unwrap();
    assert_eq!(a[0].rgba, worksheet_preview(&ws, Variant::Sheet, 900).unwrap()[0].rgba, "the same sheet renders the same");
    let count = |p: &PreviewPage, f: &dyn Fn(&[u8; 4]) -> bool| p.rgba.as_chunks::<4>().0.iter().filter(|px| f(px)).count();
    let accent = |px: &[u8; 4]| px[0] < 60 && (100..160).contains(&px[1]) && px[2] > 140;
    let coral = |px: &[u8; 4]| px[0] > 150 && px[1] < 90 && px[2] < 60;
    let dark = |px: &[u8; 4]| px[0] < 90 && px[1] < 90 && px[2] < 110;
    for (page, sol) in [(&a[0], false), (&l[0], true)] {
        assert!(count(page, &accent) > 1500, "accent badges: {}", count(page, &accent));
        assert!(count(page, &dark) > 5_000, "text: {}", count(page, &dark));
        assert_eq!(count(page, &coral) > 400, sol, "solutions in coral only on the solution sheet: {}", count(page, &coral));
    }
    let white_col = |p: &PreviewPage, x: u32| (0..p.height).all(|y| p.rgba[((y * p.width + x) * 4) as usize] > 250);
    assert!(white_col(&a[0], 20) && white_col(&a[0], a[0].width - 20), "margins stay white");
    if let Some(dir) = std::env::var_os("AISCRAFT_SHEET_PNG_DIR") {
        use craft_image_codecs::{ChannelLayout, EncodeOptions, Format, Image};
        let named = |stem: &str, pages: &[PreviewPage]| {
            pages.iter().enumerate().map(|(i, p)| (if i == 0 { format!("{stem}.png") } else { format!("{stem}-{}.png", i + 1) }, p.clone())).collect::<Vec<_>>()
        };
        for (name, p) in named("ws112-arbeitsblatt", &a).into_iter().chain(named("ws112-loesung", &l)) {
            let img = Image::from_u8(p.width, p.height, ChannelLayout::Rgba, p.rgba.clone()).unwrap();
            std::fs::write(std::path::Path::new(&dir).join(name), craft_image_codecs::encode(&img, Format::Png, &EncodeOptions::default()).unwrap()).unwrap();
        }
    }
}

#[test]
fn new_task_parts_print_on_sheet_and_solution() {
    let ws = from_value(&json!({"title": "Tiere", "tasks": [
        {"type": "categorize", "prompt": "Sortiere", "categories": [{"name": "Saeugetiere", "items": ["Wal", "Fledermaus", "Igel"]}, {"name": "Fische", "items": ["Hai"]}]},
        {"type": "cloze", "prompt": "Ergaenze", "text": "Der Wal ist ein [[Saeugetier]].", "word_bank": true, "distractors": ["Fisch"]},
        {"type": "choice", "prompt": "Welches?", "hints": ["Erster Tipp", "Zweiter Tipp"],
         "options": [{"text": "Wal", "correct": true}, {"text": "Hai", "feedback": "Der Hai atmet mit Kiemen"}]}
    ]}))
    .unwrap()
    .0;
    let a = worksheet_markdown(&ws, Variant::Sheet);
    let l = worksheet_markdown(&ws, Variant::Solution);
    // Categorize: word box and one column per group, filled only on the solution sheet.
    assert!(a.contains("| Saeugetiere | Fische |") && l.contains("| Saeugetiere | Fische |"));
    assert!(a.contains("Wörter:") && a.contains("Fledermaus") && a.contains("Hai"));
    assert!(l.contains("| Igel |  |") && !l.contains("Wörter:"));
    assert_eq!(a.lines().filter(|r| r.starts_with("| \\_")).count(), 3, "three empty rows for the largest group");
    // Word bank with the distractor on the sheet only.
    assert!(a.contains("Fisch") && a.contains("Saeugetier"));
    // Hints: the first on the sheet, all on the solution sheet; option feedback only there.
    assert!(a.contains("Tipp: Erster Tipp") && !a.contains("Zweiter Tipp"));
    assert!(l.contains("1. Erster Tipp") && l.contains("2. Zweiter Tipp"));
    assert!(l.contains("Kiemen") && !a.contains("Kiemen"));
    let pa = text(&worksheet_pdf(&ws, Variant::Sheet).unwrap());
    let pl = text(&worksheet_pdf(&ws, Variant::Solution).unwrap());
    assert!(pa.contains("Saeugetiere") && pl.contains("Saeugetiere"), "group names in the PDF");
    assert!(pa.contains("Tipp: Erster Tipp") && !pa.contains("Zweiter Tipp") && !pa.contains("Kiemen"), "{pa}");
    assert!(pl.contains("Zweiter Tipp") && pl.contains("Kiemen") && pl.contains("Igel"), "{pl}");
    for v in [Variant::Sheet, Variant::Solution] {
        assert!(worksheet_docx(&ws, v).unwrap().starts_with(b"PK"));
    }
}

#[test]
fn sheets_without_points_print_no_points() {
    let mut ws = sheet(0);
    for v in [Variant::Sheet, Variant::Solution] {
        let md = worksheet_markdown(&ws, v);
        assert!(md.contains("(1 Punkt)") && md.contains("Gesamt:"), "with points: {md}");
        let t = text(&worksheet_pdf(&ws, v).unwrap());
        assert!(t.contains("1 P.") && t.contains("Gesamt"), "{v:?}: {t}");
    }
    ws.points = false;
    for v in [Variant::Sheet, Variant::Solution] {
        let md = worksheet_markdown(&ws, v);
        assert!(!md.contains("Punkt") && !md.contains("Gesamt"), "{v:?}: {md}");
        assert!(md.contains("**1. Welcher Bruch ist größer?**"), "the task line stays");
        // The PDF (which the print preview renders) and Word say no points either.
        let t = text(&worksheet_pdf(&ws, v).unwrap());
        assert!(t.contains("größer") && !t.contains(" P.") && !t.contains("Gesamt") && !t.contains("Note"), "{v:?}: {t}");
        let docx = worksheet_docx(&ws, v).unwrap();
        assert!(docx.starts_with(b"PK"));
        let mut zip = craft_zip::Archive::open(&docx, craft_zip::Limits { max_entries: 1000, max_total_bytes: 50 << 20 }).unwrap();
        let xml = String::from_utf8(zip.read("word/document.xml", 8 << 20).unwrap().unwrap()).unwrap();
        assert!(xml.contains("größer") && !xml.contains("Punkt"), "{v:?}");
    }
    // The preview pages differ from the sheet with points (the fields are gone).
    let mut with = ws.clone();
    with.points = true;
    let a = worksheet_preview(&ws, Variant::Sheet, 600).unwrap();
    let b = worksheet_preview(&with, Variant::Sheet, 600).unwrap();
    assert!(a.first().map(|p| &p.rgba) != b.first().map(|p| &p.rgba));
}

#[test]
fn long_sheets_get_more_pages_and_tasks_stay_whole() {
    let ws = sheet(12);
    let pdf = worksheet_pdf(&ws, Variant::Sheet).unwrap();
    let count = pages(&pdf);
    assert!(count >= 3, "{count} pages");
    let t = text(&pdf);
    assert!(t.contains(&format!("Seite {count} von {count}")), "{t}");
    // No task is cut: each extra task (heading and its eight lines, shorter than a page) is on
    // one page, so every page but the first starts with a task heading.
    for page in t.split("Seite ").skip(1).filter(|p| !p.starts_with(&format!("{count} von"))) {
        let next = page.split_once('\n').map(|(_, rest)| rest.trim_start()).unwrap_or("");
        if !next.is_empty() {
            assert!(next.lines().next().is_some_and(|l| l.contains(" P.")), "a page starts with a task heading: {next:.60}");
        }
    }
    // The solution sheet has no answer lines, so it is shorter.
    assert!(pages(&worksheet_pdf(&ws, Variant::Solution).unwrap()) < count);
    // A task taller than a page still prints (it flows over the pages).
    let tall = from_value(&json!({"title": "Lang", "grade": "1", "tasks": [{"type": "free_text", "prompt": "Schreibe einen Aufsatz", "lines": 30}, {"type": "free_text", "prompt": "Noch einer", "lines": 30}]})).unwrap().0;
    let pdf = worksheet_pdf(&tall, Variant::Sheet).unwrap();
    assert!(pages(&pdf) >= 3);
    let t = text(&pdf);
    assert!(t.contains("Schreibe einen Aufsatz") && t.contains("Noch einer"));
}

#[test]
fn the_ai_note_is_in_the_footer_and_the_prompt_at_the_end() {
    let ws = sheet(0);
    let note = crate::ai_label::Note {
        line: "Erstellt mit KI (AIS.chat, Modell GPT-5), 04.12.2026".into(),
        prompt: Some("Mache ein Arbeitsblatt über Brüche".into()),
    };
    let t = text(&worksheet_pdf_noted(&ws, Variant::Sheet, Some(&note)).unwrap());
    assert!(t.contains("Erstellt mit KI (AIS.chat, Modell GPT-5), 04.12.2026."), "{t}");
    assert!(t.contains("Prompt: Mache ein Arbeitsblatt über Brüche"), "{t}");
    assert!(!text(&worksheet_pdf(&ws, Variant::Sheet).unwrap()).contains("Erstellt mit KI"));
}

#[test]
fn hostile_sheets_print_without_panicking() {
    let long = "Wort ".repeat(3000);
    let ws = from_value(&json!({"title": "x".repeat(500), "subject": "\u{0}\u{7}", "grade": "99999999999999999999", "tasks": [
        {"type": "cloze", "prompt": long, "text": "[[".repeat(50) + &"a]] ".repeat(60)},
        {"type": "choice", "prompt": "$\\frac{\\frac{\\frac{1}{2}}{3}}{4}$ \\( \\sqrt \\) $$", "options": [{"text": "😀 \u{10FFFD} \u{200b}", "correct": true}]},
        {"type": "matching", "pairs": [["", ""]]},
        {"type": "categorize", "categories": [{"name": "", "items": []}]},
        {"type": "free_text", "lines": 0}
    ]}))
    .unwrap()
    .0;
    for v in [Variant::Sheet, Variant::Solution] {
        let pdf = worksheet_pdf(&ws, v).unwrap();
        assert!(pages(&pdf) >= 1);
        let _ = text(&pdf);
    }
}
