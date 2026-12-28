//! Schedules in plain words and what a run costs (#197, as n8n Nod v0.10.11): the approval for a
//! schedule the model plans reads „Werktags um 7:00“ instead of `0 7 * * 1-5`, and a schedule
//! shows the expected tokens (and dollars, where the price is known) of one run next to the
//! month. Everything here is deterministic: no model call, nothing guessed from text.

use crate::State;
use crate::schedules::{Cron, Schedule};

const WEEKDAYS: [&str; 7] = ["Sonntag", "Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag"];
const WEEKDAYS_SHORT: [&str; 7] = ["So", "Mo", "Di", "Mi", "Do", "Fr", "Sa"];
const MONTHS: [&str; 12] = ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"];

/// One plain number of a cron field within its range.
fn num(s: &str, min: u32, max: u32) -> Option<u32> {
    s.parse::<u32>().ok().filter(|v| (min..=max).contains(v))
}

/// A list of plain numbers („1,15“), at least two.
fn list(s: &str, min: u32, max: u32) -> Option<Vec<u32>> {
    let v: Option<Vec<u32>> = s.split(',').map(|x| num(x, min, max)).collect();
    v.filter(|v| v.len() >= 2)
}

/// „a, b und c“.
fn and_list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} und {last}", rest.join(", ")),
    }
}

fn weekday(n: u32) -> &'static str {
    WEEKDAYS.get((n % 7) as usize).copied().unwrap_or("")
}

fn month(n: u32) -> &'static str {
    n.checked_sub(1).and_then(|i| MONTHS.get(i as usize)).copied().unwrap_or("")
}

/// The time of day part, and whether it repeats within a day (then „täglich“ goes unsaid).
fn time_part(m: &str, h: &str) -> Option<(String, bool)> {
    if let (Some(m), Some(h)) = (num(m, 0, 59), num(h, 0, 23)) {
        return Some((format!("um {h}:{m:02}"), false));
    }
    if let (Some(m), Some(hs)) = (num(m, 0, 59), list(h, 0, 23)) {
        let times: Vec<String> = hs.iter().map(|h| format!("{h}:{m:02}")).collect();
        return Some((format!("um {}", and_list(&times)), false));
    }
    if let Some(step) = m.strip_prefix("*/").and_then(|s| num(s, 1, 59))
        && h == "*"
    {
        return Some((if step == 1 { "jede Minute".into() } else { format!("alle {step} Minuten") }, true));
    }
    if let Some(step) = m.strip_prefix("*/").and_then(|s| num(s, 1, 59))
        && let Some((a, b)) = h.split_once('-')
        && let (Some(a), Some(b)) = (num(a, 0, 23), num(b, 0, 23))
        && a < b
    {
        let every = if step == 1 { "jede Minute".to_string() } else { format!("alle {step} Minuten") };
        return Some((format!("{every} von {a} bis {b}:59 Uhr"), true));
    }
    if m == "*" && h == "*" {
        return Some(("jede Minute".into(), true));
    }
    let m = num(m, 0, 59)?;
    let at = if m == 0 { String::new() } else { format!(" zur Minute {m}") };
    if h == "*" {
        return Some((if m == 0 { "zu jeder vollen Stunde".into() } else { format!("jede Stunde{at}") }, true));
    }
    if let Some(step) = h.strip_prefix("*/").and_then(|s| num(s, 1, 23)) {
        return Some((if step == 1 { format!("jede Stunde{at}") } else { format!("alle {step} Stunden{at}") }, true));
    }
    if let Some((a, b)) = h.split_once('-')
        && let (Some(a), Some(b)) = (num(a, 0, 23), num(b, 0, 23))
        && a < b
    {
        return Some((format!("stündlich{at} von {a} bis {b} Uhr"), true));
    }
    None
}

/// The days part: „Täglich“, „Werktags“, „Jeden Montag“, „Am 1. jedes Monats“, „Am 1. Januar“.
fn day_part(d: &str, mo: &str, w: &str) -> Option<String> {
    let in_month = match mo {
        "*" => None,
        x => Some(month(num(x, 1, 12)?)),
    };
    let days = match (d, w) {
        ("*", "*") => match in_month {
            Some(m) => return Some(format!("Täglich im {m}")),
            None => "Täglich".to_string(),
        },
        ("*", w) => {
            let w = w.replace('7', "0");
            let text = match w.as_str() {
                "1-5" => "Werktags".to_string(),
                "0,6" | "6,0" | "6-0" => "Am Wochenende".to_string(),
                x if num(x, 0, 6).is_some() => format!("Jeden {}", weekday(num(x, 0, 6)?)),
                x if x.contains('-') => {
                    let (a, b) = x.split_once('-')?;
                    format!("{} bis {}", weekday(num(a, 0, 6)?), weekday(num(b, 0, 6)?))
                }
                x => {
                    let names: Vec<String> = list(x, 0, 6)?.into_iter().map(|n| weekday(n).to_string()).collect();
                    format!("Jeden {}", and_list(&names))
                }
            };
            match in_month {
                Some(m) => format!("{text} im {m}"),
                None => text,
            }
        }
        (d, "*") => {
            let ds: Vec<String> = match num(d, 1, 31) {
                Some(n) => vec![format!("{n}.")],
                None => list(d, 1, 31)?.into_iter().map(|n| format!("{n}.")).collect(),
            };
            match in_month {
                Some(m) => format!("Am {} {m}", and_list(&ds)),
                None => format!("Am {} jedes Monats", and_list(&ds)),
            }
        }
        // Day of month and weekday together combine with OR in cron: no short sentence for it.
        _ => return None,
    };
    Some(days)
}

/// A cron rule in plain German: „Werktags um 7:00“, „Jeden Montag um 7:30“, „Alle 30 Minuten“,
/// „Am 1. jedes Monats um 8:00“. A rule this does not know a sentence for is named as it is.
pub fn rule_text(rule: &str) -> String {
    let f: Vec<&str> = rule.split_whitespace().collect();
    let sentence = match f.as_slice() {
        [m, h, d, mo, w] if Cron::parse(rule).is_ok() => time_part(m, h).and_then(|(time, repeats)| {
            let days = day_part(d, mo, w)?;
            Some(if repeats && days == "Täglich" { capitalize(&time) } else { format!("{days} {time}") })
        }),
        _ => None,
    };
    sentence.unwrap_or_else(|| format!("Nach der Regel „{}“", rule.trim().chars().take(60).collect::<String>()))
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default()
}

/// A time once, in plain words: „Einmalig am Mo, 14.12.2026 um 7:30“.
pub fn once_text(at_ms: i64) -> String {
    match crate::local_at(at_ms) {
        Some(t) => format!(
            "Einmalig am {}, {} um {}",
            WEEKDAYS_SHORT.get(t.weekday().to_sunday_zero_offset() as usize).copied().unwrap_or(""),
            crate::strftime("%d.%m.%Y", &t),
            crate::strftime("%-H:%M", &t)
        ),
        None => "Einmalig".into(),
    }
}

/// When a schedule runs, in plain words.
pub fn when_text(s: &Schedule) -> String {
    match (&s.cron, s.run_at) {
        (Some(rule), _) => rule_text(rule),
        (None, Some(at)) => once_text(at),
        (None, None) => "Ohne Termin".into(),
    }
}

/// What a run is expected to cost, and the month.
#[derive(Debug, Clone, PartialEq)]
pub struct CostEstimate {
    /// Tokens of one run (input and output).
    pub tokens_per_run: u64,
    /// From the runs so far (`Schedule::run_tokens`), not from the prompt's length.
    pub measured: bool,
    /// Runs in the next 30 days; `None` for a schedule that runs once.
    pub runs_per_month: Option<u64>,
    /// Dollars per run, where the service bills per token and the price is known.
    pub usd_per_run: Option<f64>,
}

/// Before the first run: the app's own instructions and the chat's start (about 1500 tokens),
/// the prompt (about three and a half characters a token in German) and an answer of about 700.
const BASE_TOKENS: u64 = 1500;
const ANSWER_TOKENS: u64 = 700;

impl CostEstimate {
    /// „≈ 2.300 Tokens pro Lauf (≈ 0,01 $) · ≈ 69.000 Tokens im Monat (≈ 0,30 $)“.
    pub fn text(&self) -> String {
        let mut out = format!("≈ {} Tokens pro Lauf", thousands(self.tokens_per_run));
        if let Some(usd) = self.usd_per_run {
            out.push_str(&format!(" (≈ {})", dollars(usd)));
        }
        if let Some(n) = self.runs_per_month {
            out.push_str(&format!(" · ≈ {} Tokens im Monat", thousands(self.tokens_per_run.saturating_mul(n))));
            if let Some(usd) = self.usd_per_run {
                out.push_str(&format!(" (≈ {})", dollars(usd * n as f64)));
            }
        }
        if !self.measured {
            out.push_str(", geschätzt");
        }
        out
    }
}

/// 69000 → „69.000“.
fn thousands(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(ch);
    }
    out
}

/// 0.0123 → „0,01 $“; below a cent „< 0,01 $“.
fn dollars(usd: f64) -> String {
    if usd > 0.0 && usd < 0.005 { "< 0,01 $".into() } else { format!("{usd:.2} $").replace('.', ",") }
}

/// Runs of a cron rule in the 30 days from `from_ms`: runs per day times the days it fires on.
pub fn runs_in_30_days(rule: &str, from_ms: i64) -> Option<u64> {
    let cron = Cron::parse(rule).ok()?;
    let start = crate::local_at(from_ms)?.date();
    let days = (0..30_i64).filter_map(|i| start.checked_add(jiff::Span::new().days(i)).ok()).filter(|d| cron.fires_on(d)).count() as u64;
    Some(days.saturating_mul(cron.runs_per_day()))
}

/// The expected cost of a schedule's run: measured from its runs so far, else estimated from its
/// prompt. Dollars only for services that bill per token with a known price, as in
/// Einstellungen › Nutzung.
pub fn estimate(state: &State, s: &Schedule, now: i64) -> CostEstimate {
    let guess = BASE_TOKENS
        + (s.prompt.chars().count() as u64 * 2 / 7)
        + if s.watch { s.last_result.as_deref().map_or(0, |r| r.chars().count() as u64 * 2 / 7) } else { 0 }
        + ANSWER_TOKENS;
    let (tokens, measured) = match s.run_tokens {
        Some(t) if t > 0 => (t, true),
        _ => (guess, false),
    };
    let usd_per_run = state
        .backend(&s.backend_id)
        .filter(|b| aiscraft_core::speaks_anthropic(b.config.kind, &s.model_id))
        .and_then(|_| crate::usage::price(&s.model_id))
        // A run is mostly input: count two thirds input, one third output.
        .map(|(i, o)| (tokens as f64 * (2.0 * i + o) / 3.0) / 1e6);
    CostEstimate { tokens_per_run: tokens, measured, runs_per_month: s.cron.as_deref().and_then(|r| runs_in_30_days(r, now)), usd_per_run }
}

/// What a schedule's approval says may happen (#197, as Nod): the yes saves a schedule that
/// reads and drafts; sending, booking or changing something still needs the owner's own words
/// when it happens (and a schedule's run refuses it, `tools::prepare`: nobody is there).
pub const APPROVAL_SCOPE: &str =
    "Der Zeitplan darf lesen und Entwürfe schreiben. Senden, Buchen, Löschen oder Ändern macht er nicht: Das braucht deine eigene Bitte, wenn du dabei bist.";

/// The approval card of a schedule the model plans, in plain words (#197): title, when, cost.
/// The yes still covers exactly the arguments.
pub(crate) fn approval_highlights(c: &crate::Ctx, args: &serde_json::Value) -> Vec<crate::Highlight> {
    let get = |k: &str| args.get(k).and_then(serde_json::Value::as_str).map(str::trim).filter(|v| !v.is_empty());
    let now = crate::now_ms();
    let state = c.state();
    let (backend_id, model_id) = state.background_model().unwrap_or_else(|| (state.selection.backend_id.clone(), state.selection.model_id.clone()));
    let cron = get("cron").map(str::to_string);
    let run_at = if cron.is_none() { get("at").and_then(|w| crate::schedules::parse_when(w, now)) } else { None };
    let s = Schedule {
        id: String::new(),
        title: get("title").unwrap_or("").chars().take(120).collect(),
        prompt: get("prompt").unwrap_or("").to_string(),
        cron,
        run_at,
        backend_id,
        model_id,
        conversation_id: None,
        watch: args.get("watch").and_then(serde_json::Value::as_bool).unwrap_or(false),
        enabled: true,
        last_run: None,
        last_result: None,
        created_at: now,
        issue: None,
        missed_until: None,
        run_tokens: None,
        paused: None,
        signed_out: None,
    };
    let clean = |v: &str| crate::highlights::clean(v);
    let mut out = Vec::new();
    if !s.title.is_empty() {
        out.push(crate::Highlight { label: "Titel".into(), value: clean(&s.title) });
    }
    let when = match (&s.cron, s.run_at, get("at")) {
        (None, None, Some(w)) => format!("„{}“ (nicht verstanden)", clean(w)),
        _ => when_text(&s),
    };
    out.push(crate::Highlight { label: "Wann".into(), value: when });
    out.push(crate::Highlight { label: "Kosten".into(), value: estimate(&state, &s, now).text() });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn common_rules_read_as_sentences() {
        for (rule, want) in [
            ("0 7 * * 1-5", "Werktags um 7:00"),
            ("30 7 * * 1", "Jeden Montag um 7:30"),
            ("0 7 * * 7", "Jeden Sonntag um 7:00"),
            ("0 8 * * 1,3", "Jeden Montag und Mittwoch um 8:00"),
            ("0 9 * * 6,0", "Am Wochenende um 9:00"),
            ("0 18 * * 1-3", "Montag bis Mittwoch um 18:00"),
            ("0 8 1 * *", "Am 1. jedes Monats um 8:00"),
            ("0 8 1,15 * *", "Am 1. und 15. jedes Monats um 8:00"),
            ("0 3 1 1 *", "Am 1. Januar um 3:00"),
            ("15 6 * * *", "Täglich um 6:15"),
            ("0 7,12 * * 1-5", "Werktags um 7:00 und 12:00"),
            ("*/30 * * * *", "Alle 30 Minuten"),
            ("*/30 * * * 1-5", "Werktags alle 30 Minuten"),
            ("0 * * * *", "Zu jeder vollen Stunde"),
            ("0 */2 * * *", "Alle 2 Stunden"),
            ("0 8-16 * * 1-5", "Werktags stündlich von 8 bis 16 Uhr"),
            ("*/30 7-15 * * 1-5", "Werktags alle 30 Minuten von 7 bis 15:59 Uhr"),
            ("0 7 * 12 *", "Täglich im Dezember um 7:00"),
        ] {
            assert_eq!(rule_text(rule), want, "{rule}");
        }
    }

    #[test]
    fn unusual_or_hostile_rules_are_named_as_they_are() {
        assert_eq!(rule_text("0 7 1 * 1"), "Nach der Regel „0 7 1 * 1“");
        assert_eq!(rule_text("5-10/2 7 * * *"), "Nach der Regel „5-10/2 7 * * *“");
        assert!(rule_text("kaputt").starts_with("Nach der Regel"));
        assert!(rule_text(&"9".repeat(500)).chars().count() < 90);
        assert_eq!(rule_text("0 25 * * *"), "Nach der Regel „0 25 * * *“");
    }

    #[test]
    fn runs_per_month_and_the_cost_text() {
        let now = jiff::civil::date(2026, 12, 14)
            .at(6, 0, 0, 0)
            .to_zoned_datetime(jiff::tz::TimeZone::system())
            .map(|t| t.timestamp().as_millisecond())
            .unwrap_or_default();
        // 14 Dec 2026 is a Monday: 30 days hold 22 weekdays (incl. the holidays; cron knows none).
        assert_eq!(runs_in_30_days("0 7 * * 1-5", now), Some(22));
        assert_eq!(runs_in_30_days("*/30 * * * *", now), Some(30 * 48));
        assert_eq!(runs_in_30_days("0 7 * * 1", now), Some(5));
        let e = CostEstimate { tokens_per_run: 2300, measured: true, runs_per_month: Some(30), usd_per_run: Some(0.01) };
        assert_eq!(e.text(), "≈ 2.300 Tokens pro Lauf (≈ 0,01 $) · ≈ 69.000 Tokens im Monat (≈ 0,30 $)");
        let once = CostEstimate { tokens_per_run: 2300, measured: false, runs_per_month: None, usd_per_run: None };
        assert_eq!(once.text(), "≈ 2.300 Tokens pro Lauf, geschätzt");
        assert_eq!(dollars(0.001), "< 0,01 $");
        assert_eq!(thousands(1_234_567), "1.234.567");
    }
}
