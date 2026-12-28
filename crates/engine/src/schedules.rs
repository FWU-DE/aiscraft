//! Schedules, page watches and check-ins (as in n8n's Nod).
//!
//! A schedule sends its prompt on a cron rule (five fields, local time) or once at a time. The
//! answer goes into the schedule's own chat, or for a check-in the model planned itself
//! ("I'll look again on Friday") into the chat it came from. A watch only reports when the
//! answer changed. Schedules run without a person present: tools that need a yes are refused.
//! Like Nod, they only run while AIS.ChatCraft runs.

use std::time::Duration;

use aiscraft_core::{Conversation, Error, ErrorKind, Result, Role};
use jiff::civil::{Date, DateTime as Wall, Time};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::{opt_str, req_str};
use crate::{Ctx, NoticeAction, NoticeLevel, new_id, now_ms};

const KEY: &str = "schedules";
pub const NO_CHANGE: &str = "KEINE_ÄNDERUNG";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Schedule {
    pub id: String,
    pub title: String,
    pub prompt: String,
    /// Five-field cron rule in local time, e.g. "0 7 * * 1-5".
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cron: Option<String>,
    /// Run once at this time (ms since epoch).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_at: Option<i64>,
    pub backend_id: String,
    pub model_id: String,
    /// Where answers go; created on the first run when empty.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    /// Only report when the answer differs from the last one.
    #[serde(default)]
    pub watch: bool,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_run: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_result: Option<String>,
    pub created_at: i64,
    /// Why the last run did not happen or failed (#194), in one sentence; gone after a run
    /// that went well.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub issue: Option<RunIssue>,
    /// The latest missed run time already reported, so a missed run is told once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub missed_until: Option<i64>,
    /// Tokens a run took so far (#197), averaged over the runs: the cost shown next to it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run_tokens: Option<u64>,
    /// Why it is paused (#227, as Nod v0.11.1): its instructions are empty or break off. It does
    /// not run until the owner checks and saves them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paused: Option<String>,
    /// The service whose sign-in was missing on the last run, already told (as Nod v0.11.4):
    /// until it is back, runs are skipped without another message. Gone after a run that worked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub signed_out: Option<String>,
}

/// A run that did not happen or failed (#194), as Nod says it: what and why, in one sentence.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunIssue {
    pub at: i64,
    pub text: String,
}

/// Whether a schedule's instructions are incomplete (#227): empty, or they break off (end in
/// „…“, a colon or comma, „und“/„oder“, or leave a bracket or quote open). Why, in one sentence.
pub fn incomplete(prompt: &str) -> Option<&'static str> {
    let p = prompt.trim();
    if p.is_empty() {
        return Some("Der Auftrag ist leer.");
    }
    let count = |c: char| p.chars().filter(|x| *x == c).count();
    if count('(') > count(')') || count('[') > count(']') || count('„') > count('“') || count('"') % 2 == 1 {
        return Some("Im Auftrag ist eine Klammer oder ein Anführungszeichen nicht geschlossen; vermutlich ist er abgeschnitten.");
    }
    let last_word = p.rsplit(char::is_whitespace).next().unwrap_or("").to_lowercase();
    if p.ends_with('…')
        || p.ends_with("...")
        || p.ends_with([':', ',', ';', '-', '–'])
        || ["und", "oder", "sowie", "dass", "weil"].contains(&last_word.as_str())
    {
        return Some("Der Auftrag bricht mitten im Satz ab; vermutlich ist er abgeschnitten.");
    }
    None
}

/// What „Geplant“ says about a paused schedule.
fn paused_text(why: &str) -> String {
    format!("Pausiert: {why} Prüfe den Auftrag und speichere ihn, dann läuft der Zeitplan weiter.")
}

fn yes() -> bool {
    true
}

// ---- cron -----------------------------------------------------------------------------------

/// One cron field as the set of allowed values.
fn field(spec: &str, min: u32, max: u32) -> Result<Vec<u32>> {
    let mut out = Vec::new();
    for part in spec.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((r, s)) => (r, s.parse::<u32>().map_err(|_| Error::invalid(format!("Cron: Schritt {s:?}")))?),
            None => (part, 1),
        };
        if step == 0 {
            return Err(Error::invalid("Cron: Schritt 0"));
        }
        let (lo, hi) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            (a.parse().map_err(|_| Error::invalid(format!("Cron: {a:?}")))?, b.parse().map_err(|_| Error::invalid(format!("Cron: {b:?}")))?)
        } else {
            let v: u32 = range.parse().map_err(|_| Error::invalid(format!("Cron: {range:?}")))?;
            (v, if part.contains('/') { max } else { v })
        };
        if lo < min || hi > max || lo > hi {
            return Err(Error::invalid(format!("Cron: {part} liegt außerhalb von {min}–{max}")));
        }
        out.extend((lo..=hi).step_by(step as usize));
    }
    Ok(out)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cron {
    minutes: Vec<u32>,
    hours: Vec<u32>,
    days: Vec<u32>,
    months: Vec<u32>,
    weekdays: Vec<u32>,
    any_day: bool,
    any_weekday: bool,
}

impl Cron {
    pub fn parse(rule: &str) -> Result<Self> {
        let f: Vec<&str> = rule.split_whitespace().collect();
        let [m, h, d, mo, w] = f.as_slice() else { return Err(Error::invalid("Cron braucht fünf Felder: Minute Stunde Tag Monat Wochentag")) };
        let mut weekdays = field(w, 0, 7)?;
        for x in weekdays.iter_mut() {
            if *x == 7 {
                *x = 0; // Sunday is 0 and 7
            }
        }
        Ok(Self {
            minutes: field(m, 0, 59)?,
            hours: field(h, 0, 23)?,
            days: field(d, 1, 31)?,
            months: field(mo, 1, 12)?,
            weekdays,
            any_day: *d == "*",
            any_weekday: *w == "*",
        })
    }

    /// Does the rule fire in this minute? Day of month and weekday combine with OR when both are
    /// restricted, as in classic cron.
    pub fn matches(&self, t: &Wall) -> bool {
        self.minutes.contains(&(t.minute() as u32)) && self.hours.contains(&(t.hour() as u32)) && self.on_day(t.date())
    }

    /// Does the rule fire on this day (#197: the runs of a month)?
    pub(crate) fn fires_on(&self, day: &Date) -> bool {
        self.on_day(*day)
    }

    /// How often the rule fires on a day it fires on.
    pub(crate) fn runs_per_day(&self) -> u64 {
        (self.minutes.len() as u64).saturating_mul(self.hours.len() as u64)
    }

    /// Does the rule fire on this day (month, day of month, weekday)?
    fn on_day(&self, t: Date) -> bool {
        let dom = self.days.contains(&(t.day() as u32));
        let dow = self.weekdays.contains(&(t.weekday().to_sunday_zero_offset() as u32));
        let day = match (self.any_day, self.any_weekday) {
            (true, true) => true,
            (false, true) => dom,
            (true, false) => dow,
            (false, false) => dom || dow,
        };
        self.months.contains(&(t.month() as u32)) && day
    }

    /// The next time after `after` (ms) the rule fires, in local time; `None` when it never does
    /// within [`HORIZON_DAYS`] (a 30 February).
    pub fn next_after(&self, after_ms: i64) -> Option<i64> {
        self.next_after_in(&TimeZone::system(), after_ms)
    }

    /// [`Cron::next_after`] in a given time zone. Walks day by day, not minute by minute, so a
    /// rare rule (29 February, once a year) costs a few thousand cheap date checks, not millions
    /// of time conversions; the UI asks for it every frame (Nod #1315).
    ///
    /// Clock changes: a time the clock skips (02:30 on the spring-forward night) runs at the
    /// first minute after the gap, once; a time that happens twice (autumn) runs the first time
    /// only. So a daily schedule runs exactly once on both nights.
    pub fn next_after_in(&self, tz: &TimeZone, after_ms: i64) -> Option<i64> {
        let mut day = local_day(tz, after_ms)?;
        for _ in 0..=HORIZON_DAYS {
            if self.on_day(day) {
                let first = self
                    .hours
                    .iter()
                    .flat_map(|h| self.minutes.iter().map(move |m| (*h, *m)))
                    .filter_map(|(h, m)| local_run(tz, day, h, m))
                    .filter(|t| *t > after_ms)
                    .min();
                if first.is_some() {
                    return first;
                }
            }
            day = day.tomorrow().ok()?;
        }
        None
    }
}

/// How far ahead a rule is looked at: eight years, so 29 February always comes round.
pub const HORIZON_DAYS: u32 = 8 * 366;

/// The instant of `h:m` local time on `day`: the earlier one when the clock goes back, the first
/// minute after the gap when the clock skips it.
fn local_run(tz: &TimeZone, day: Date, h: u32, m: u32) -> Option<i64> {
    let wall = day.to_datetime(Time::new(i8::try_from(h).ok()?, i8::try_from(m).ok()?, 0, 0).ok()?);
    if let Some(t) = crate::earliest(tz, wall) {
        return Some(t.as_millisecond());
    }
    // In the gap: the first local minute that exists (gaps are at most a few hours).
    (1..=24 * 60).find_map(|k| wall.checked_add(SignedDuration::from_mins(k)).ok().and_then(|w| crate::earliest(tz, w))).map(|t| t.as_millisecond())
}

/// The local day of a moment (ms) in `tz`; `None` outside the years jiff knows.
fn local_day(tz: &TimeZone, ms: i64) -> Option<Date> {
    Some(tz.to_datetime(Timestamp::from_millisecond(ms).ok()?).date())
}

// ---- storage --------------------------------------------------------------------------------

pub(crate) fn load(c: &Ctx) -> Vec<Schedule> {
    c.store(|st| Ok(st.setting(KEY)?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default())).unwrap_or_default()
}

fn save(c: &Ctx, all: &[Schedule]) -> Result<()> {
    c.store(|st| st.set_setting(KEY, &serde_json::to_value(all)?))?;
    let all = all.to_vec();
    c.update(|s| s.schedules = all);
    Ok(())
}

/// When a schedule fires next, for display.
pub fn next_run(s: &Schedule, now: i64) -> Option<i64> {
    if !s.enabled {
        return None;
    }
    if let Some(at) = s.run_at {
        return s.last_run.is_none().then_some(at);
    }
    Cron::parse(s.cron.as_deref()?).ok()?.next_after(s.last_run.unwrap_or(now).max(now - 60_000))
}

// ---- running --------------------------------------------------------------------------------

/// The clock ticks every 20 s. A longer gap between two ticks means the computer slept.
const TICK_MS: i64 = 20_000;
/// A gap this long between two ticks: the computer slept (or the app hung).
pub(crate) const WAKE_GAP_MS: i64 = 90_000;
/// After waking, the computer must stay awake this long before a due run starts (#194, as Nod
/// v0.10.7): a computer that wakes for a moment does not start a run and drop it again.
pub(crate) const SETTLE_MS: i64 = 120_000;
/// Missed run times are looked for this far back.
const LOOK_BACK_MS: i64 = 400 * 24 * 60 * 60 * 1000;
/// At most this many missed run times are counted; more read as „viele“.
const MAX_COUNT: usize = 100;

/// The model lists are loaded at the start and again this often.
const MODELS_EVERY_MS: i64 = 24 * 60 * 60 * 1000;

/// Start the clock: every 20 s, run what is due.
pub(crate) fn start(c: &Ctx) {
    let ctx = c.clone();
    c.spawn(async move {
        let mut ticks: u32 = 0;
        let mut clock = Clock::default();
        let mut models_at = now_ms();
        loop {
            tokio::time::sleep(Duration::from_millis(TICK_MS as u64)).await;
            ticks = ticks.wrapping_add(1);
            // Hourly: tidy up the notes (duplicates are archived, never deleted).
            if ticks.is_multiple_of(180) {
                let _ = crate::skills::lint_memory(&ctx);
                // And empty the trash of chats deleted more than 30 days ago (#77).
                crate::archive::purge_expired(&ctx);
                crate::archive::expire_tool_results(&ctx);
            }
            // A minute after the start and hourly: schedule ideas from recurring requests (#68),
            // found on the device; announced only with the hints below.
            if ticks % 180 == 3 {
                let _ = crate::schedule_ideas::refresh(&ctx);
            }
            // Hourly too, half an hour later: maybe one hint.
            if ticks % 180 == 90 {
                let _ = crate::proactive::check(&ctx, false).await;
            }
            // Skills from KI-CollabHub (#281): after connecting, then hourly.
            crate::hub_skills::tick(&ctx);
            // Once a day: new models of the connected services, without a restart (as Nod v0.11.4).
            if now_ms().saturating_sub(models_at) >= MODELS_EVERY_MS {
                models_at = now_ms();
                let c = ctx.clone();
                ctx.spawn(async move {
                    // Not reachable (just woken up, offline): again in an hour, a few times.
                    for _ in 0..4 {
                        if crate::commands::refresh_models(&c).await {
                            break;
                        }
                        tokio::time::sleep(Duration::from_secs(3600)).await;
                    }
                });
            }
            tick(&ctx, &mut clock, now_ms());
        }
    });
}

/// Why a run time passed without a run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Missed {
    /// Found when AIS.ChatCraft started: it was not running, or the computer slept.
    NotRunning,
    /// Found when the computer woke up.
    Slept,
}

/// What one tick decided: which schedules start now and which run times were missed.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Plan {
    pub run: Vec<String>,
    /// Schedule id, the latest missed run time, how many were missed, why.
    pub missed: Vec<(String, i64, usize, Missed)>,
}

/// The schedule clock's memory between ticks (#194).
#[derive(Debug, Default)]
pub(crate) struct Clock {
    last_tick: Option<i64>,
    /// Woke up at this time and not settled yet.
    woke_at: Option<i64>,
    /// Runs that came due while settling: schedule id and run time.
    held: Vec<(String, i64)>,
}

impl Clock {
    /// Decide what happens at `now`, in time zone `tz`. Pure, so tests can pass any time.
    pub(crate) fn plan(&mut self, tz: &TimeZone, all: &[Schedule], now: i64) -> Plan {
        let mut plan = Plan::default();
        let active: Vec<&Schedule> = all.iter().filter(|s| s.enabled).collect();
        let woke = match self.last_tick {
            None => Some(Missed::NotRunning),
            Some(last) if now.saturating_sub(last) > WAKE_GAP_MS => Some(Missed::Slept),
            Some(_) => None,
        };
        self.last_tick = Some(now);
        if let Some(why) = woke {
            // Runs held for a computer that went back to sleep are missed too.
            let held = std::mem::take(&mut self.held);
            for s in &active {
                let held_at = held.iter().filter(|(id, _)| id == &s.id).map(|(_, t)| *t).max();
                let missed = missed_in(tz, s, now);
                // A held run's time is among the missed ones (a cron rule); a one-off counts alone.
                let found = missed.or(held_at.map(|h| (h, 1)));
                if let Some((t, n)) = found {
                    plan.missed.push((s.id.clone(), t, n, why));
                }
            }
            if why == Missed::Slept {
                self.woke_at = Some(now);
            }
        }
        let settling = self.woke_at.is_some_and(|w| now.saturating_sub(w) < SETTLE_MS);
        if settling {
            for s in &active {
                if due_in(tz, s, now) && !self.held.iter().any(|(id, _)| id == &s.id) {
                    self.held.push((s.id.clone(), now));
                }
            }
            return plan;
        }
        self.woke_at = None;
        for (id, _) in std::mem::take(&mut self.held) {
            if active.iter().any(|s| s.id == id) && !plan.run.contains(&id) {
                plan.run.push(id);
            }
        }
        for s in &active {
            if due_in(tz, s, now) && !plan.run.contains(&s.id) {
                plan.run.push(s.id.clone());
            }
        }
        plan
    }
}

/// One tick of the clock: report missed runs, start what is due.
pub(crate) fn tick(c: &Ctx, clock: &mut Clock, now: i64) {
    let all = load(c);
    let plan = clock.plan(&TimeZone::system(), &all, now);
    for (id, at, n, why) in plan.missed {
        if let Some(s) = all.iter().find(|s| s.id == id) {
            report_missed(c, s.clone(), at, n, why, now);
        }
    }
    for id in plan.run {
        if let Some(s) = all.iter().find(|s| s.id == id).cloned() {
            let ctx = c.clone();
            c.spawn(async move {
                let _ = run_due(&ctx, s).await;
            });
        }
    }
}

/// The latest run time of a cron schedule that passed without a run (older than the minute
/// `due` still looks back), and how many there were (counted up to [`MAX_COUNT`], within
/// [`LOOK_BACK_MS`]). Not yet reported ones only. One-off schedules are never missed: they run
/// late. Goes back day by day from the newest, so a rule every minute costs one day.
fn missed_in(tz: &TimeZone, s: &Schedule, now: i64) -> Option<(i64, usize)> {
    let rule = Cron::parse(s.cron.as_deref()?).ok()?;
    let until = now.saturating_sub(60_000);
    let from = s.last_run.unwrap_or(i64::MIN).max(s.created_at).max(s.missed_until.unwrap_or(i64::MIN)).max(until.saturating_sub(LOOK_BACK_MS));
    if from >= until {
        return None;
    }
    let first = local_day(tz, from)?;
    let mut day = local_day(tz, until)?;
    let (mut latest, mut n) = (None::<i64>, 0usize);
    while day >= first && n < MAX_COUNT {
        if rule.on_day(day) {
            for h in &rule.hours {
                for m in &rule.minutes {
                    if let Some(t) = local_run(tz, day, *h, *m).filter(|t| *t > from && *t <= until) {
                        n += 1;
                        latest = Some(latest.map_or(t, |l| l.max(t)));
                    }
                }
            }
        }
        let Ok(prev) = day.yesterday() else { break };
        day = prev;
    }
    latest.map(|t| (t, n))
}

/// The sentence for a missed run (#194).
pub(crate) fn missed_text(at: i64, n: usize, why: Missed, now: i64) -> String {
    let when = when_text(at, now);
    let more = match n {
        0 | 1 => String::new(),
        2 => " (und ein früherer)".to_string(),
        n if n >= MAX_COUNT => " (und viele frühere)".to_string(),
        n => format!(" (und {} frühere)", n - 1),
    };
    let cause = match why {
        Missed::Slept => "Der Rechner hat zu der Zeit geschlafen.",
        Missed::NotRunning => "AIS.ChatCraft lief zu der Zeit nicht, oder der Rechner hat geschlafen.",
    };
    format!("Der Lauf {when}{more} ist ausgefallen: {cause} Verpasste Läufe werden nicht nachgeholt; „Jetzt ausführen“ startet ihn sofort.")
}

fn when_text(at: i64, now: i64) -> String {
    let (Some(t), Some(n)) = (crate::local_at(at), crate::local_at(now)) else {
        return String::new();
    };
    let time = crate::strftime("%H:%M", &t);
    if t.date() == n.date() {
        format!("um {time}")
    } else if n.date().yesterday().ok() == Some(t.date()) {
        format!("gestern um {time}")
    } else {
        format!("am {} um {time}", crate::strftime("%d.%m.", &t))
    }
}

/// The sentence for a run that failed, by the error's kind (#194): what happened and why.
pub(crate) fn failure_text(e: &Error) -> String {
    let detail: String = e.message.chars().take(300).collect();
    match e.kind {
        ErrorKind::Auth => {
            "Der Lauf ist fehlgeschlagen: Die Anmeldung beim Dienst fehlt oder ist abgelaufen. Bitte neu anmelden, dann „Jetzt ausführen“.".into()
        }
        ErrorKind::Network => {
            "Der Lauf ist fehlgeschlagen: Der Dienst war nicht erreichbar (keine Verbindung). „Jetzt ausführen“ versucht es noch einmal.".into()
        }
        ErrorKind::Busy => format!(
            "Der Lauf ist fehlgeschlagen: Das Modell konnte gerade nicht antworten ({detail}). „Jetzt ausführen“ versucht es noch einmal, sonst ein anderes Modell wählen."
        ),
        ErrorKind::Quota => format!(
            "Der Lauf ist fehlgeschlagen: Das Kontingent für dieses Modell ist aufgebraucht ({detail}). Erst nach dem Auffüllen wieder ausführen oder ein anderes Modell wählen."
        ),
        ErrorKind::Cancelled => "Der Lauf wurde abgebrochen, bevor die Antwort fertig war.".into(),
        ErrorKind::Refused => format!("Der Lauf wurde abgelehnt: {detail}"),
        _ => format!("Der Lauf ist fehlgeschlagen: {detail}"),
    }
}

const EMPTY_ANSWER: &str = "Der Lauf ist fehlgeschlagen: Der Dienst hat keine Antwort zurückgeschickt. „Jetzt ausführen“ versucht es noch einmal.";

/// What a run could read (#288, as Nod v0.11.2/v0.11.3): the connected apps and web pages whose
/// last read failed, with the reason, and whether any other read worked. Later reads of the same
/// app count, so a corrected call or a second try that worked is no failure. A run has nobody
/// there, so every connector call that was let through is a read (`tools.rs` refuses the rest).
pub(crate) struct Reads {
    pub failed: Vec<(String, String)>,
    pub worked: bool,
}

pub(crate) fn reads(c: &Ctx, conv: &str, since: i64) -> Reads {
    let msgs = c.store(|st| st.messages(conv)).unwrap_or_default();
    // The run's own messages: everything after the last one it wrote as the person.
    let from = msgs.iter().rposition(|m| m.role == Role::User && m.created_at >= since).map_or(msgs.len(), |i| i + 1);
    let run = msgs.get(from..).unwrap_or_default();
    // Per source, the outcome of its last read, in the order the sources were first asked.
    let mut last: Vec<(String, Option<String>)> = Vec::new();
    for (i, call) in run.iter().enumerate().flat_map(|(i, m)| m.tool_calls.iter().map(move |t| (i, t))) {
        let source = match call.name.split_once("__") {
            Some((app, _)) => app.to_string(),
            None if call.name == crate::tools::WEB_FETCH => String::new(),
            None => continue,
        };
        let failure = match call.outcome.as_deref() {
            Some("ok") => None,
            Some("error" | "uncertain") => {
                // After the call: some services number their calls anew in every round.
                let said =
                    run.iter().skip(i + 1).find(|m| m.tool_result.as_ref().is_some_and(|r| r.call_id == call.id)).map(|m| m.content.as_str()).unwrap_or("");
                let said = crate::privacy::reveal(c, conv, &crate::tools::unwrap_untrusted(said));
                let line = said.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("Das Folgende ist Inhalt")).unwrap_or("").to_string();
                Some(line.trim_start_matches("Fehler: ").chars().filter(|c| !c.is_control()).take(160).collect())
            }
            // Refused (needs a yes) or never run: says nothing about the app.
            _ => continue,
        };
        match last.iter_mut().find(|(s, _)| *s == source) {
            Some(x) => x.1 = failure,
            None => last.push((source, failure)),
        }
    }
    let worked = last.iter().any(|(_, f)| f.is_none());
    let state = c.state();
    let name = |app: &str| {
        if app.is_empty() {
            return "Webseite".to_string();
        }
        let prefix = format!("{app}__");
        let conn = state.connectors.iter().find(|k| k.tools.iter().any(|t| t.llm_name.starts_with(&prefix)));
        conn.map_or_else(|| app.to_string(), |k| k.name.clone())
    };
    Reads { failed: last.into_iter().filter_map(|(s, f)| f.map(|why| (name(&s), why))).collect(), worked }
}

/// The sentence for a run that got an answer but could read nothing it needed.
fn unread_text(failed: &[(String, String)]) -> String {
    let list: Vec<String> = failed.iter().take(3).map(|(app, why)| if why.is_empty() { app.clone() } else { format!("{app} ({why})") }).collect();
    let more = if failed.len() > 3 { " und weitere" } else { "" };
    format!(
        "Der Lauf ist fehlgeschlagen: Nicht lesbar war {}{more}. Die Antwort im Chat beruht deshalb nicht auf aktuellen Daten. „Jetzt ausführen“ versucht es noch einmal.",
        list.join(", ")
    )
}

/// Tell a missed run in the schedule's chat and as a notice with „Jetzt ausführen“, once.
fn report_missed(c: &Ctx, mut s: Schedule, at: i64, n: usize, why: Missed, now: i64) {
    let text = missed_text(at, n, why, now);
    s.missed_until = Some(at);
    s.issue = Some(RunIssue { at, text: text.clone() });
    if let Err(e) = update_one(c, &s) {
        log::warn!("Zeitplan nicht gespeichert: {e}");
        return;
    }
    tell(c, &mut s, &text);
}

/// Put a run's problem into the schedule's chat (an answer with an error and no text, which no
/// backend sends along) and the notices, with „Jetzt ausführen“.
fn tell(c: &Ctx, s: &mut Schedule, text: &str) {
    if let Ok(conv) = conversation(c, s) {
        let mut m = crate::chat::plain_message(&conv, Role::Assistant, "");
        m.model = Some(crate::chat::AUTOMATIC.into());
        m.error = Some(text.to_string());
        if c.store(|st| st.save_message(&m)).is_ok() {
            crate::chat::put_message(c, &conv, &m);
        }
    }
    crate::inbox::notify(
        c,
        NoticeLevel::Warning,
        &s.title,
        text,
        Some(NoticeAction { label: "Jetzt ausführen".into(), command: "schedule.run".into(), params: json!({"id": s.id}) }),
    );
}

/// The schedule's chat, created when it has none (yet).
fn conversation(c: &Ctx, s: &mut Schedule) -> Result<String> {
    if let Some(id) = s.conversation_id.clone().filter(|id| c.state().conversation(id).is_some()) {
        return Ok(id);
    }
    let now = now_ms();
    let conv = Conversation {
        id: new_id(),
        title: format!("⏰ {}", s.title),
        backend_id: s.backend_id.clone(),
        model_id: s.model_id.clone(),
        project_id: None,
        created_at: now,
        updated_at: now,
        pinned: false,
        sources: Default::default(),
        persona: None,
        kind: Default::default(),
        remote_id: None,
        temporary: false,
        archived: false,
        deleted_at: None,
    };
    c.store(|st| st.save_conversation(&conv))?;
    let id = conv.id.clone();
    c.update(|st| st.conversations.insert(0, conv));
    s.conversation_id = Some(id.clone());
    update_one(c, s)?;
    Ok(id)
}

/// The schedule a chat belongs to, for „Jetzt ausführen“ at its errors.
pub fn for_conversation<'a>(all: &'a [Schedule], conv: &str) -> Option<&'a Schedule> {
    all.iter().find(|s| s.conversation_id.as_deref() == Some(conv))
}

/// Due now? A cron rule fires once per run time (within the last minute, so a time the clock
/// skips or repeats runs once too); a one-off once at or after its time. The clock asks
/// `due_in` through [`Clock::plan`].
#[cfg(test)]
fn due(s: &Schedule, now: i64) -> bool {
    due_in(&TimeZone::system(), s, now)
}

fn due_in(tz: &TimeZone, s: &Schedule, now: i64) -> bool {
    if let Some(at) = s.run_at {
        return s.last_run.is_none() && now >= at;
    }
    let Some(rule) = s.cron.as_deref().and_then(|r| Cron::parse(r).ok()) else { return false };
    // Runs since the last run, but at most one minute back: missed runs are not made up.
    let since = s.last_run.unwrap_or(i64::MIN).max(now - 60_000);
    rule.next_after_in(tz, since).is_some_and(|t| t <= now)
}

/// A new rule must fire some day: „30. Februar“ is refused when it is set, never when an old
/// schedule is only paused or renamed (Nod #1514).
fn check_rule(rule: &str) -> Result<()> {
    if Cron::parse(rule)?.next_after(now_ms()).is_none() {
        return Err(Error::invalid(format!("Cron: {rule} trifft nie zu (gibt es diesen Tag, z. B. 30. Februar?)")));
    }
    Ok(())
}

/// What a recurring schedule says while its service is signed out.
const SIGNED_OUT: &str = "Der Lauf ist fehlgeschlagen: Die Anmeldung beim Dienst fehlt oder ist abgelaufen. Bitte neu anmelden; bis dahin setzt der Zeitplan aus, danach läuft er von selbst weiter.";

/// Whether a schedule already told that this service needs a new sign-in.
fn told_signed_out(c: &Ctx, backend: &str) -> bool {
    load(c).iter().any(|x| x.signed_out.as_deref() == Some(backend))
}

/// A run the clock starts. While the service is known to be signed out, a recurring schedule asks
/// only for the sign-in (no model request) and skips the run silently when it is still missing:
/// the first failed run said so already.
pub(crate) async fn run_due(c: &Ctx, mut s: Schedule) -> Result<Value> {
    if s.cron.is_none() || !told_signed_out(c, &s.backend_id) {
        return run(c, s, false).await;
    }
    // Mark first, so the clock does not start it again while the service is asked.
    s.last_run = Some(now_ms());
    update_one(c, &s)?;
    let checked = crate::commands::refresh_backend(c, &s.backend_id).await;
    // Changed, paused or deleted meanwhile: what is stored now counts.
    let Some(mut now) = load(c).into_iter().find(|x| x.id == s.id && x.enabled) else {
        return Ok(Value::Null);
    };
    match checked {
        Err(e) if e.kind == ErrorKind::Auth && now.backend_id == s.backend_id => {
            now.signed_out = Some(s.backend_id);
            now.issue = Some(RunIssue { at: now_ms(), text: SIGNED_OUT.into() });
            update_one(c, &now)?;
            Err(e)
        }
        _ => run(c, now, true).await,
    }
}

/// Take a run's messages out of the schedule's chat again, from its request on.
fn remove_run(c: &Ctx, conv: &str, user_message_id: &str) {
    let _ = c.store(|st| st.truncate_from(conv, user_message_id));
    c.update(|st| {
        if st.current.as_deref() == Some(conv)
            && let Some(p) = st.messages.iter().position(|m| m.id == user_message_id)
        {
            st.messages.truncate(p);
        }
    });
}

/// Run a schedule now. `told`: that its service needs a new sign-in was said already, so failing
/// for the same reason once more stays silent.
async fn run(c: &Ctx, mut s: Schedule, told: bool) -> Result<Value> {
    // Incomplete instructions pause the schedule instead of running it (#227).
    if let Some(why) = incomplete(&s.prompt) {
        let text = paused_text(why);
        s.enabled = false;
        s.paused = Some(why.to_string());
        s.issue = Some(RunIssue { at: now_ms(), text: text.clone() });
        update_one(c, &s)?;
        crate::inbox::notify(c, NoticeLevel::Warning, &s.title, &text, None);
        return Err(Error::invalid(text));
    }
    // Mark first, so a slow answer is not started twice.
    let started = now_ms();
    s.last_run = Some(started);
    if s.run_at.is_some() {
        s.enabled = false;
    }
    update_one(c, &s)?;

    let conv_id = conversation(c, &mut s)?;
    // Past the monthly limit nothing is sent (#194, as Nod): say so instead.
    let limit = c.state().settings.monthly_token_limit;
    if limit > 0 && crate::usage::month_total(c).unwrap_or(0) >= limit {
        let text = format!(
            "Der Lauf ist ausgefallen: Die Monatsgrenze von {limit} Tokens ist erreicht. Unter Einstellungen › Nutzung lässt sie sich erhöhen; dann „Jetzt ausführen“."
        );
        s.issue = Some(RunIssue { at: now_ms(), text: text.clone() });
        update_one(c, &s)?;
        tell(c, &mut s, &text);
        return Err(Error::refused(text));
    }
    // In the status line while it runs (#69).
    let _running = crate::tasks::Running::start(c, &conv_id, if s.watch { crate::JobKind::Watch } else { crate::JobKind::Schedule }, &s.title);
    let mut prompt = format!("(Zeitplan „{}“) {}", s.title, s.prompt);
    if s.watch {
        let last = s.last_result.clone().unwrap_or_else(|| "(noch keine)".into());
        prompt.push_str(&format!(
            "\n\nDas ist eine Beobachtung. Wenn sich gegenüber der letzten Beobachtung nichts Wesentliches geändert hat, antworte nur mit {NO_CHANGE}.\nLetzte Beobachtung:\n{last}"
        ));
    }
    let out = crate::chat::send_background(c, &conv_id, &prompt).await;
    let text = match &out {
        Ok(v) => v.get("text").and_then(Value::as_str).unwrap_or("").to_string(),
        Err(e) => format!("Fehler: {}", e.message),
    };
    // Without a single read that worked the answer rests on nothing (#288). A watch stays quiet
    // only when nothing it asked was down: „keine Änderung“ must not hide an outage.
    let reads = reads(c, &conv_id, started);
    let quiet = out.is_ok() && s.watch && text.trim() == NO_CHANGE;
    let unread = !reads.failed.is_empty() && (!reads.worked || quiet);
    let unchanged = quiet && !unread;
    // What the run took, for the cost shown next to the schedule (#197).
    if let Some(t) = out.as_ref().ok().and_then(|v| v.get("user_message_id").and_then(Value::as_str)).and_then(|mid| run_tokens(c, &conv_id, mid)) {
        s.run_tokens = Some(match s.run_tokens {
            Some(old) if old > 0 => (old + t) / 2,
            _ => t,
        });
    }
    let signed_out = s.cron.is_some() && matches!(&out, Err(e) if e.kind == ErrorKind::Auth);
    if signed_out {
        s.signed_out = Some(s.backend_id.clone());
    } else if out.is_ok() && told_signed_out(c, &s.backend_id) {
        // The service answers again: the next time its sign-in runs out is told anew, whichever
        // schedule finds it.
        s.signed_out = None;
        let mut all = load(c);
        all.iter_mut().filter(|x| x.signed_out.as_deref() == Some(s.backend_id.as_str())).for_each(|x| x.signed_out = None);
        save(c, &all)?;
    }
    if signed_out && told {
        s.issue = Some(RunIssue { at: now_ms(), text: SIGNED_OUT.into() });
        update_one(c, &s)?;
        let msgs = c.store(|st| st.messages(&conv_id)).unwrap_or_default();
        // Only the run's own messages, never one the person wrote into the chat meanwhile.
        if let Some(m) = msgs.iter().rfind(|m| m.role == Role::User).filter(|m| m.created_at >= started && m.content.starts_with("(Zeitplan „")) {
            remove_run(c, &conv_id, &m.id);
        }
    } else if unchanged {
        s.issue = None;
        update_one(c, &s)?;
        // Nothing new: remove the run from the chat again so it stays readable.
        if let Ok(v) = &out
            && let Some(mid) = v.get("user_message_id").and_then(Value::as_str)
        {
            remove_run(c, &conv_id, mid);
        }
    } else if let Some(why) = match &out {
        Err(_) if signed_out => Some(SIGNED_OUT.to_string()),
        Err(e) => Some(failure_text(e)),
        Ok(_) if text.trim().is_empty() => Some(EMPTY_ANSWER.to_string()),
        Ok(_) if unread => Some(unread_text(&reads.failed)),
        Ok(_) => None,
    } {
        // Failed (#194): one sentence why, in the notices with „Jetzt ausführen“; the answer's
        // error in the chat keeps the service's own words and gets the same button.
        s.issue = Some(RunIssue { at: now_ms(), text: why.clone() });
        update_one(c, &s)?;
        crate::inbox::notify(
            c,
            NoticeLevel::Error,
            &s.title,
            &why,
            Some(NoticeAction { label: "Jetzt ausführen".into(), command: "schedule.run".into(), params: json!({"id": s.id}) }),
        );
    } else {
        s.last_result = Some(text.chars().take(4000).collect());
        s.issue = None;
        update_one(c, &s)?;
        // A bot's question stays visible (Nod v0.10.16): the notice shows it, not the first line.
        let summary: String = match crate::bots::after_run(c, &conv_id, &text) {
            Some(q) => format!("Rückfrage: {q}"),
            None => text.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(140).collect(),
        };
        crate::inbox::notify(
            c,
            NoticeLevel::Info,
            &s.title,
            &summary,
            Some(NoticeAction { label: "Öffnen".into(), command: "chat.open".into(), params: json!({"id": conv_id}) }),
        );
    }
    out
}

/// The tokens of the answer to the run's message: every round after it, tool rounds included.
/// `None` when the service reports none.
fn run_tokens(c: &Ctx, conv: &str, user_message_id: &str) -> Option<u64> {
    let msgs = c.store(|st| st.messages(conv)).ok()?;
    let from = msgs.iter().position(|m| m.id == user_message_id)?;
    let total: u64 = msgs.iter().skip(from + 1).filter_map(|m| m.usage).map(|u| u.input_tokens.saturating_add(u.output_tokens)).sum();
    (total > 0).then_some(total)
}

fn update_one(c: &Ctx, s: &Schedule) -> Result<()> {
    let mut all = load(c);
    match all.iter_mut().find(|x| x.id == s.id) {
        Some(x) => *x = s.clone(),
        None => all.push(s.clone()),
    }
    save(c, &all)
}

/// A desktop notification, best effort (D-Bus on Linux, the system's on macOS and Windows).
/// Silent (#149, as Nod): Windows toasts without a sound name are silent, macOS ones too, and
/// Linux daemons are asked not to play one.
pub(crate) fn desktop_notify(title: &str, body: &str) {
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::spawn(move || {
        let mut n = notify_rust::Notification::new();
        n.appname("AIS.ChatCraft").summary(&title).body(&body).timeout(notify_rust::Timeout::Milliseconds(8000));
        #[cfg(all(unix, not(target_os = "macos")))]
        n.hint(notify_rust::Hint::SuppressSound(true));
        let _ = n.show();
    });
}

// ---- when -----------------------------------------------------------------------------------

/// Parse "in 30 min", "in 2 Tagen", "morgen 7:30", "2026-12-04 08:00" or an ISO date.
pub fn parse_when(s: &str, now: i64) -> Option<i64> {
    let t = s.trim().to_lowercase();
    if let Some(rest) = t.strip_prefix("in ") {
        let mut parts = rest.split_whitespace();
        let n: i64 = parts.next()?.parse().ok()?;
        let unit = parts.next().unwrap_or("min");
        let mins = if unit.starts_with("min") {
            n
        } else if unit.starts_with("std") || unit.starts_with("stund") || unit.starts_with("h") {
            n * 60
        } else if unit.starts_with("tag") || unit.starts_with("day") || unit == "d" {
            n * 1440
        } else if unit.starts_with("woche") || unit.starts_with("week") {
            n * 10080
        } else {
            return None;
        };
        return now.checked_add(mins.checked_mul(60_000)?);
    }
    let tz = TimeZone::system();
    let base = local_day(&tz, now)?;
    let (day, time) = if let Some(rest) = t.strip_prefix("morgen") {
        (base.tomorrow().ok()?, rest.trim())
    } else if let Some(rest) = t.strip_prefix("heute") {
        (base, rest.trim())
    } else if let Ok(dt) = s.trim().parse::<Timestamp>() {
        return Some(dt.as_millisecond());
    } else if let Ok(dt) = Wall::strptime("%Y-%m-%d %H:%M", s.trim()) {
        return crate::earliest(&tz, dt).map(|d| d.as_millisecond());
    } else if let Ok(dt) = Wall::strptime("%Y-%m-%dT%H:%M", s.trim()) {
        return crate::earliest(&tz, dt).map(|d| d.as_millisecond());
    } else {
        return None;
    };
    let time = time.trim_start_matches("um").trim().trim_end_matches("uhr").trim();
    let (h, m): (u32, u32) = if time.is_empty() {
        (8, 0)
    } else {
        time.split_once(':')
            .map(|(a, b)| (a.parse().ok(), b.parse().ok()))
            .map(|(a, b)| (a.unwrap_or(99), b.unwrap_or(99)))
            .unwrap_or((time.parse().unwrap_or(99), 0))
    };
    let dt = day.to_datetime(Time::new(i8::try_from(h).ok()?, i8::try_from(m).ok()?, 0, 0).ok()?);
    crate::earliest(&tz, dt).map(|d| d.as_millisecond())
}

// ---- commands -------------------------------------------------------------------------------

pub(crate) async fn create(c: Ctx, p: Value) -> Result<Value> {
    let title = req_str(&p, "title")?.trim().chars().take(120).collect::<String>();
    let prompt = req_str(&p, "prompt")?;
    if title.is_empty() || prompt.trim().is_empty() {
        return Err(Error::invalid("Titel und Auftrag dürfen nicht leer sein"));
    }
    // A prompt that breaks off is kept, paused, so the owner sees why (#227).
    let paused = incomplete(&prompt).map(str::to_string);
    let now = now_ms();
    let cron = opt_str(&p, "cron").filter(|x| !x.trim().is_empty());
    let run_at = match opt_str(&p, "at").filter(|x| !x.trim().is_empty()) {
        Some(w) => Some(
            parse_when(&w, now).ok_or_else(|| Error::invalid(format!("Zeit nicht verstanden: {w} (z. B. „in 2 Tagen“, „morgen 7:30“, „2026-12-04 08:00“)")))?,
        ),
        None => None,
    };
    match (&cron, run_at) {
        (Some(r), None) => {
            check_rule(r)?;
        }
        (None, Some(at)) if at <= now - 60_000 => return Err(Error::invalid("Dieser Zeitpunkt liegt in der Vergangenheit")),
        (None, Some(_)) => {}
        _ => return Err(Error::invalid("Entweder cron (wiederkehrend) oder at (einmalig) angeben")),
    }
    // Without a model of its own: the model for background work (#198), else the chat's.
    let sel = c.state().selection.clone();
    let (dflt_backend, dflt_model) = c.state().background_model().unwrap_or_else(|| (sel.backend_id.clone(), sel.model_id.clone()));
    let (backend_id, model_id) = match (opt_str(&p, "backend"), opt_str(&p, "model")) {
        (Some(b), Some(m)) => (b, m),
        // A service without a model: its background model, else the chat's model as before.
        (Some(b), None) if b == dflt_backend => (b, dflt_model),
        (Some(b), None) => (b, sel.model_id),
        (None, Some(m)) => (sel.backend_id, m),
        (None, None) => (dflt_backend, dflt_model),
    };
    let s = Schedule {
        id: new_id(),
        title,
        prompt,
        cron,
        run_at,
        backend_id,
        model_id,
        // Planned in a bot's chat (#199): the bot's schedule answers there.
        conversation_id: opt_str(&p, "conversation").or_else(|| {
            let st = c.state();
            st.current.clone().filter(|cur| crate::bots::for_conversation(&st.bots, cur).is_some())
        }),
        watch: p.get("watch").and_then(Value::as_bool).unwrap_or(false),
        enabled: paused.is_none(),
        last_run: None,
        last_result: None,
        created_at: now,
        issue: paused.as_deref().map(|why| RunIssue { at: now, text: paused_text(why) }),
        missed_until: None,
        run_tokens: None,
        paused,
        signed_out: None,
    };
    if c.state().backend(&s.backend_id).is_none() {
        return Err(Error::not_found("Backend nicht gefunden"));
    }
    let id = s.id.clone();
    let next = next_run(&s, now);
    let paused = s.paused.clone();
    update_one(&c, &s)?;
    awake_hint(&c);
    Ok(json!({"id": id, "next_run": next, "paused": paused}))
}

const AWAKE_HINT_KEY: &str = "schedules.awake_hint";

/// Once (#194, as Nod v0.10.7): schedules need AIS.ChatCraft running and the computer awake.
/// Offers what is still off of „Beim Anmelden starten“ and „Rechner wach halten“.
fn awake_hint(c: &Ctx) {
    let st = c.state();
    let (autostart, awake) = (st.settings.autostart, st.settings.keep_awake);
    let (can_start, can_wake) = (st.background.autostart_available, st.background.keep_awake_available);
    drop(st);
    if (autostart || !can_start) && (awake || !can_wake) {
        return;
    }
    if c.store(|st| st.setting(AWAKE_HINT_KEY)).ok().flatten().is_some() {
        return;
    }
    if c.store(|st| st.set_setting(AWAKE_HINT_KEY, &json!(now_ms()))).is_err() {
        return;
    }
    let action = if can_wake && !awake {
        NoticeAction { label: "Wach halten einschalten".into(), command: "app.keep_awake".into(), params: json!({"on": true}) }
    } else {
        NoticeAction { label: "Beim Anmelden starten".into(), command: "app.autostart".into(), params: json!({"on": true}) }
    };
    crate::inbox::notify(
        c,
        NoticeLevel::Info,
        "Zeitpläne",
        "Zeitpläne laufen nur, solange AIS.ChatCraft läuft und der Rechner wach ist. Unter Einstellungen › Zeitpläne lassen sich „Beim Anmelden starten“ und „Rechner wach halten“ einschalten.",
        Some(action),
    );
}

pub(crate) async fn edit(c: Ctx, p: Value) -> Result<Value> {
    let id = req_str(&p, "id")?;
    let mut s = load(&c).into_iter().find(|x| x.id == id).ok_or_else(|| Error::not_found("Zeitplan nicht gefunden"))?;
    if let Some(b) = p.get("enabled").and_then(Value::as_bool) {
        s.enabled = b;
    }
    if let Some(t) = opt_str(&p, "title").filter(|t| !t.trim().is_empty()) {
        s.title = t;
    }
    if let Some(t) = opt_str(&p, "prompt").filter(|t| !t.trim().is_empty()) {
        s.prompt = t;
        // Checked and saved (#227): complete instructions take up a paused schedule again.
        match (incomplete(&s.prompt), &s.paused) {
            (None, Some(_)) => {
                s.paused = None;
                s.issue = None;
                s.enabled = p.get("enabled").and_then(Value::as_bool).unwrap_or(true);
            }
            (Some(why), _) if s.paused.is_some() => {
                s.paused = Some(why.to_string());
                s.issue = Some(RunIssue { at: now_ms(), text: paused_text(why) });
            }
            _ => {}
        }
    }
    // „Fortsetzen“ alone does not take up incomplete instructions.
    if p.get("enabled").and_then(Value::as_bool) == Some(true)
        && let Some(why) = s.paused.as_deref().or_else(|| incomplete(&s.prompt))
    {
        return Err(Error::invalid(format!("Der Zeitplan bleibt pausiert: {why} Prüfe zuerst den Auftrag.")));
    }
    if let Some(r) = opt_str(&p, "cron").filter(|r| !r.trim().is_empty()) {
        check_rule(&r)?;
        s.cron = Some(r);
        s.run_at = None;
    }
    // The model per schedule (#68); the chat it writes to follows on the next run.
    if let Some(b) = opt_str(&p, "backend").filter(|b| !b.is_empty()) {
        if c.state().backend(&b).is_none() {
            return Err(Error::not_found("Backend nicht gefunden"));
        }
        s.backend_id = b;
    }
    if let Some(m) = opt_str(&p, "model").filter(|m| !m.trim().is_empty()) {
        s.model_id = m.chars().take(200).collect();
    }
    if (p.get("backend").is_some() || p.get("model").is_some())
        && let Some(conv) = s.conversation_id.clone()
    {
        let (b, m) = (s.backend_id.clone(), s.model_id.clone());
        let _ = crate::commands::edit_conversation(&c, &conv, |x| {
            x.backend_id = b;
            x.model_id = m;
        });
    }
    update_one(&c, &s)?;
    Ok(json!({"next_run": next_run(&s, now_ms())}))
}

pub(crate) async fn delete(c: Ctx, p: Value) -> Result<Value> {
    let id = req_str(&p, "id")?;
    let mut all = load(&c);
    let before = all.len();
    all.retain(|x| x.id != id);
    if all.len() == before {
        return Err(Error::not_found("Zeitplan nicht gefunden"));
    }
    save(&c, &all)?;
    Ok(json!({}))
}

/// A removed bot's schedules (#226): the ones answering into its chat; their titles.
pub(crate) fn remove_for(c: &Ctx, conv: &str) -> Result<Vec<String>> {
    let mut all = load(c);
    let gone: Vec<String> = all.iter().filter(|x| x.conversation_id.as_deref() == Some(conv)).map(|x| x.title.clone()).collect();
    if gone.is_empty() {
        return Ok(gone);
    }
    all.retain(|x| x.conversation_id.as_deref() != Some(conv));
    save(c, &all)?;
    Ok(gone)
}

pub(crate) async fn run_now(c: Ctx, p: Value) -> Result<Value> {
    let id = req_str(&p, "id")?;
    let s = load(&c).into_iter().find(|x| x.id == id).ok_or_else(|| Error::not_found("Zeitplan nicht gefunden"))?;
    run(&c, s, false).await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A local time in the machine's zone, as the app uses it.
    fn at(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> jiff::ZonedDateTime {
        jiff::civil::date(y, mo, d).at(h, mi, 0, 0).to_zoned_datetime(TimeZone::system()).unwrap()
    }

    /// Berlin, independent of the machine's zone and of a time-zone database: summer time from
    /// the last Sunday in March 01:00 UTC to the last Sunday in October 01:00 UTC (in 2026:
    /// 29 March and 25 October).
    fn berlin() -> TimeZone {
        TimeZone::posix("CET-1CEST,M3.5.0,M10.5.0/3").unwrap()
    }

    fn ms(y: i16, mo: i8, d: i8, h: i8, mi: i8) -> i64 {
        jiff::tz::Offset::UTC.to_timestamp(jiff::civil::date(y, mo, d).at(h, mi, 0, 0)).unwrap().as_millisecond()
    }

    /// Nod #1315: monthly and rare rules. The 31st skips short months, 29 February comes round
    /// in a leap year, 30 February never; looking that far costs days, not minutes.
    #[test]
    fn monthly_and_rare_rules() {
        let on_31 = Cron::parse("0 8 31 * *").unwrap();
        // 31 Jan 09:00 Berlin (08:00 UTC): next is 31 March 08:00 Berlin, summer time (06:00 UTC).
        assert_eq!(on_31.next_after_in(&berlin(), ms(2026, 1, 31, 8, 0)), Some(ms(2026, 3, 31, 6, 0)));
        assert_eq!(on_31.next_after_in(&berlin(), ms(2026, 4, 1, 0, 0)), Some(ms(2026, 5, 31, 6, 0)), "not in April");
        let leap = Cron::parse("0 0 29 2 *").unwrap();
        assert_eq!(leap.next_after_in(&berlin(), ms(2026, 3, 1, 0, 0)), Some(ms(2028, 2, 28, 23, 0)));
        assert_eq!(leap.next_after(at(2026, 3, 1, 0, 0).timestamp().as_millisecond()), Some(at(2028, 2, 29, 0, 0).timestamp().as_millisecond()));
        let yearly = Cron::parse("0 7 1 9 *").unwrap();
        // 07:00 Berlin on 1 September 2027 is summer time, 05:00 UTC.
        assert_eq!(yearly.next_after_in(&berlin(), ms(2026, 9, 1, 6, 0)), Some(ms(2027, 9, 1, 5, 0)));
        let never = Cron::parse("0 9 30 2 *").unwrap();
        assert_eq!(never.next_after(now_ms()), None);
        assert!(check_rule("0 9 30 2 *").is_err() && check_rule("0 0 29 2 *").is_ok() && check_rule("0 8 31 * *").is_ok());
        // Every first Monday-or-1st (cron's OR) and the last days of the month by list.
        let ends = Cron::parse("0 18 28-31 * *").unwrap();
        assert_eq!(ends.next_after_in(&berlin(), ms(2026, 2, 27, 0, 0)), Some(ms(2026, 2, 28, 17, 0)));
        assert_eq!(ends.next_after_in(&berlin(), ms(2026, 2, 28, 18, 0)), Some(ms(2026, 3, 28, 17, 0)));
    }

    /// Clock changes: 02:30 on the spring night (skipped) runs once at 03:00; on the autumn night
    /// (twice) it runs the first time only.
    #[test]
    fn clock_changes_run_once() {
        let rule = Cron::parse("30 2 * * *").unwrap();
        // Spring: 29 March, 02:00–03:00 does not exist; 03:00 local is 01:00 UTC.
        assert_eq!(rule.next_after_in(&berlin(), ms(2026, 3, 28, 12, 0)), Some(ms(2026, 3, 29, 1, 0)));
        assert_eq!(rule.next_after_in(&berlin(), ms(2026, 3, 29, 1, 0)), Some(ms(2026, 3, 30, 0, 30)));
        // Autumn: 25 October, 02:30 happens at 00:30 and 01:30 UTC; only the first counts.
        assert_eq!(rule.next_after_in(&berlin(), ms(2026, 10, 24, 12, 0)), Some(ms(2026, 10, 25, 0, 30)));
        assert_eq!(rule.next_after_in(&berlin(), ms(2026, 10, 25, 0, 30)), Some(ms(2026, 10, 26, 1, 30)));
        // The daily run in the skipped hour is due once after the gap, and not again in the repeated hour.
        let s = Schedule {
            id: "s".into(),
            title: "t".into(),
            prompt: "p".into(),
            cron: Some("30 2 * * *".into()),
            run_at: None,
            backend_id: "b".into(),
            model_id: "m".into(),
            conversation_id: None,
            watch: false,
            enabled: true,
            last_run: Some(ms(2026, 3, 28, 1, 30)),
            last_result: None,
            created_at: 0,
            issue: None,
            missed_until: None,
            run_tokens: None,
            paused: None,
            signed_out: None,
        };
        assert!(due_in(&berlin(), &s, ms(2026, 3, 29, 1, 0) + 10_000), "the skipped 02:30 runs at 03:00");
        let ran = Schedule { last_run: Some(ms(2026, 10, 25, 0, 30) + 5_000), ..s };
        assert!(due_in(&berlin(), &Schedule { last_run: Some(ms(2026, 10, 24, 0, 30)), ..ran.clone() }, ms(2026, 10, 25, 0, 30) + 5_000));
        assert!(!due_in(&berlin(), &ran, ms(2026, 10, 25, 1, 30) + 5_000), "02:30 again an hour later does not run again");
    }

    /// `local_run` itself (#109): a wall-clock time the clock skips becomes the first minute
    /// after the gap, one it shows twice the earlier instant, any other time its one instant.
    #[test]
    fn local_run_in_the_gap_and_the_fold() {
        let tz = berlin();
        let day = |m: i8, d: i8| jiff::civil::date(2026, m, d);
        // Spring, 29 March: 02:00–02:59 do not exist; each runs at 03:00 local (01:00 UTC).
        for m in [0, 1, 30, 59] {
            assert_eq!(local_run(&tz, day(3, 29), 2, m), Some(ms(2026, 3, 29, 1, 0)), "02:{m:02}");
        }
        assert_eq!(local_run(&tz, day(3, 29), 1, 59), Some(ms(2026, 3, 29, 0, 59)), "before the gap");
        assert_eq!(local_run(&tz, day(3, 29), 3, 1), Some(ms(2026, 3, 29, 1, 1)), "after the gap");
        // Autumn, 25 October: 02:00–02:59 happen twice (00:xx and 01:xx UTC); the first counts.
        assert_eq!(local_run(&tz, day(10, 25), 2, 0), Some(ms(2026, 10, 25, 0, 0)));
        assert_eq!(local_run(&tz, day(10, 25), 2, 30), Some(ms(2026, 10, 25, 0, 30)));
        assert_eq!(local_run(&tz, day(10, 25), 2, 59), Some(ms(2026, 10, 25, 0, 59)));
        assert_eq!(local_run(&tz, day(10, 25), 1, 59), Some(ms(2026, 10, 24, 23, 59)), "before the fold");
        assert_eq!(local_run(&tz, day(10, 25), 3, 0), Some(ms(2026, 10, 25, 2, 0)), "after the fold");
        // Ordinary days and times that do not exist at all.
        assert_eq!(local_run(&tz, day(1, 15), 7, 0), Some(ms(2026, 1, 15, 6, 0)));
        assert_eq!(local_run(&tz, day(7, 15), 7, 0), Some(ms(2026, 7, 15, 5, 0)));
        assert_eq!(local_run(&tz, day(7, 15), 24, 0), None);
        assert_eq!(local_run(&tz, day(7, 15), 7, 60), None);
        assert_eq!(local_run(&tz, day(7, 15), 300, 0), None);
        // `earliest` alone (parse_when, connected calendars): nothing in the gap, the first in the fold.
        assert_eq!(crate::earliest(&tz, day(3, 29).at(2, 30, 0, 0)), None);
        assert_eq!(crate::earliest(&tz, day(10, 25).at(2, 30, 0, 0)).map(|t| t.as_millisecond()), Some(ms(2026, 10, 25, 0, 30)));
    }

    #[test]
    fn cron_rules() {
        let weekdays_7 = Cron::parse("0 7 * * 1-5").unwrap();
        assert!(weekdays_7.matches(&at(2026, 11, 23, 7, 0).datetime())); // Monday
        assert!(!weekdays_7.matches(&at(2026, 11, 22, 7, 0).datetime())); // Sunday
        assert!(!weekdays_7.matches(&at(2026, 11, 23, 7, 1).datetime()));
        let every_15 = Cron::parse("*/15 * * * *").unwrap();
        assert!(every_15.matches(&at(2026, 1, 1, 3, 45).datetime()) && !every_15.matches(&at(2026, 1, 1, 3, 46).datetime()));
        let sunday = Cron::parse("30 18 * * 7").unwrap();
        assert!(sunday.matches(&at(2026, 11, 22, 18, 30).datetime()));
        // Day of month OR weekday when both are given.
        let either = Cron::parse("0 9 1 * 1").unwrap();
        assert!(either.matches(&at(2026, 12, 1, 9, 0).datetime()) && either.matches(&at(2026, 11, 23, 9, 0).datetime()));
        let next = weekdays_7.next_after(at(2026, 11, 21, 12, 0).timestamp().as_millisecond()).unwrap();
        assert_eq!(next, at(2026, 11, 23, 7, 0).timestamp().as_millisecond());
        for bad in ["", "* * * *", "61 * * * *", "* * * * 8", "*/0 * * * *", "a b c d e", "5-1 * * * *"] {
            assert!(Cron::parse(bad).is_err(), "{bad}");
        }
    }

    fn daily_at_seven(created_at: i64) -> Schedule {
        Schedule {
            id: "s".into(),
            title: "t".into(),
            prompt: "p".into(),
            cron: Some("0 7 * * *".into()),
            run_at: None,
            backend_id: "b".into(),
            model_id: "m".into(),
            conversation_id: None,
            watch: false,
            enabled: true,
            last_run: None,
            last_result: None,
            created_at,
            issue: None,
            missed_until: None,
            run_tokens: None,
            paused: None,
            signed_out: None,
        }
    }

    /// Ticks every 20 s from `from` to `to` (both included); the runs started on the way.
    fn ticks(clock: &mut Clock, all: &[Schedule], from: i64, to: i64) -> Vec<(i64, Plan)> {
        let mut out = Vec::new();
        let (tz, mut t) = (berlin(), from);
        while t <= to {
            let plan = clock.plan(&tz, all, t);
            if plan != Plan::default() {
                out.push((t, plan));
            }
            t += TICK_MS;
        }
        out
    }

    /// #194: a run time that passed while AIS.ChatCraft was not running is told at the start,
    /// once per time (`missed_until`), and never started late.
    #[test]
    fn missed_runs_are_found_at_the_start() {
        let s = daily_at_seven(ms(2026, 12, 1, 12, 0));
        let start = ms(2026, 12, 3, 9, 0);
        let plan = Clock::default().plan(&berlin(), std::slice::from_ref(&s), start);
        assert_eq!(plan.run, Vec::<String>::new(), "missed runs are not made up");
        assert_eq!(plan.missed, vec![("s".to_string(), ms(2026, 12, 3, 6, 0), 2, Missed::NotRunning)], "07:00 Berlin on 2 and 3 December");
        let told = Schedule { missed_until: Some(ms(2026, 12, 3, 6, 0)), ..s.clone() };
        assert!(Clock::default().plan(&berlin(), &[told], start).missed.is_empty(), "told once");
        let ran = Schedule { last_run: Some(ms(2026, 12, 3, 6, 0)), ..s.clone() };
        assert!(Clock::default().plan(&berlin(), &[ran], start).missed.is_empty());
        let paused = Schedule { enabled: false, ..s };
        assert_eq!(Clock::default().plan(&berlin(), &[paused], start), Plan::default());
    }

    /// #194, as Nod v0.10.7: after a sleep the computer must stay awake for SETTLE_MS before a
    /// due run starts; the run then starts once. A run time slept through is missed.
    #[test]
    fn a_run_waits_until_the_computer_stayed_awake() {
        let all = [daily_at_seven(ms(2026, 12, 3, 4, 0))];
        let mut clock = Clock::default();
        let six = ms(2026, 12, 3, 5, 0); // 06:00 Berlin
        assert!(ticks(&mut clock, &all, six, six + 40_000).is_empty());
        // Asleep from 06:00:40 to 07:00:10 (Berlin): the 07:00 run comes due at the wake.
        let wake = ms(2026, 12, 3, 6, 0) + 10_000;
        let after = ticks(&mut clock, &all, wake, wake + 5 * 60_000);
        assert_eq!(after.len(), 1, "one decision after the wake: {after:?}");
        let (t, plan) = &after[0];
        assert!(*t >= wake + SETTLE_MS && *t < wake + SETTLE_MS + TICK_MS, "starts once settled, at {}", t - wake);
        assert_eq!(plan.run, vec!["s".to_string()]);
        assert!(plan.missed.is_empty());

        // Slept through 07:00 and woke at 07:30: missed, told at the wake, not started.
        let mut clock = Clock::default();
        ticks(&mut clock, &all, six, six + 40_000);
        let late = ms(2026, 12, 3, 6, 30);
        let plan = clock.plan(&berlin(), &all, late);
        assert_eq!(plan.missed, vec![("s".to_string(), ms(2026, 12, 3, 6, 0), 1, Missed::Slept)]);
        assert!(ticks(&mut clock, &all, late + TICK_MS, late + 10 * 60_000).is_empty(), "never started late");
    }

    /// #194: a computer that wakes for a moment (a dark wake) and sleeps again starts nothing;
    /// the run it held is told as missed at the next wake.
    #[test]
    fn a_short_wake_starts_nothing() {
        let all = [daily_at_seven(ms(2026, 12, 3, 4, 0))];
        let mut clock = Clock::default();
        let six = ms(2026, 12, 3, 5, 0);
        ticks(&mut clock, &all, six, six + 40_000);
        let blink = ms(2026, 12, 3, 6, 0) + 10_000;
        assert!(ticks(&mut clock, &all, blink, blink + 40_000).is_empty(), "held while settling");
        let morning = ms(2026, 12, 3, 7, 0);
        let plan = clock.plan(&berlin(), &all, morning);
        assert!(plan.run.is_empty());
        assert_eq!(plan.missed, vec![("s".to_string(), ms(2026, 12, 3, 6, 0), 1, Missed::Slept)]);
    }

    #[test]
    fn missed_and_failed_runs_read_as_one_sentence() {
        let now = at(2026, 12, 3, 9, 0).timestamp().as_millisecond();
        let today = at(2026, 12, 3, 7, 0).timestamp().as_millisecond();
        let text = missed_text(today, 1, Missed::Slept, now);
        assert_eq!(
            text,
            "Der Lauf um 07:00 ist ausgefallen: Der Rechner hat zu der Zeit geschlafen. Verpasste Läufe werden nicht nachgeholt; „Jetzt ausführen“ startet ihn sofort."
        );
        let older = at(2026, 12, 1, 7, 0).timestamp().as_millisecond();
        assert!(missed_text(older, 3, Missed::NotRunning, now).starts_with("Der Lauf am 01.12. um 07:00 (und 2 frühere) ist ausgefallen: AIS.ChatCraft lief"));
        assert!(
            missed_text(at(2026, 12, 2, 7, 0).timestamp().as_millisecond(), 2, Missed::Slept, now).starts_with("Der Lauf gestern um 07:00 (und ein früherer)")
        );
        assert!(failure_text(&Error::auth("x")).contains("neu anmelden"));
        assert!(failure_text(&Error::network("x")).contains("nicht erreichbar"));
        assert!(failure_text(&Error::new(ErrorKind::Busy, "429 Too Many Requests")).contains("429 Too Many Requests"));
        assert!(failure_text(&Error::new(ErrorKind::Quota, "402")).contains("Kontingent"));
    }

    #[test]
    fn due_once_per_minute() {
        let s = Schedule {
            id: "s".into(),
            title: "t".into(),
            prompt: "p".into(),
            cron: Some("0 7 * * *".into()),
            run_at: None,
            backend_id: "b".into(),
            model_id: "m".into(),
            conversation_id: None,
            watch: false,
            enabled: true,
            last_run: None,
            last_result: None,
            created_at: 0,
            issue: None,
            missed_until: None,
            run_tokens: None,
            paused: None,
            signed_out: None,
        };
        let seven = at(2026, 11, 23, 7, 0).timestamp().as_millisecond() + 5_000;
        assert!(due(&s, seven));
        let ran = Schedule { last_run: Some(seven), ..s.clone() };
        assert!(!due(&ran, seven + 20_000), "not twice in the same minute");
        assert!(due(&Schedule { last_run: Some(seven - 86_400_000), ..s.clone() }, seven));
        let once = Schedule { cron: None, run_at: Some(seven), ..s };
        assert!(!due(&once, seven - 1) && due(&once, seven) && !due(&Schedule { last_run: Some(seven), ..once }, seven + 1));
    }

    #[test]
    fn when_phrases() {
        let now = at(2026, 11, 23, 12, 0).timestamp().as_millisecond();
        assert_eq!(parse_when("in 30 min", now), Some(now + 30 * 60_000));
        assert_eq!(parse_when("in 2 Tagen", now), Some(now + 2 * 86_400_000));
        assert_eq!(parse_when("morgen 7:30", now), Some(at(2026, 11, 24, 7, 30).timestamp().as_millisecond()));
        assert_eq!(parse_when("morgen", now), Some(at(2026, 11, 24, 8, 0).timestamp().as_millisecond()));
        assert_eq!(parse_when("2026-12-04 08:00", now), Some(at(2026, 12, 4, 8, 0).timestamp().as_millisecond()));
        assert_eq!(parse_when("heute um 25:00", now), None);
        assert_eq!(parse_when("irgendwann", now), None);
        assert_eq!(parse_when("in 99999999999999 Wochen", now), None);
    }
}
