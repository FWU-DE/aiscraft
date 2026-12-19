//! Answer cards (#150): the model shows a list, a comparison, a schedule or a choice as a card,
//! written as JSON in a fenced block (```` ```aiscraft-card ````).
//!
//! The format is small and strictly checked: unknown fields, unknown card types, empty or too
//! long texts, control characters and too many rows make the block invalid, and an invalid block
//! stays the code block it is. Links are kept as text; only http(s) and mailto addresses become
//! links ([`safe_link`]).
//!
//! A card is model output, never the owner's words. A choice card counts as answered only when
//! a later owner message is exactly one of its options ([`answered`]).

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The fence language of a card.
pub const CARD_LANGUAGE: &str = "aiscraft-card";
/// A card block larger than this is not parsed.
pub const MAX_CARD_BYTES: usize = 16 * 1024;
/// Most rows of a list or a schedule.
pub const MAX_ITEMS: usize = 20;
/// Most columns of a comparison.
pub const MAX_COLUMNS: usize = 4;
/// Most rows (attributes) of a comparison.
pub const MAX_COMPARE_ROWS: usize = 12;
/// Fewest and most options of a choice.
pub const MIN_OPTIONS: usize = 2;
pub const MAX_OPTIONS: usize = 6;
/// Most characters of a card's or a row's title.
pub const MAX_TITLE: usize = 120;
/// Most characters of a short detail.
pub const MAX_DETAIL: usize = 300;
/// Most characters of an option, a column, a comparison value or a time.
pub const MAX_LABEL: usize = 80;
/// Most characters of a link.
pub const MAX_LINK: usize = 500;

/// One card.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Card {
    List(ListCard),
    Comparison(ComparisonCard),
    Schedule(ScheduleCard),
    Choice(ChoiceCard),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListCard {
    #[serde(default, rename = "type", skip_serializing)]
    kind: String,
    #[serde(default)]
    pub title: String,
    pub items: Vec<ListItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListItem {
    pub title: String,
    #[serde(default)]
    pub detail: String,
    /// As the model wrote it; see [`safe_link`].
    #[serde(default)]
    pub link: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComparisonCard {
    #[serde(default, rename = "type", skip_serializing)]
    kind: String,
    #[serde(default)]
    pub title: String,
    /// What is compared („Variante A“, „Variante B“).
    pub columns: Vec<String>,
    /// One attribute per row, one value per column.
    pub rows: Vec<CompareRow>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CompareRow {
    pub label: String,
    pub values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScheduleCard {
    #[serde(default, rename = "type", skip_serializing)]
    kind: String,
    #[serde(default)]
    pub title: String,
    pub items: Vec<Slot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Slot {
    /// „08:00–08:10“, „5 min“, „Stunde 2“.
    pub time: String,
    pub title: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceCard {
    #[serde(default, rename = "type", skip_serializing)]
    kind: String,
    /// The question.
    #[serde(default)]
    pub title: String,
    pub options: Vec<ChoiceOption>,
    /// Several options may be picked together (#225, Nod 0.10.17); they go out as one message,
    /// one option per line.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multiple: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChoiceOption {
    /// What the owner's message says when they pick this option.
    pub label: String,
    #[serde(default)]
    pub detail: String,
}

impl Card {
    pub fn title(&self) -> &str {
        match self {
            Card::List(c) => &c.title,
            Card::Comparison(c) => &c.title,
            Card::Schedule(c) => &c.title,
            Card::Choice(c) => &c.title,
        }
    }

    /// The options, for a choice card.
    pub fn options(&self) -> Option<&[ChoiceOption]> {
        match self {
            Card::Choice(c) => Some(&c.options),
            _ => None,
        }
    }
}

/// Parse and check one card block. The error says in German what is wrong.
pub fn parse(src: &str) -> Result<Card, String> {
    if src.len() > MAX_CARD_BYTES {
        return Err(format!("Karte zu groß (höchstens {} KB)", MAX_CARD_BYTES / 1024));
    }
    let v: Value = serde_json::from_str(src.trim()).map_err(|e| format!("Karte ist kein gültiges JSON: {e}"))?;
    let kind = v.get("type").and_then(Value::as_str).ok_or("Karte ohne \"type\"")?.to_string();
    let bad = |e: serde_json::Error| format!("Karte „{kind}“: {e}");
    let card = match kind.as_str() {
        "list" | "liste" => Card::List(serde_json::from_value(v).map_err(bad)?),
        "comparison" | "vergleich" => Card::Comparison(serde_json::from_value(v).map_err(bad)?),
        "schedule" | "timeline" | "zeitplan" => Card::Schedule(serde_json::from_value(v).map_err(bad)?),
        "choice" | "auswahl" => Card::Choice(serde_json::from_value(v).map_err(bad)?),
        other => return Err(format!("Unbekannte Kartenart „{}“ (list, comparison, schedule, choice)", cut(other, 40))),
    };
    check(&card)?;
    Ok(card)
}

fn cut(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// A text of one line: no control characters, at most `max` characters, not empty when `required`.
fn line(what: &str, s: &str, max: usize, required: bool) -> Result<(), String> {
    if required && s.trim().is_empty() {
        return Err(format!("{what} fehlt"));
    }
    if s.chars().count() > max {
        return Err(format!("{what} ist zu lang (höchstens {max} Zeichen)"));
    }
    if s.chars().any(char::is_control) {
        return Err(format!("{what} enthält Steuerzeichen oder Zeilenumbrüche"));
    }
    Ok(())
}

fn count(what: &str, n: usize, min: usize, max: usize) -> Result<(), String> {
    if n < min {
        return Err(format!("{what}: mindestens {min}"));
    }
    if n > max {
        return Err(format!("{what}: höchstens {max}"));
    }
    Ok(())
}

fn check(card: &Card) -> Result<(), String> {
    line("Titel", card.title(), MAX_TITLE, false)?;
    match card {
        Card::List(c) => {
            count("Einträge", c.items.len(), 1, MAX_ITEMS)?;
            for i in &c.items {
                line("Eintrag", &i.title, MAX_TITLE, true)?;
                line("Beschreibung", &i.detail, MAX_DETAIL, false)?;
                line("Link", &i.link, MAX_LINK, false)?;
            }
        }
        Card::Comparison(c) => {
            count("Spalten", c.columns.len(), 2, MAX_COLUMNS)?;
            count("Zeilen", c.rows.len(), 1, MAX_COMPARE_ROWS)?;
            for col in &c.columns {
                line("Spalte", col, MAX_LABEL, true)?;
            }
            for r in &c.rows {
                line("Merkmal", &r.label, MAX_LABEL, true)?;
                if r.values.len() != c.columns.len() {
                    return Err(format!("Merkmal „{}“: {} Werte für {} Spalten", cut(&r.label, 40), r.values.len(), c.columns.len()));
                }
                for v in &r.values {
                    line("Wert", v, MAX_LABEL, false)?;
                }
            }
        }
        Card::Schedule(c) => {
            count("Einträge", c.items.len(), 1, MAX_ITEMS)?;
            for s in &c.items {
                line("Zeit", &s.time, MAX_LABEL, true)?;
                line("Eintrag", &s.title, MAX_TITLE, true)?;
                line("Beschreibung", &s.detail, MAX_DETAIL, false)?;
            }
        }
        Card::Choice(c) => {
            count("Optionen", c.options.len(), MIN_OPTIONS, MAX_OPTIONS)?;
            for (k, o) in c.options.iter().enumerate() {
                line("Option", &o.label, MAX_LABEL, true)?;
                line("Beschreibung", &o.detail, MAX_DETAIL, false)?;
                if c.options.iter().take(k).any(|p| p.label.trim() == o.label.trim()) {
                    return Err(format!("Option „{}“ kommt doppelt vor", cut(&o.label, 40)));
                }
            }
        }
    }
    Ok(())
}

/// The address to open, for http(s) and mailto links only; anything else (`javascript:`,
/// `file:`, relative paths, addresses with spaces) is shown as plain text.
pub fn safe_link(link: &str) -> Option<&str> {
    let l = link.trim();
    if l.is_empty() || l.len() > MAX_LINK || l.chars().any(|c| c.is_whitespace() || c.is_control() || c == '<' || c == '>' || c == '"') {
        return None;
    }
    let lower = l.to_ascii_lowercase();
    let host = if let Some(rest) = lower.strip_prefix("https://").or_else(|| lower.strip_prefix("http://")) {
        rest.split(['/', '?', '#']).next().unwrap_or("")
    } else if let Some(rest) = lower.strip_prefix("mailto:") {
        rest.split('?').next().filter(|a| a.contains('@')).unwrap_or("")
    } else {
        ""
    };
    (!host.is_empty() && !host.starts_with('@')).then_some(l)
}

/// Which option a later owner message picked: the first of `later_owner_messages` that is
/// exactly an option (spaces around it ignored). Only the owner's own messages may be passed.
pub fn answered<'a>(options: &[ChoiceOption], later_owner_messages: impl IntoIterator<Item = &'a str>) -> Option<usize> {
    later_owner_messages.into_iter().find_map(|m| options.iter().position(|o| o.label.trim() == m.trim()))
}

/// The owner's message for these picks: the labels in the card's order, one per line.
/// `None` when a pick is out of range, nothing is picked, or a single choice gets several.
pub fn pick_message(card: &ChoiceCard, picks: &[usize]) -> Option<String> {
    let mut picks: Vec<usize> = picks.to_vec();
    picks.sort_unstable();
    picks.dedup();
    if picks.is_empty() || (!card.multiple && picks.len() > 1) {
        return None;
    }
    let labels: Option<Vec<&str>> = picks.iter().map(|k| card.options.get(*k).map(|o| o.label.trim())).collect();
    Some(labels?.join("\n"))
}

/// Which options a later owner message picked: the first message that is exactly one option, or
/// for a card with `multiple`, one option per line (each once). Empty when none did. Only the
/// owner's own messages may be passed.
pub fn answered_all<'a>(card: &ChoiceCard, later_owner_messages: impl IntoIterator<Item = &'a str>) -> Vec<usize> {
    for m in later_owner_messages {
        if let Some(k) = card.options.iter().position(|o| o.label.trim() == m.trim()) {
            return vec![k];
        }
        if !card.multiple {
            continue;
        }
        let lines: Vec<&str> = m.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        let picks: Option<Vec<usize>> = lines.iter().map(|l| card.options.iter().position(|o| o.label.trim() == *l)).collect();
        if let Some(mut picks) = picks.filter(|p| !p.is_empty()) {
            let n = picks.len();
            picks.sort_unstable();
            picks.dedup();
            if picks.len() == n {
                return picks;
            }
        }
    }
    Vec::new()
}

/// A card block in a text: (start of the opening line, end of the closing line, body).
fn card_blocks(text: &str) -> Vec<(usize, usize, &str)> {
    let mut out = Vec::new();
    let mut pos = 0;
    let line_end = |from: usize| text.get(from..).and_then(|r| r.find('\n')).map(|i| from + i + 1).unwrap_or(text.len());
    while pos < text.len() {
        let le = line_end(pos);
        let line = text.get(pos..le).unwrap_or("");
        let Some((c, n, lang)) = fence_open(line) else {
            pos = le;
            continue;
        };
        // Find the closing fence; an unclosed one (still streaming) ends the search.
        let mut q = le;
        let mut close = None;
        while q < text.len() {
            let qe = line_end(q);
            let t = text.get(q..qe).unwrap_or("").trim();
            if t.chars().take_while(|x| *x == c).count() >= n && t.chars().all(|x| x == c) {
                close = Some((q, qe));
                break;
            }
            q = qe;
        }
        let Some((cs, ce)) = close else { break };
        if lang == CARD_LANGUAGE {
            out.push((pos, ce, text.get(le..cs).unwrap_or("")));
        }
        pos = ce;
    }
    out
}

fn fence_open(line: &str) -> Option<(char, usize, &str)> {
    let indent = line.len() - line.trim_start_matches(' ').len();
    if indent > 3 {
        return None;
    }
    let t = line.trim_start_matches(' ');
    let c = t.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let n = t.chars().take_while(|x| *x == c).count();
    if n < 3 {
        return None;
    }
    let lang = t.get(n..)?.trim();
    if c == '`' && lang.contains('`') {
        return None;
    }
    Some((c, n, lang.split_whitespace().next().unwrap_or("")))
}

/// The valid cards of an answer, in order.
pub fn cards(text: &str) -> Vec<Card> {
    card_blocks(text).into_iter().filter_map(|(_, _, body)| parse(body).ok()).collect()
}

/// The choice cards of an answer, in order.
pub fn choices(text: &str) -> Vec<ChoiceCard> {
    cards(text)
        .into_iter()
        .filter_map(|c| match c {
            Card::Choice(c) => Some(c),
            _ => None,
        })
        .collect()
}

/// The answer with each valid card block written as readable Markdown (exports); invalid blocks
/// stay as they are.
pub fn with_cards_as_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for (start, end, body) in card_blocks(text) {
        if let Ok(card) = parse(body) {
            out.push_str(text.get(last..start).unwrap_or(""));
            out.push_str(&to_markdown(&card));
            last = end;
        }
    }
    out.push_str(text.get(last..).unwrap_or(""));
    out
}

/// Text for Markdown: characters that would format or link escaped.
fn md(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.trim().chars() {
        if "\\`*_[]<>|#".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn with_detail(head: String, detail: &str) -> String {
    if detail.trim().is_empty() { head } else { format!("{head} – {}", md(detail)) }
}

/// One card as Markdown.
pub fn to_markdown(card: &Card) -> String {
    let mut out = String::new();
    if !card.title().trim().is_empty() {
        out.push_str(&format!("**{}**\n\n", md(card.title())));
    }
    match card {
        Card::List(c) => {
            for i in &c.items {
                let mut row = with_detail(format!("- **{}**", md(&i.title)), &i.detail);
                match safe_link(&i.link) {
                    Some(url) => row.push_str(&format!(" ({url})")),
                    None if !i.link.trim().is_empty() => row.push_str(&format!(" ({})", md(&i.link))),
                    None => {}
                }
                out.push_str(&row);
                out.push('\n');
            }
        }
        Card::Comparison(c) => {
            out.push_str(&format!("| | {} |\n", c.columns.iter().map(|x| md(x)).collect::<Vec<_>>().join(" | ")));
            out.push_str(&format!("|---|{}\n", "---|".repeat(c.columns.len())));
            for r in &c.rows {
                out.push_str(&format!("| **{}** | {} |\n", md(&r.label), r.values.iter().map(|x| md(x)).collect::<Vec<_>>().join(" | ")));
            }
        }
        Card::Schedule(c) => {
            for s in &c.items {
                out.push_str(&with_detail(format!("- **{}** {}", md(&s.time), md(&s.title)), &s.detail));
                out.push('\n');
            }
        }
        Card::Choice(c) => {
            out.push_str(if c.multiple { "_Zur Auswahl (mehrere möglich):_\n\n" } else { "_Zur Auswahl:_\n\n" });
            for (k, o) in c.options.iter().enumerate() {
                out.push_str(&with_detail(format!("{}. {}", k + 1, md(&o.label)), &o.detail));
                out.push('\n');
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str =
        r#"{"type":"list","title":"Material","items":[{"title":"Arbeitsblatt","detail":"zwei Seiten","link":"https://example.org/a"},{"title":"Video"}]}"#;
    const CHOICE: &str = r#"{"type":"choice","title":"Welche Niveaustufe?","options":[{"label":"Grundlegend"},{"label":"Erweitert","detail":"mit Transfer"}]}"#;

    #[test]
    fn valid_cards_of_every_kind() {
        let Card::List(l) = parse(LIST).unwrap() else { panic!() };
        assert_eq!(l.items.len(), 2);
        assert_eq!(l.title, "Material");
        let cmp = r#"{"type":"comparison","columns":["A","B"],"rows":[{"label":"Dauer","values":["45 min","90 min"]}]}"#;
        assert!(matches!(parse(cmp), Ok(Card::Comparison(_))));
        let sched = r#"{"type":"zeitplan","title":"Stunde","items":[{"time":"08:00–08:10","title":"Einstieg","detail":"Bild zeigen"}]}"#;
        assert!(matches!(parse(sched), Ok(Card::Schedule(_))));
        let Card::Choice(c) = parse(CHOICE).unwrap() else { panic!() };
        assert_eq!(c.options.get(1).map(|o| o.label.as_str()), Some("Erweitert"));
    }

    #[test]
    fn invalid_cards_are_refused_with_a_reason() {
        for bad in [
            "",
            "nicht json",
            "[]",
            r#"{"items":[]}"#,
            r#"{"type":"bild","items":[]}"#,
            r#"{"type":"list","items":[]}"#,
            r#"{"type":"list","items":[{"title":""}]}"#,
            r#"{"type":"list","items":[{"title":"x","farbe":"rot"}]}"#,
            r#"{"type":"list","items":[{"title":"a\nb"}]}"#,
            r#"{"type":"list","items":[{"title":"x"}],"extra":1}"#,
            r#"{"type":"choice","options":[{"label":"nur eine"}]}"#,
            r#"{"type":"choice","options":[{"label":"A"},{"label":" A "}]}"#,
            r#"{"type":"comparison","columns":["A","B"],"rows":[{"label":"x","values":["1"]}]}"#,
            r#"{"type":"comparison","columns":["A"],"rows":[{"label":"x","values":["1"]}]}"#,
            r#"{"type":"schedule","items":[{"title":"ohne Zeit"}]}"#,
            r#"{"type":"list","items":[{"title":7}]}"#,
        ] {
            let e = parse(bad).expect_err(bad);
            assert!(!e.is_empty(), "{bad}");
        }
    }

    #[test]
    fn several_options_go_out_one_per_line() {
        let Card::Choice(multi) =
            parse(r#"{"type":"choice","title":"Welche Fächer?","multiple":true,"options":[{"label":"Mathe"},{"label":"Deutsch"},{"label":"Kunst"}]}"#).unwrap()
        else {
            panic!("a choice")
        };
        assert!(multi.multiple);
        assert_eq!(pick_message(&multi, &[2, 0, 2]).as_deref(), Some("Mathe\nKunst"), "card order, each once");
        assert_eq!(pick_message(&multi, &[]), None);
        assert_eq!(pick_message(&multi, &[7]), None);
        assert_eq!(answered_all(&multi, ["Mathe\nKunst"]), vec![0, 2]);
        assert_eq!(answered_all(&multi, [" Deutsch "]), vec![1]);
        assert!(answered_all(&multi, ["Mathe\nMathe", "Mathe und Kunst", "Mathe\nSport"]).is_empty());
        let Card::Choice(single) = parse(r#"{"type":"choice","options":[{"label":"Ja"},{"label":"Nein"}]}"#).unwrap() else { panic!("a choice") };
        assert!(!single.multiple);
        assert_eq!(pick_message(&single, &[0, 1]), None, "one option only");
        assert_eq!(pick_message(&single, &[1]).as_deref(), Some("Nein"));
        assert!(answered_all(&single, ["Ja\nNein"]).is_empty());
        assert_eq!(answered_all(&single, ["Ja"]), vec![0]);
        assert!(to_markdown(&Card::Choice(multi)).contains("mehrere möglich"));
    }

    #[test]
    fn hostile_sizes_are_refused_without_a_panic() {
        let huge = format!(r#"{{"type":"list","items":[{{"title":"{}"}}]}}"#, "x".repeat(MAX_CARD_BYTES));
        assert!(parse(&huge).unwrap_err().contains("zu groß"));
        let long = format!(r#"{{"type":"list","items":[{{"title":"{}"}}]}}"#, "ü".repeat(MAX_TITLE + 1));
        assert!(parse(&long).unwrap_err().contains("zu lang"));
        let rows = (0..=MAX_ITEMS).map(|i| format!(r#"{{"title":"{i}"}}"#)).collect::<Vec<_>>().join(",");
        assert!(parse(&format!(r#"{{"type":"list","items":[{rows}]}}"#)).unwrap_err().contains("höchstens"));
        let opts = (0..=MAX_OPTIONS).map(|i| format!(r#"{{"label":"{i}"}}"#)).collect::<Vec<_>>().join(",");
        assert!(parse(&format!(r#"{{"type":"choice","options":[{opts}]}}"#)).is_err());
        let cols = (0..=MAX_COLUMNS).map(|i| format!("\"{i}\"")).collect::<Vec<_>>().join(",");
        assert!(parse(&format!(r#"{{"type":"comparison","columns":[{cols}],"rows":[]}}"#)).is_err());
        // Deep nesting is refused by the JSON parser's own limit, not by the stack.
        let deep = format!("{}{}", "[".repeat(5000), "]".repeat(5000));
        assert!(parse(&deep).is_err());
        assert!(parse(&"{\"type\":\"list\",\"items\":[".repeat(1000)).is_err());
    }

    #[test]
    fn only_web_and_mail_links_are_links() {
        assert_eq!(safe_link("https://example.org/a?b=1"), Some("https://example.org/a?b=1"));
        assert_eq!(safe_link(" HTTP://Example.org "), Some("HTTP://Example.org"));
        assert_eq!(safe_link("mailto:sekretariat@schule.de"), Some("mailto:sekretariat@schule.de"));
        for bad in [
            "javascript:alert(1)",
            "JaVaScRiPt:alert(1)",
            "file:///C:/Windows",
            "data:text/html,<b>x</b>",
            "/relativ",
            "https://",
            "https:///pfad",
            "https://exa mple.org",
            "mailto:",
            "mailto:@x",
            "ftp://example.org",
            "",
        ] {
            assert_eq!(safe_link(bad), None, "{bad}");
        }
        // A bad link does not break the card: it is shown as text.
        let card = r#"{"type":"list","items":[{"title":"x","link":"javascript:alert(1)"}]}"#;
        let c = parse(card).unwrap();
        let md = to_markdown(&c);
        assert!(md.contains("javascript:alert(1)") && !md.contains("](javascript"), "{md}");
    }

    #[test]
    fn a_choice_is_answered_only_by_an_exact_owner_message() {
        let Card::Choice(c) = parse(CHOICE).unwrap() else { panic!() };
        assert_eq!(answered(&c.options, ["Erweitert"]), Some(1));
        assert_eq!(answered(&c.options, ["  Grundlegend\n"]), Some(0));
        assert_eq!(answered(&c.options, ["erweitert", "Erweitert bitte"]), None);
        assert_eq!(answered(&c.options, []), None);
        assert_eq!(answered(&c.options, ["Etwas anderes", "Grundlegend"]), Some(0));
    }

    #[test]
    fn blocks_in_an_answer_and_markdown_for_exports() {
        let text = format!("Hier:\n\n```aiscraft-card\n{LIST}\n```\n\n```aiscraft-card\nkaputt\n```\n\n~~~aiscraft-card\n{CHOICE}\n~~~\nEnde");
        assert_eq!(cards(&text).len(), 2);
        assert_eq!(choices(&text).len(), 1);
        let md = with_cards_as_markdown(&text);
        assert!(md.contains("- **Arbeitsblatt** – zwei Seiten (https://example.org/a)"), "{md}");
        assert!(md.contains("```aiscraft-card\nkaputt\n```"), "invalid blocks stay: {md}");
        assert!(md.contains("1. Grundlegend\n2. Erweitert – mit Transfer"), "{md}");
        assert!(md.starts_with("Hier:") && md.ends_with("Ende"));
        // Still streaming: no card yet.
        assert!(cards("```aiscraft-card\n{\"type\":").is_empty());
        let cmp = r#"{"type":"comparison","columns":["A","B|C"],"rows":[{"label":"Dauer","values":["45","90"]}]}"#;
        let md = to_markdown(&parse(cmp).unwrap());
        assert!(md.contains("| | A | B\\|C |\n|---|---|---|\n| **Dauer** | 45 | 90 |"), "{md}");
    }
}
