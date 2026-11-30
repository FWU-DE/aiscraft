//! „Neu in Version X“ (#153): the release notes of `CHANGELOG.md`, built into the program, shown
//! once after an update and again on request (`app.whats_new`), without browser or network.
//!
//! The engine remembers the newest version whose notes were shown (store key `whats_new`). At
//! start, when the running version is newer, the state carries the sections since then
//! ([`WhatsNew`]); the window closes with `app.whats_new_seen`, which remembers the version. A
//! fresh profile (first start, nothing in it yet) gets no window, the welcome does that job; a
//! profile from before this feature (≤ 0.4.0, no version remembered) sees the current section.
//! A nightly (`0.5.0-nightly.20261201`) shows the section of the version it leads to.

use aiscraft_core::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::Ctx;
use crate::commands::CommandSpec;
use crate::update::CURRENT_VERSION;

/// The notes, German, one `## <version> (<date>)` section per version, newest first.
pub const CHANGELOG: &str = include_str!("../../../CHANGELOG.md");

/// Store key of the newest version whose notes were shown.
const SEEN_KEY: &str = "whats_new";

/// Caps for the parser: the text read, the sections kept, the text of one section.
const MAX_TEXT: usize = 1_000_000;
const MAX_SECTIONS: usize = 200;
const MAX_BODY: usize = 20_000;
const MAX_HEADING: usize = 200;

/// One version's notes.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChangelogSection {
    /// `0.5.0`.
    pub version: String,
    /// What stands in brackets after the version: a date (`2026-11-26`) or „in Vorbereitung“.
    pub date: String,
    /// Markdown.
    pub body: String,
}

/// The open window „Neu in Version X“.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WhatsNew {
    /// The version the window is about (the running one, for a nightly the one it leads to).
    pub version: String,
    /// Newest first.
    pub sections: Vec<ChangelogSection>,
    /// Shown by itself after an update (not opened by the person).
    pub after_update: bool,
    /// Counts up with every opening in this run (`State::whats_new_openings`), so the window
    /// opens again after it was closed.
    pub opened: u64,
}

/// What is remembered (store key `whats_new`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Seen {
    /// The newest version whose notes were shown (`0.4.0`).
    version: Option<String>,
}

/// `major.minor.patch` of a version, without pre-release or build (`0.5.0-nightly.1` → 0.5.0).
fn triple(version: &str) -> Option<(u64, u64, u64)> {
    let v = craft_update::parse_version(version.trim())?;
    Some((v.major, v.minor, v.patch))
}

/// Whether the version carries a pre-release suffix (a nightly).
fn pre_release(version: &str) -> bool {
    craft_update::parse_version(version.trim()).is_some_and(|v| !v.pre.is_empty())
}

/// The sections of a changelog: each `## <version> …` line starts one, the text up to the next
/// such line is its body. Lines before the first section, and sections whose heading starts
/// with no version, are left out. Never panics; everything is capped.
pub fn parse(text: &str) -> Vec<ChangelogSection> {
    // Cut on a character boundary.
    let mut end = MAX_TEXT.min(text.len());
    while end > 0 && !text.is_char_boundary(end) {
        end -= 1;
    }
    let text = text.get(..end).unwrap_or("");
    let mut out: Vec<ChangelogSection> = Vec::new();
    let mut current: Option<ChangelogSection> = None;
    let finish = |s: Option<ChangelogSection>, out: &mut Vec<ChangelogSection>| {
        if let Some(mut s) = s
            && out.len() < MAX_SECTIONS
        {
            s.body = s.body.trim().to_string();
            out.push(s);
        }
    };
    for line in text.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            finish(current.take(), &mut out);
            let heading: String = heading.trim().chars().take(MAX_HEADING).collect();
            let version = heading.split_whitespace().next().unwrap_or("").trim_start_matches('v').to_string();
            if triple(&version).is_none() {
                continue;
            }
            let date = heading.split_once('(').and_then(|(_, rest)| rest.split_once(')')).map(|(d, _)| d.trim().to_string()).unwrap_or_default();
            current = Some(ChangelogSection { version, date, body: String::new() });
        } else if line.starts_with("# ") && current.is_none() {
            // The document's title.
        } else if let Some(s) = current.as_mut()
            && s.body.len().saturating_add(line.len()) < MAX_BODY
        {
            s.body.push_str(line);
            s.body.push('\n');
        }
    }
    finish(current.take(), &mut out);
    out
}

/// The built-in sections, parsed once.
pub fn changelog() -> &'static [ChangelogSection] {
    static ALL: std::sync::OnceLock<Vec<ChangelogSection>> = std::sync::OnceLock::new();
    ALL.get_or_init(|| parse(CHANGELOG))
}

/// The version the notes of `running` are about: the running version itself, or for a nightly
/// the oldest section at or above its version (the release it leads to), if there is one.
fn target(sections: &[ChangelogSection], running: &str) -> Option<(u64, u64, u64)> {
    let base = triple(running)?;
    if !pre_release(running) {
        return Some(base);
    }
    Some(sections.iter().filter_map(|s| triple(&s.version)).filter(|v| *v >= base).min().unwrap_or(base))
}

/// The sections newer than `seen` (all without) up to `running`'s target, newest first.
pub fn sections_between(sections: &[ChangelogSection], seen: Option<&str>, running: &str) -> (String, Vec<ChangelogSection>) {
    let Some(upper) = target(sections, running) else { return (running.to_string(), Vec::new()) };
    let lower = seen.and_then(triple);
    let mut picked: Vec<ChangelogSection> =
        sections.iter().filter(|s| triple(&s.version).is_some_and(|v| v <= upper && lower.is_none_or(|l| v > l))).cloned().collect();
    picked.sort_by_key(|s| std::cmp::Reverse(triple(&s.version)));
    (format!("{}.{}.{}", upper.0, upper.1, upper.2), picked)
}

fn seen(c: &Ctx) -> Seen {
    c.store(|st| Ok(st.setting(SEEN_KEY)?.and_then(|v| serde_json::from_value(v).ok()))).ok().flatten().unwrap_or_default()
}

fn remember(c: &Ctx, version: &str) -> Result<()> {
    let old = seen(c).version;
    // Never back: a newer version shown before (a later build, a nightly) stays.
    if old.as_deref().and_then(triple).is_some_and(|o| triple(version).is_none_or(|v| o >= v)) {
        return Ok(());
    }
    c.store(|st| st.set_setting(SEEN_KEY, &serde_json::to_value(Seen { version: Some(version.to_string()) })?))
}

/// Whether this profile was used before: chats (also archived or in the trash), a signed-in
/// service, memory or projects.
fn used_before(c: &Ctx) -> bool {
    let st = c.state();
    !st.conversations.is_empty() || !st.trash.is_empty() || !st.memory.is_empty() || !st.projects.is_empty() || st.backends.iter().any(|b| b.has_secret)
}

/// At start: open the window when the running version is newer than the one last shown.
pub(crate) fn start(c: &Ctx) {
    start_as(c, CURRENT_VERSION);
}

/// [`start`] for a given running version (tests).
pub(crate) fn start_as(c: &Ctx, running: &str) {
    let remembered = seen(c).version;
    let Some(now) = triple(running) else { return };
    let (version, sections) = match remembered.as_deref() {
        // A fresh profile: no window (the welcome does that job), only remember.
        None if !used_before(c) => {
            if let Err(e) = remember(c, &format!("{}.{}.{}", now.0, now.1, now.2)) {
                log::debug!("Was ist neu: {e}");
            }
            return;
        }
        // From before this window (≤ 0.4.0): the current version's notes.
        None => {
            let (version, sections) = sections_between(changelog(), None, running);
            let only: Vec<ChangelogSection> = sections.into_iter().filter(|s| triple(&s.version) == triple(&version)).collect();
            (version, only)
        }
        Some(seen) => sections_between(changelog(), Some(seen), running),
    };
    if sections.is_empty() {
        return;
    }
    c.update(|st| {
        st.whats_new_openings = st.whats_new_openings.saturating_add(1);
        let opened = st.whats_new_openings;
        st.whats_new = Some(WhatsNew { version, sections, after_update: true, opened });
    });
}

/// `app.whats_new`: open the window. After an update it shows what is new since the version
/// last shown; asked for later, every version up to the running one.
pub(crate) fn open(c: &Ctx) -> Result<Value> {
    let (version, sections) = sections_between(changelog(), None, CURRENT_VERSION);
    if sections.is_empty() {
        return Err(Error::not_found(format!("Für Version {CURRENT_VERSION} sind keine Neuerungen eingetragen.")));
    }
    let shown = c.update(|st| {
        st.whats_new_openings = st.whats_new_openings.saturating_add(1);
        let opened = st.whats_new_openings;
        let keep = st.whats_new.as_ref().filter(|w| w.after_update).cloned();
        let w = match keep {
            Some(mut w) => {
                w.opened = opened;
                w
            }
            None => WhatsNew { version: version.clone(), sections: sections.clone(), after_update: false, opened },
        };
        st.whats_new = Some(w.clone());
        w
    });
    Ok(json!({"version": shown.version, "sections": shown.sections.iter().map(|s| s.version.clone()).collect::<Vec<_>>()}))
}

/// `app.whats_new_seen`: close the window and remember its version, so it does not come again.
pub(crate) fn seen_now(c: &Ctx) -> Result<Value> {
    let closed = c.update(|st| st.whats_new.take());
    let version = closed.as_ref().map(|w| w.version.clone()).or_else(|| target(changelog(), CURRENT_VERSION).map(|v| format!("{}.{}.{}", v.0, v.1, v.2)));
    if let Some(v) = &version {
        remember(c, v)?;
    }
    Ok(json!({"closed": closed.is_some(), "seen": seen(c).version}))
}

pub(crate) static COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "app.whats_new",
        label: "Was ist neu",
        group: "Hilfe",
        shortcut: None,
        params: "",
        palette: true,
        run: |c, _| Box::pin(async move { open(&c) }),
    },
    CommandSpec {
        id: "app.whats_new_seen",
        label: "„Was ist neu“ schließen",
        group: "Hilfe",
        shortcut: None,
        params: "",
        palette: false,
        run: |c, _| Box::pin(async move { seen_now(&c) }),
    },
];

#[cfg(test)]
mod unit {
    use super::*;

    /// A release without notes fails CI: the version in Cargo.toml (without a nightly's suffix)
    /// has its section in CHANGELOG.md, with text.
    #[test]
    fn the_running_version_has_a_changelog_section() {
        let base = triple(CURRENT_VERSION).map(|v| format!("{}.{}.{}", v.0, v.1, v.2)).unwrap();
        let section = changelog().iter().find(|s| s.version == base);
        assert!(section.is_some_and(|s| !s.body.is_empty()), "CHANGELOG.md braucht einen Abschnitt „## {base} (Datum)“ mit Text");
        // Newest first, each version once, each with a date or a note in brackets.
        let versions: Vec<_> = changelog().iter().filter_map(|s| triple(&s.version)).collect();
        assert!(versions.windows(2).all(|w| w[0] > w[1]), "Abschnitte absteigend und eindeutig: {versions:?}");
        assert!(changelog().iter().all(|s| !s.date.is_empty()), "jeder Abschnitt nennt ein Datum");
        assert!(changelog().iter().any(|s| s.version == "0.5.0" && s.body.contains("Projekte")));
    }

    #[test]
    fn the_parser_takes_hostile_text() {
        assert!(parse("").is_empty());
        assert!(parse("## \n## kaputt (x)\n## (\n## x1.2\n").is_empty());
        let s = parse("# Titel\nVorwort\n## v1.2.3 (2026-01-01)\n- eins\n## 1.0.0\nzwei\n");
        assert_eq!(s.len(), 2);
        assert_eq!((s[0].version.as_str(), s[0].date.as_str(), s[0].body.as_str()), ("1.2.3", "2026-01-01", "- eins"));
        assert_eq!((s[1].date.as_str(), s[1].body.as_str()), ("", "zwei"));
        let many = "## 1.0.0 (x)\n".repeat(MAX_SECTIONS + 50);
        assert_eq!(parse(&many).len(), MAX_SECTIONS);
        let long = format!("## 1.0.0 (x)\n{}", "ä".repeat(MAX_TEXT));
        assert!(parse(&long)[0].body.len() <= MAX_BODY);
        assert!(parse(&"ü".repeat(MAX_TEXT + 3)).is_empty());
    }

    #[test]
    fn sections_since_the_last_shown_version() {
        let s = parse("## 0.5.0 (bald)\nfünf\n## 0.4.0 (b)\nvier\n## 0.3.0 (a)\ndrei\n## 0.2.2 (a)\nzwei\n");
        let versions = |(v, s): (String, Vec<ChangelogSection>)| (v, s.into_iter().map(|s| s.version).collect::<Vec<_>>());
        assert_eq!(versions(sections_between(&s, Some("0.2.2"), "0.4.0")), ("0.4.0".into(), vec!["0.4.0".into(), "0.3.0".into()]));
        assert_eq!(versions(sections_between(&s, Some("0.4.0"), "0.4.0")).1, Vec::<String>::new());
        assert_eq!(versions(sections_between(&s, Some("0.5.0"), "0.4.0")).1, Vec::<String>::new(), "a downgrade shows nothing");
        // Nightlies show the section of the version they lead to.
        assert_eq!(versions(sections_between(&s, Some("0.4.0"), "0.5.0-nightly.20261201")), ("0.5.0".into(), vec!["0.5.0".into()]));
        assert_eq!(versions(sections_between(&s, Some("0.4.0"), "0.4.1-nightly.20261201")), ("0.5.0".into(), vec!["0.5.0".into()]));
        assert_eq!(versions(sections_between(&s, Some("0.5.0"), "0.5.1-nightly.1")), ("0.5.1".into(), vec![]));
        assert_eq!(versions(sections_between(&s, None, "kaputt")).1, Vec::<String>::new());
    }
}
