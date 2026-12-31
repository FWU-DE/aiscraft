//! Updates: asks GitHub (`FWU-DE/aiscraft` releases, via craft-update) whether a newer published
//! release exists, keeps the answer in [`UpdateState`](crate::UpdateState), and after the
//! person's yes („Jetzt aktualisieren“, `app.update_now`) lets craft-update download this
//! computer's package, check it against the release's `SHA256SUMS.txt` (on Windows also the
//! signature), put it in place and start the restart helper.
//!
//! An unsigned package (none of our releases is signed yet, #58, #251) is refused by craft-update. When
//! the running copy carries no publisher's signature either, nothing is lost by taking it anyway:
//! the card warns and offers „Trotzdem installieren“ (`app.update_now` with `unsigned: true`),
//! which downloads the package against `SHA256SUMS.txt` and installs it with craft-update's own
//! macOS installer, minus the signature check.
//!
//! Background checks run at start and then at most once an hour, and stay silent on errors; the
//! manual check (`app.check_update`) says what went wrong. Nothing is downloaded or installed
//! without the yes. „Später“ (`app.update_later`) hides the hint for some hours, or until the
//! next start.
//!
//! Engines in memory (tests, the offscreen snapshot) never reach the network: their feed is off
//! unless a test hands them release JSON ([`crate::Engine::set_update_feed`]), and they never
//! install or restart; tests point the download at a local server and replace the restart
//! (`use_test_install`).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use aiscraft_core::{Error, Result};
use craft_update::install::Checked;
use craft_update::self_update::{self, Install};
use craft_update::{JobPhase, Paths, Platform, Release, Stop};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::CommandSpec;
use crate::{Ctx, NoticeLevel, UpdateInfo, UpdatePhase, UpdateProgress};

/// Where releases are published. Only published releases count (CI makes drafts).
pub(crate) const REPO: &str = "FWU-DE/aiscraft";

/// The running version.
pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

/// At most one background request to the release list per hour.
const HOUR_MS: i64 = 3600 * 1000;

/// How often the background loop looks whether an hour has passed or „Später“ ran out. It asks
/// nothing by itself; [`check`] decides whether a request goes out.
const TICK: std::time::Duration = std::time::Duration::from_secs(5 * 60);

/// „Später“ without hours, and its bounds (a week at most).
const LATER_HOURS: f64 = 4.0;
const LATER_MAX_HOURS: f64 = 168.0;

/// Release notes kept in the state (the full text is on the release page).
const MAX_NOTES: usize = 4000;

/// The composer text kept across the update's restart.
const MAX_DRAFT: usize = 100_000;

/// Store key of the composer text kept across the restart.
const DRAFT_KEY: &str = "update_draft";

/// The first part of every release package's name (`aischatcraft-0.2.0-windows-x64.msi`).
pub(crate) const ASSET_STEM: &str = "aischatcraft";

/// The desktop app's program (`aiscraft`, `aiscraft.exe`). Only it replaces itself; the CLI and
/// other programs that open an engine never do.
const GUI_PROGRAM: &str = "aiscraft";

/// What `last` answers in tests instead of letting craft-update install: the download is
/// checked, nothing is replaced and no helper starts.
const TEST_READY: &str = "aiscraft-test: bereit, kein Austausch";

/// AIS.ChatCraft as craft-update knows it; the self-update looks for packages named after
/// [`ASSET_STEM`].
static APP: craft_update::App = craft_update::App {
    developer: "FWU",
    bundle_id_override: Some("ai.uds.aischatcraft"),
    ..craft_update::App::new(ASSET_STEM, "AIS.ChatCraft", "Native client for AIS.chat", REPO)
};

/// When this program was started as craft-update's restart helper (Windows: it waits for the
/// old copy to exit, runs the new MSI or unpacks the portable zip, then starts the app), does that
/// and returns its result; `None` for a normal start. `args` without the program name. Called first
/// thing in `main`; elsewhere and on other systems it is always `None`.
pub fn finish_update_helper(args: &[std::ffi::OsString]) -> Option<std::result::Result<(), String>> {
    craft_update::self_update::finish(&APP, args)
}

/// Where an engine gets its release list from.
#[derive(Debug, Clone, Default)]
pub(crate) enum Feed {
    /// No checks (engines in memory, `AISCRAFT_NO_UPDATE_CHECK`).
    #[default]
    Off,
    /// `https://api.github.com/repos/FWU-DE/aiscraft/releases` (the real app).
    GitHub,
    /// A release list (JSON as GitHub sends it) or the error a check should report (tests, demo).
    Scripted(std::result::Result<String, String>),
}

/// The update's moving parts that are not state: the release found, the running download, the
/// prepared restart. One per engine.
#[derive(Default)]
pub(crate) struct Runtime {
    /// Requests to the release list so far (the gates count them).
    pub(crate) requests: AtomicUsize,
    /// Restarts that would have run (tests; the real app ends instead).
    pub(crate) restarts: AtomicUsize,
    /// The release the last check found, with its packages, for „Jetzt aktualisieren“.
    release: Mutex<Option<Release>>,
    /// The running download, so „Abbrechen“ can stop it.
    stop: Mutex<Option<Arc<Stop>>>,
    /// The checked update, waiting for the restart.
    restart: Mutex<Option<Pending>>,
    /// Tests: packages come from this local server and nothing is installed.
    test: Mutex<Option<TestInstall>>,
}

/// An update ready for the restart.
enum Pending {
    /// craft-update's restart helper, started when the window closes.
    Helper(self_update::Restart),
    /// An unsigned update already in place (macOS): this app bundle opens once we have exited.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Open(std::path::PathBuf),
    /// Tests: the restart only counts.
    Test,
}

#[derive(Debug, Clone)]
struct TestInstall {
    /// `http://127.0.0.1:<port>`: each package of the release is fetched from `<mirror>/<name>`.
    mirror: String,
    /// craft-update's folders (downloads) for this test.
    dir: std::path::PathBuf,
    /// The package fails the signature check, like an unsigned macOS app does.
    unsigned: bool,
}

/// What craft-update reports when a package fails only because of its signature.
const UNSIGNED_TEST_ERROR: &str = "the app isn't signed by its developer, so it wasn't installed";

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Tests: fetch packages from `mirror` (a local server) into `dir`, as if this copy were an
/// AppImage on Linux x86-64, and never install or restart. Only for engines in memory.
#[cfg(test)]
pub(crate) fn use_test_install(c: &Ctx, mirror: &str, dir: std::path::PathBuf) -> Result<()> {
    if c.0.pictures_online {
        return Err(Error::refused("Nur ohne Datenordner (Tests, Vorschau) erlaubt"));
    }
    *lock(&c.0.update_job.test) = Some(TestInstall { mirror: mirror.trim_end_matches('/').to_string(), dir, unsigned: false });
    c.update(|st| st.update.can_install = true);
    Ok(())
}

/// Tests: from now on the package fails the signature check (an unsigned build).
#[cfg(test)]
pub(crate) fn use_unsigned_test_package(c: &Ctx) -> Result<()> {
    let mut test = lock(&c.0.update_job.test);
    let t = test.as_mut().ok_or_else(|| Error::refused("Nur nach use_test_install"))?;
    t.unsigned = true;
    Ok(())
}

/// What is remembered between starts (store key `update`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct Saved {
    /// Last finished check (ms), successful or not.
    last_check: i64,
    /// The newest published release the last successful check found, if newer than the version
    /// that ran then.
    latest: Option<UpdateInfo>,
    /// "Diese Version überspringen": no hint for this version (or older).
    skipped: Option<String>,
}

fn saved(c: &Ctx) -> Saved {
    c.store(|st| Ok(st.setting("update")?.and_then(|v| serde_json::from_value(v).ok()))).ok().flatten().unwrap_or_default()
}

fn save(c: &Ctx, s: &Saved) -> Result<()> {
    c.store(|st| st.set_setting("update", &serde_json::to_value(s)?))
}

fn newer(version: &str, than: &str) -> bool {
    match (craft_update::parse_version(version), craft_update::parse_version(than)) {
        (Some(v), Some(t)) => craft_update::version::offers_update(&v, &t),
        _ => false,
    }
}

/// The hint to show for `latest`: newer than what runs and not skipped.
fn offer(latest: Option<UpdateInfo>, skipped: Option<&str>) -> Option<UpdateInfo> {
    latest.filter(|l| newer(&l.version, CURRENT_VERSION) && skipped.is_none_or(|s| newer(&l.version, s)))
}

/// At start: show what the last check found, bring back a draft kept across an update's restart,
/// say how the last update ended, then check in the background now and every hour while the
/// setting is on.
pub(crate) fn start(c: &Ctx) {
    let s = saved(c);
    let available = offer(s.latest.clone(), s.skipped.as_deref());
    c.update(|st| {
        st.update.current = CURRENT_VERSION.into();
        st.update.last_check = s.last_check;
        st.update.skipped = s.skipped.clone();
        st.update.available = available;
    });
    restore_draft(c);
    if !matches!(feed(c), Feed::GitHub) {
        return;
    }
    let ctx = c.clone();
    c.spawn(async move {
        // Whether this copy can replace itself: craft-update knows how it was installed (and on
        // Windows checks the signature), so it runs off the window's thread.
        let probe = ctx.clone();
        let can = tokio::task::spawn_blocking(move || {
            report_last_update(&probe);
            this_copy_updates_itself()
        })
        .await
        .unwrap_or(false);
        ctx.update(|st| st.update.can_install = can);
        // Let the window come up first; the check is never urgent.
        tokio::time::sleep(std::time::Duration::from_secs(5)).await;
        loop {
            if let Err(e) = check(&ctx, true).await {
                log::debug!("Update-Prüfung: {e}");
            }
            tokio::time::sleep(TICK).await;
        }
    });
}

/// Whether the running program is the desktop app in an installation craft-update can replace
/// (AppImage, Flatpak bundle, macOS app, …). Anything else gets the download link, as before.
fn this_copy_updates_itself() -> bool {
    let Ok(exe) = std::env::current_exe() else { return false };
    if exe.file_stem().and_then(|s| s.to_str()) != Some(GUI_PROGRAM) {
        return false;
    }
    // craft-update's Windows helper only finishes a program named after the release stem
    // (`aischatcraft.exe`); ours is `aiscraft.exe`, and the packages are not signed yet (#58).
    // Until both are settled, Windows gets the download link.
    if cfg!(windows) {
        return false;
    }
    self_update::is_self_updating(&APP)
}

/// After the restart into a new version: say how the update ended (craft-update's records).
fn report_last_update(c: &Ctx) {
    let Ok(paths) = Paths::for_app(&APP) else { return };
    match self_update::take_outcome(&paths, CURRENT_VERSION) {
        Some(self_update::Outcome::Installed(v)) => {
            c.notice(NoticeLevel::Info, format!("AIS.ChatCraft ist jetzt auf Version {v} aktualisiert."));
        }
        Some(self_update::Outcome::Failed(why)) => {
            c.notice(NoticeLevel::Warning, format!("Das letzte Update ließ sich nicht installieren: {}", install_german(&why)));
        }
        None => {}
    }
}

/// The composer text the update's restart kept, back into the composer (once).
fn restore_draft(c: &Ctx) {
    let draft = c.store(|st| st.setting(DRAFT_KEY)).ok().flatten();
    let Some(text) = draft.as_ref().and_then(Value::as_str).map(str::to_string) else { return };
    if c.store(|st| st.delete_setting(DRAFT_KEY)).is_ok() && !text.trim().is_empty() {
        crate::templates::fill_composer(c, text, true);
    }
}

/// „Später“ ran out: show the hint again, from what the last check found (no request).
fn reoffer(c: &Ctx, now: i64) {
    let remind_at = c.state().update.remind_at;
    if remind_at == 0 || now < remind_at {
        return;
    }
    let s = saved(c);
    c.update(|st| {
        st.update.remind_at = 0;
        let dismissed = st.update.dismissed.clone();
        st.update.available = offer(s.latest.clone(), s.skipped.as_deref()).filter(|a| dismissed.as_deref().is_none_or(|d| newer(&a.version, d)));
    });
}

fn feed(c: &Ctx) -> Feed {
    lock(&c.0.update_feed).clone()
}

/// The release list, as craft-update reads it: the newest published, stable release, if it is
/// newer than the running version. Counts the request.
async fn fetch(c: &Ctx, feed: Feed) -> std::result::Result<Option<Release>, String> {
    if !matches!(feed, Feed::Off) {
        c.0.update_job.requests.fetch_add(1, Ordering::SeqCst);
    }
    match feed {
        Feed::Off => Ok(None),
        Feed::Scripted(Err(e)) => Err(e),
        Feed::Scripted(Ok(json)) => {
            let latest = craft_update::parse_github_release_list(&json, REPO, false)?;
            Ok(latest.filter(|r| r.version.as_ref().is_some_and(|v| newer(&v.to_string(), CURRENT_VERSION))))
        }
        Feed::GitHub => tokio::task::spawn_blocking(|| {
            let http = craft_update::Http::new(&agent())?;
            let found = craft_update::check_for_update(&APP, &http, CURRENT_VERSION).map_err(|e| match e {
                craft_update::CheckError::RateLimited => "GitHub-Anfragelimit erreicht, später erneut".to_string(),
                craft_update::CheckError::Failed(why) => why,
            })?;
            // Just updated to it (a release whose program says another version): don't loop.
            let paths = Paths::for_app(&APP).ok();
            Ok(found.filter(|r| paths.as_ref().is_none_or(|p| !self_update::just_updated_to(p, r))))
        })
        .await
        .map_err(|e| format!("Prüfung abgebrochen ({e})"))?,
    }
}

fn agent() -> String {
    format!("AIS.ChatCraft/{CURRENT_VERSION}")
}

/// A craft-update error in German, short enough for a line in the settings.
fn german(e: &str) -> String {
    if e.contains("request limit") || e.contains("refused") {
        "GitHub nimmt gerade keine Anfragen an (Anfragelimit). Versuch es später noch einmal.".into()
    } else if e.contains("couldn't reach") || e.contains("Prüfung abgebrochen") {
        "GitHub ist nicht erreichbar. Prüf die Internetverbindung und versuch es später noch einmal.".into()
    } else if e.contains("unreadable") || e.contains("unexpected") || e.contains("GitHub") {
        "GitHub hat keine lesbare Antwort geschickt. Versuch es später noch einmal.".into()
    } else {
        e.to_string()
    }
}

/// A craft-update install error in German, with the next step. craft-update reports errors as
/// English text without a kind, so this reads the text (see docs/craft-libs.md).
fn install_german(e: &str) -> String {
    let e = e.trim();
    if e == craft_update::protocol::CANCELLED {
        "Update abgebrochen. Es wurde nichts installiert.".into()
    } else if e == craft_update::protocol::PAUSED {
        "Die Verbindung ist abgebrochen. Versuch es später noch einmal; was schon geladen ist, bleibt erhalten.".into()
    } else if e.contains("doesn't match its published checksum") {
        "Die heruntergeladene Datei passt nicht zur veröffentlichten Prüfsumme (SHA256SUMS.txt). Sie wurde gelöscht, es wurde nichts installiert.".into()
    } else if e.contains("publishes no checksum") || e.contains("no valid checksum") {
        "Das Release nennt keine Prüfsumme für dieses Paket. Ohne Prüfsumme installiert AIS.ChatCraft nichts.".into()
    } else if e.contains("checksums") {
        "Die Prüfsummen des Releases ließen sich nicht laden. Versuch es später noch einmal.".into()
    } else if e.contains("isn't signed") || e.contains("signed by") {
        "Das Paket ist nicht vom Herausgeber von AIS.ChatCraft signiert und wurde nicht installiert.".into()
    } else if e.contains("download link isn't") || e.contains("does not match the advertised version") || e.contains("does not match selected asset") {
        "Der Download gehört nicht zu diesem Release von AIS.ChatCraft; es wurde nichts geladen.".into()
    } else if e.contains("can't update itself") || e.contains("only finishes") {
        "Diese Installation kann sich nicht selbst aktualisieren. Lade die neue Version über „Herunterladen“.".into()
    } else if e.contains(" has no ") {
        "Dieses Release enthält kein Paket für diesen Rechner. Lade die neue Version über „Herunterladen“.".into()
    } else if e.contains("not newer") {
        "Diese Version ist nicht neuer als die laufende.".into()
    } else if e.contains("no longer on the release page") {
        "Das Paket ist nicht mehr auf der Release-Seite. Prüf nach Updates und versuch es noch einmal.".into()
    } else if e.contains("Is the disk full") {
        format!("{} ({})", aiscraft_core::DISK_FULL, e.chars().take(200).collect::<String>())
    } else if e.contains("couldn't connect") || e.contains("couldn't reach") || e.contains("HTTP ") || e.contains("connection") {
        "Der Download-Server ist nicht erreichbar. Prüf die Internetverbindung und versuch es noch einmal.".into()
    } else {
        format!("Das Update ist fehlgeschlagen: {}", e.chars().take(300).collect::<String>())
    }
}

fn info(r: &Release) -> UpdateInfo {
    let mut notes: String = r.notes.chars().take(MAX_NOTES).collect();
    if r.notes.chars().count() > MAX_NOTES {
        notes.push_str(" …");
    }
    UpdateInfo {
        version: r.version_label(),
        tag: r.tag.clone(),
        name: r.name.clone(),
        url: r.html_url.clone(),
        download: platform_asset(r).unwrap_or_else(|| r.html_url.clone()),
        published_at: r.published_at.map(|s| s.saturating_mul(1000)),
        notes,
    }
}

/// This computer's package in the release, named after craft-update's scheme
/// (`aischatcraft-<version>-<os>-<arch>.<ext>`, see packaging/): on Windows the MSI, else the
/// portable zip; on macOS the DMG; on Linux the AppImage, else deb, rpm, Flatpak or tarball.
/// craft-update only keeps assets whose link is the repository's own release download.
fn platform_asset(r: &Release) -> Option<String> {
    let platform = craft_update::Platform::current()?;
    let portable = std::env::current_exe().ok().and_then(|exe| crate::portable_data_dir(&exe)).is_some();
    asset_for(r, platform, portable)
}

/// The package for `platform`. The portable copy on Windows (`portable.txt` beside the program,
/// #170) gets the portable zip: it often runs where nothing may be installed, as on school
/// computers. Without a zip in the release it gets no package, never the MSI.
fn asset_for(r: &Release, platform: craft_update::Platform, portable: bool) -> Option<String> {
    let kinds: &[craft_update::PackageKind] =
        if portable && platform.os == craft_update::Os::Windows { &[craft_update::PackageKind::PortableZip] } else { platform.download_kinds() };
    craft_update::pick_asset(r, &[ASSET_STEM], platform, kinds).map(|(a, _)| a.url.clone())
}

/// Check now. `background`: only when switched on and an hour after the last check, and errors
/// are not shown. Returns what the settings show.
pub(crate) async fn check(c: &Ctx, background: bool) -> Result<Value> {
    let feed = feed(c);
    if matches!(feed, Feed::Off) {
        return Err(Error::unsupported("In dieser Umgebung prüft AIS.ChatCraft nicht nach Updates (Tests, Skripte, AISCRAFT_NO_UPDATE_CHECK)"));
    }
    let now = crate::now_ms();
    let mut s = saved(c);
    if background {
        reoffer(c, now);
        let st = c.state();
        if !st.settings.update_check {
            return Ok(json!({"checked": false, "reason": "ausgeschaltet"}));
        }
        if now.saturating_sub(s.last_check) < HOUR_MS && s.last_check <= now {
            return Ok(json!({"checked": false, "reason": "in der letzten Stunde schon geprüft"}));
        }
    }
    let busy = c.update(|st| std::mem::replace(&mut st.update.checking, true));
    if busy {
        return Ok(json!({"checked": false, "reason": "läuft schon"}));
    }
    let result = fetch(c, feed).await;
    s.last_check = now;
    let outcome = match result {
        Ok(found) => {
            s.latest = found.as_ref().map(info);
            *lock(&c.0.update_job.release) = found;
            let available = offer(s.latest.clone(), s.skipped.as_deref());
            let message = match (&available, &s.latest) {
                (Some(a), _) => format!("Version {} ist verfügbar.", a.version),
                (None, Some(l)) => format!("Version {} ist verfügbar, du hast sie übersprungen.", l.version),
                (None, None) => format!("Du hast die neueste Version ({CURRENT_VERSION})."),
            };
            Ok((available, message))
        }
        Err(e) => Err(german(&e)),
    };
    let saved_ok = save(c, &s);
    c.update(|st| {
        st.update.checking = false;
        st.update.last_check = now;
        match &outcome {
            Ok((available, message)) => {
                // A dismissed hint stays away for this run unless an even newer version appears;
                // „Später“ keeps it away until its time.
                if background {
                    let dismissed = st.update.dismissed.clone();
                    let later = st.update.remind_at > now;
                    st.update.available = available.clone().filter(|a| !later && dismissed.as_deref().is_none_or(|d| newer(&a.version, d)));
                } else {
                    st.update.available = available.clone();
                    st.update.dismissed = None;
                    st.update.remind_at = 0;
                }
                st.update.message = (!background).then(|| message.clone());
            }
            Err(e) => {
                if !background {
                    st.update.message = Some(e.clone());
                }
            }
        }
    });
    saved_ok?;
    match outcome {
        Ok((available, message)) => Ok(json!({
            "checked": true,
            "current": CURRENT_VERSION,
            "available": available.is_some(),
            "version": available.as_ref().map(|a| a.version.clone()),
            "message": message,
        })),
        Err(e) if background => Ok(json!({"checked": false, "reason": e})),
        Err(e) => Err(Error::network(e)),
    }
}

/// "Diese Version überspringen".
pub(crate) fn skip(c: &Ctx, p: &Value) -> Result<Value> {
    let version = p
        .get("version")
        .and_then(Value::as_str)
        .map(str::to_string)
        .or_else(|| c.state().update.available.as_ref().map(|a| a.version.clone()))
        .ok_or_else(|| Error::invalid("Keine neue Version zum Überspringen"))?;
    if craft_update::parse_version(&version).is_none() {
        return Err(Error::invalid(format!("Keine Versionsnummer: {}", version.chars().take(40).collect::<String>())));
    }
    let mut s = saved(c);
    s.skipped = Some(version.clone());
    save(c, &s)?;
    c.update(|st| {
        st.update.skipped = Some(version.clone());
        st.update.available = offer(st.update.available.take(), Some(&version));
    });
    Ok(json!({"skipped": version}))
}

/// Hide the hint until the next start.
pub(crate) fn dismiss(c: &Ctx) -> Result<Value> {
    let hidden = c.update(|st| {
        let a = st.update.available.take();
        st.update.dismissed = a.as_ref().map(|a| a.version.clone());
        a.is_some()
    });
    Ok(json!({"dismissed": hidden}))
}

/// „Später“: no hint for `hours` (4 without; 1 to 168), or until the next start, whichever
/// comes first. Nothing is asked of GitHub for it; the hourly check goes on.
pub(crate) fn later(c: &Ctx, p: &Value) -> Result<Value> {
    let hours = match p.get("hours") {
        None | Some(Value::Null) => LATER_HOURS,
        Some(v) => v.as_f64().filter(|h| h.is_finite()).ok_or_else(|| Error::invalid("hours: eine Zahl von 1 bis 168"))?,
    }
    .clamp(1.0, LATER_MAX_HOURS);
    #[allow(clippy::cast_possible_truncation)]
    let until = crate::now_ms().saturating_add((hours * HOUR_MS as f64) as i64);
    let hidden = c.update(|st| {
        st.update.remind_at = until;
        st.update.available.take().is_some()
    });
    Ok(json!({"remind_at": until, "hours": hours, "hidden": hidden}))
}

/// What the update does now: the offered version, whether this copy can replace itself, the
/// download's progress and the last error.
pub(crate) fn status(c: &Ctx) -> Result<Value> {
    let u = c.state().update.clone();
    Ok(json!({
        "current": u.current,
        "available": u.available.as_ref().map(|a| a.version.clone()),
        "can_install": u.can_install,
        "progress": u.progress,
        "error": u.error,
        "remind_at": u.remind_at,
        "restart": u.restart,
        "last_check": u.last_check,
        "unsigned_offer": u.unsigned_offer,
    }))
}

/// „Jetzt aktualisieren“: craft-update downloads this computer's package in the background,
/// checks it against the release's checksums, waits for running answers, puts it in place
/// (Windows: after the restart) and prepares the restart. The person's click is the yes; nothing
/// runs without it.
pub(crate) async fn now(c: &Ctx, p: &Value) -> Result<Value> {
    let unsigned = p.get("unsigned").and_then(Value::as_bool).unwrap_or(false);
    let st = c.state();
    if let Some(p) = &st.update.progress {
        let reason = if p.phase == UpdatePhase::Ready { "bereit zum Neustart" } else { "läuft schon" };
        return Ok(json!({"started": false, "reason": reason, "version": p.version}));
    }
    let test = lock(&c.0.update_job.test).clone();
    let feed = feed(c);
    if test.is_none() && !matches!(feed, Feed::GitHub) {
        return Err(Error::unsupported("In dieser Umgebung aktualisiert sich AIS.ChatCraft nicht selbst (Tests, Skripte, AISCRAFT_NO_UPDATE_CHECK)"));
    }
    if !st.update.can_install {
        return Err(Error::unsupported(
            "Diese Installation kann sich nicht selbst aktualisieren. Lade die neue Version über „Herunterladen“ (öffnet die Release-Seite).",
        ));
    }
    // Only after the warning: craft-update refused the package for its signature alone, and
    // this copy has none to lose (`unsigned_offer`).
    if unsigned && !st.update.unsigned_offer {
        return Err(Error::refused(
            "Ohne Signaturprüfung installiert AIS.ChatCraft nur nach der Warnung, und nur wenn die laufende Version selbst nicht signiert ist. Wähle zuerst „Jetzt aktualisieren“.",
        ));
    }
    let s = saved(c);
    let target = offer(s.latest, s.skipped.as_deref()).ok_or_else(|| Error::not_found("Keine neue Version bekannt. Prüf zuerst nach Updates."))?;
    // The warning was about one version: if a check found another meanwhile, that one gets its
    // own signature check first.
    if unsigned && st.update.unsigned_tag.as_deref() != Some(target.tag.as_str()) {
        c.update(|st| {
            st.update.unsigned_offer = false;
            st.update.unsigned_tag = None;
            st.update.error = None;
        });
        return Err(Error::refused(
            "Inzwischen gibt es eine andere Version als die, vor der gewarnt wurde. Wähle zuerst „Jetzt aktualisieren“, damit sie geprüft wird.",
        ));
    }
    let known = lock(&c.0.update_job.release).clone().filter(|r| r.tag == target.tag);
    let release = match known {
        Some(r) => r,
        // After a restart only the hint is remembered: read the release with its packages again.
        None => fetch(c, feed)
            .await
            .map_err(|e| Error::network(german(&e)))?
            .filter(|r| r.tag == target.tag)
            .ok_or_else(|| Error::not_found("Diese Version ist nicht mehr verfügbar. Prüf nach Updates."))?,
    };
    let release = match &test {
        Some(t) => mirrored(release, &t.mirror),
        None => release,
    };
    let stop = Arc::new(Stop::default());
    *lock(&c.0.update_job.stop) = Some(stop.clone());
    let version = release.version_label();
    let tag = release.tag.clone();
    c.update(|st| {
        st.update.error = None;
        st.update.unsigned_offer = false;
        st.update.unsigned_tag = None;
        st.update.restart = false;
        st.update.progress = Some(UpdateProgress { version: version.clone(), phase: UpdatePhase::Download, done: 0, total: 0 });
    });
    let ctx = c.clone();
    c.spawn(async move {
        let job = ctx.clone();
        let result = tokio::task::spawn_blocking(move || {
            let result = if unsigned { install_unsigned(&job, &release, test.as_ref(), &stop) } else { install(&job, &release, test.as_ref(), &stop) };
            // Asked here, off the async threads: `codesign` looks at the running copy.
            let offer = !unsigned && matches!(&result, Err(e) if failed_signature_only(e)) && may_skip_signature(test.as_ref());
            (result, offer)
        })
        .await
        .unwrap_or_else(|e| (Err(format!("the update stopped ({e})")), false));
        let (result, offer_unsigned) = result;
        *lock(&ctx.0.update_job.stop) = None;
        match result {
            Ok(pending) => {
                *lock(&ctx.0.update_job.restart) = Some(pending);
                ctx.update(|st| {
                    if let Some(p) = st.update.progress.as_mut() {
                        p.phase = UpdatePhase::Ready;
                    }
                });
            }
            Err(e) => {
                let cancelled = e.trim() == craft_update::protocol::CANCELLED;
                let text = if offer_unsigned { UNSIGNED_WARNING.to_string() } else { install_german(&e) };
                log::warn!("Update: {e}");
                ctx.update(|st| {
                    st.update.progress = None;
                    st.update.unsigned_offer = offer_unsigned;
                    st.update.unsigned_tag = offer_unsigned.then(|| tag.clone());
                    st.update.error = (!cancelled).then(|| text.clone());
                    if cancelled {
                        st.update.message = Some(text.clone());
                    }
                });
            }
        }
    });
    Ok(json!({"started": true, "version": version}))
}

/// Tests: every package and the checksum list come from the local server.
fn mirrored(mut r: Release, mirror: &str) -> Release {
    for a in &mut r.assets {
        a.url = format!("{mirror}/{}", a.name);
    }
    r
}

/// The blocking part of „Jetzt aktualisieren“: craft-update's `prepare_update`, with progress
/// into the state and the wait for running answers as its last step before the swap.
fn install(c: &Ctx, release: &Release, test: Option<&TestInstall>, stop: &Stop) -> std::result::Result<Pending, String> {
    let http = craft_update::Http::new(&agent())?;
    let (install, platform, paths) = match test {
        Some(t) => (
            Install::AppImage(t.dir.join(format!("{ASSET_STEM}.AppImage"))),
            Platform { os: craft_update::Os::Linux, arch: craft_update::Arch::X64 },
            Paths::under(&t.dir),
        ),
        None => (
            self_update::current(&APP).ok_or("this copy can't update itself")?,
            Platform::current().ok_or("this copy can't update itself")?,
            Paths::for_app(&APP)?,
        ),
    };
    let mut shown: Option<(UpdatePhase, u64)> = None;
    let mut phase = |p: JobPhase| {
        let (phase, done, total) = match p {
            JobPhase::Downloading { done, total } | JobPhase::Reconnecting { done, total } => (UpdatePhase::Download, done, total),
            JobPhase::Verifying => (UpdatePhase::Verify, 0, 0),
            JobPhase::Waiting | JobPhase::Installing | JobPhase::Removing => (UpdatePhase::Install, 0, 0),
        };
        // Whole percents only: a state change redraws the window.
        let step = done.saturating_mul(100).checked_div(total).unwrap_or(0);
        if shown == Some((phase, step)) {
            return;
        }
        shown = Some((phase, step));
        set_phase(c, phase, done, total);
    };
    let last = || -> std::result::Result<(), String> {
        wait_for_answers(c, stop)?;
        match test {
            Some(t) if t.unsigned => Err(UNSIGNED_TEST_ERROR.into()),
            Some(_) => Err(TEST_READY.into()),
            None => Ok(()),
        }
    };
    match self_update::prepare_update(&APP, &install, release, platform, &http, &paths, stop, &mut phase, &last, Some(CURRENT_VERSION)) {
        Ok(restart) => Ok(Pending::Helper(restart)),
        Err(e) if test.is_some() && e == TEST_READY => Ok(Pending::Test),
        Err(e) => Err(e),
    }
}

/// The card's warning when craft-update refused the package for its signature alone and the
/// running copy has none either.
const UNSIGNED_WARNING: &str = "Das Paket ist nicht vom Herausgeber signiert und wurde deshalb nicht installiert. Deine installierte Version ist auch nicht signiert. Du kannst es trotzdem installieren: AIS.ChatCraft prüft dann nur die Prüfsumme aus dem Release (FWU-DE/aiscraft auf GitHub). Tu das nur, wenn du diesem Release vertraust.";

/// Whether craft-update refused a package only for its signature (no signature, another
/// developer's, or one `codesign` rejected); checksum and version were fine.
fn failed_signature_only(e: &str) -> bool {
    e.contains("isn't signed by its developer") || e.contains("failed its signature check")
}

/// Whether this copy may take an unsigned update: tests that ask for it, and on macOS an app that
/// carries no publisher's (Developer ID) signature itself. A Developer-ID-signed copy keeps
/// craft-update's check: an unsigned package would be a step down. Elsewhere never.
fn may_skip_signature(test: Option<&TestInstall>) -> bool {
    if let Some(t) = test {
        return t.unsigned;
    }
    #[cfg(target_os = "macos")]
    if let Some(Install::MacApp(bundle)) = self_update::current(&APP) {
        return !developer_id_signed(&bundle);
    }
    false
}

/// Whether `bundle` has a valid Developer ID signature (any team). `true` also when `codesign`
/// can't tell, so a copy that couldn't be checked never loses its check.
#[cfg(target_os = "macos")]
fn developer_id_signed(bundle: &std::path::Path) -> bool {
    // Apple's Developer ID CA and the Developer ID Application leaf (Apple's OIDs).
    const REQUIREMENT: &str =
        "=anchor apple generic and certificate 1[field.1.2.840.113635.100.6.2.6] exists and certificate leaf[field.1.2.840.113635.100.6.1.13] exists";
    let Some(path) = bundle.to_str() else { return true };
    match craft_update::process::run_detailed("/usr/bin/codesign", &["--verify", "-R", REQUIREMENT, path], std::time::Duration::from_secs(60)) {
        Ok(_) => true,
        // codesign(1): 3 = valid, but not to this requirement; 1 = no or a broken signature.
        Err(craft_update::process::HelperFailure::Exited { code: 1 | 3, .. }) => false,
        Err(_) => true,
    }
}

/// „Trotzdem installieren“: this computer's package, downloaded and checked against the release's
/// `SHA256SUMS.txt` like craft-update does, then put in place by craft-update's macOS installer
/// with every check but the signature (the bundle's version must be the release's). Tests stop
/// after the checked download.
fn install_unsigned(c: &Ctx, release: &Release, test: Option<&TestInstall>, stop: &Stop) -> std::result::Result<Pending, String> {
    let http = craft_update::Http::new(&agent())?;
    let (platform, paths, kind) = match test {
        Some(t) => (Platform { os: craft_update::Os::Linux, arch: craft_update::Arch::X64 }, Paths::under(&t.dir), craft_update::PackageKind::AppImage),
        None if cfg!(target_os = "macos") => {
            (Platform::current().ok_or("this copy can't update itself")?, Paths::for_app(&APP)?, craft_update::PackageKind::Dmg)
        }
        None => return Err("this copy can't update itself".into()),
    };
    let (asset, _) = craft_update::pick_asset(release, &[APP.id], platform, &[kind])
        .ok_or_else(|| format!("{} {} has no package for this computer", APP.name, release.version_label()))?;
    let asset = asset.clone();
    if test.is_none() {
        craft_update::install::check_download_link(&APP, release, &asset)?;
    }
    if !craft_update::release::valid_file_name(&asset.name) {
        return Err("the release has an unexpected file name".into());
    }
    let sha = match &asset.sha256 {
        Some(s) => Some(s.clone()),
        None => match release.sums_asset() {
            Some(sums) => http
                .get_text(&sums.url)
                .map_err(|e| format!("couldn't fetch the release's checksums ({e}). Try again"))?
                .and_then(|text| craft_update::release::parse_sha256sums(&text).into_iter().find(|(_, n)| *n == asset.name).map(|(h, _)| h)),
            None => None,
        },
    };
    let sha = sha.ok_or_else(|| format!("the release publishes no checksum for {}, so it wasn't installed", asset.name))?;
    let dest = craft_update::install::download_path(&paths, &asset);
    let mut shown = None;
    http.download(&asset.url, &dest, asset.size, &sha, stop, &mut |t| {
        let (craft_update::http::Transfer::Bytes { done, total } | craft_update::http::Transfer::Reconnecting { done, total }) = t;
        let step = done.saturating_mul(100).checked_div(total).unwrap_or(0);
        if shown != Some(step) {
            shown = Some(step);
            set_phase(c, UpdatePhase::Download, done, total);
        }
    })?;
    set_phase(c, UpdatePhase::Verify, 0, 0);
    wait_for_answers(c, stop)?;
    if test.is_some() {
        return Ok(Pending::Test);
    }
    set_phase(c, UpdatePhase::Install, 0, 0);
    // craft-update opens a copy that it compares with this checksum again.
    let size = std::fs::metadata(&dest).map_err(|e| format!("couldn't read {} ({e})", dest.display()))?.len();
    let checked = Checked { file: dest.clone(), sha256: sha, size };
    let placed = place_unsigned(&paths, release, &checked, stop);
    let _ = std::fs::remove_file(&dest);
    placed.map(Pending::Open)
}

/// The macOS part of [`install_unsigned`]: replaces the running bundle with the app in `dmg`.
#[cfg(target_os = "macos")]
fn place_unsigned(paths: &Paths, release: &Release, dmg: &Checked, stop: &Stop) -> std::result::Result<std::path::PathBuf, String> {
    use craft_update::install::macos::{CheckTurn, Expect, install_dmg};
    let Some(Install::MacApp(bundle)) = self_update::current(&APP) else { return Err("this copy can't update itself".into()) };
    let existing = craft_update::Installed {
        version: None,
        source: craft_update::InstallSource::MacApp,
        location: bundle.display().to_string(),
        package: None,
        externally_managed: false,
        origin: None,
        installation: None,
    };
    // Every check craft-update makes for a self-update, except the developer's signature.
    let expect = Expect { team: None, version: release.version.as_ref(), quit_first: false };
    install_dmg(&APP, dmg, Some(&existing), None, false, paths, &expect, CheckTurn { stop, phase: &mut |_| {} })
}

#[cfg(not(target_os = "macos"))]
fn place_unsigned(_: &Paths, _: &Release, _: &Checked, _: &Stop) -> std::result::Result<std::path::PathBuf, String> {
    Err("this copy can't update itself".into())
}

/// Opens `app` once this process has exited (at most a minute's wait), like craft-update's
/// restart helper.
fn open_after_exit(app: &std::path::Path) -> std::result::Result<(), String> {
    if !cfg!(target_os = "macos") {
        return Err("nur auf dem Mac".into());
    }
    let mut cmd = std::process::Command::new("/bin/sh");
    cmd.arg("-c")
        .arg(r#"pid=$1; shift; i=0; while kill -0 "$pid" 2>/dev/null && [ $i -lt 600 ]; do sleep 0.1; i=$((i+1)); done; exec /usr/bin/open "$@""#)
        .arg("sh")
        .arg(std::process::id().to_string())
        .arg(app);
    craft_update::process::spawn_detached(cmd)
}

fn set_phase(c: &Ctx, phase: UpdatePhase, done: u64, total: u64) {
    c.update(|st| {
        if let Some(p) = st.update.progress.as_mut() {
            p.phase = phase;
            // Later steps keep what was downloaded.
            if phase == UpdatePhase::Download {
                p.done = done;
                p.total = total;
            }
        }
    });
}

/// Before the swap: answers being written are finished first (or stopped by the person). Chats
/// and messages are in the database as they arrive; the composer's text goes with the restart
/// (`app.update_restart`).
fn wait_for_answers(c: &Ctx, stop: &Stop) -> std::result::Result<(), String> {
    let mut waiting = false;
    loop {
        stop.check()?;
        if c.state().generating.is_empty() {
            return Ok(());
        }
        if !waiting {
            waiting = true;
            set_phase(c, UpdatePhase::WaitAnswer, 0, 0);
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

/// „Abbrechen“: stops the download (craft-update removes what it fetched), or drops an update
/// that waits for the restart.
pub(crate) fn cancel(c: &Ctx) -> Result<Value> {
    if let Some(stop) = lock(&c.0.update_job.stop).as_ref() {
        stop.cancel();
        return Ok(json!({"cancelled": true}));
    }
    if lock(&c.0.update_job.restart).take().is_some() {
        c.update(|st| {
            st.update.progress = None;
            st.update.message = Some(if cfg!(windows) {
                "Neustart verschoben. Das Update wurde nicht installiert.".into()
            } else {
                "Neustart verschoben. Die neue Version startet beim nächsten Öffnen.".into()
            });
        });
        return Ok(json!({"cancelled": true}));
    }
    Ok(json!({"cancelled": false, "reason": "Es läuft kein Update"}))
}

/// The restart into the new version: keeps the composer's text for the next start, starts
/// craft-update's helper and asks the window to close. Refused while an answer is written.
pub(crate) fn restart(c: &Ctx, p: &Value) -> Result<Value> {
    if !c.state().generating.is_empty() {
        return Err(Error::busy("Eine Antwort wird noch geschrieben. Warte, bis sie fertig ist, oder halte sie an."));
    }
    let pending = lock(&c.0.update_job.restart).take().ok_or_else(|| Error::not_found("Kein Update wartet auf den Neustart"))?;
    let draft: String = p.get("draft").and_then(Value::as_str).unwrap_or_default().chars().take(MAX_DRAFT).collect();
    let keep = !draft.trim().is_empty();
    if keep && let Err(e) = c.store(|st| st.set_setting(DRAFT_KEY, &json!(draft))) {
        // The text stays in the window: no restart that would lose it.
        *lock(&c.0.update_job.restart) = Some(pending);
        return Err(e);
    }
    match pending {
        Pending::Helper(r) => {
            if let Err(e) = r.start() {
                let text = install_german(&e);
                c.update(|st| {
                    st.update.progress = None;
                    st.update.error = Some(text.clone());
                });
                return Err(Error::unsupported(text));
            }
        }
        Pending::Open(app) => {
            if let Err(e) = open_after_exit(&app) {
                let text = format!("Die neue Version ist installiert, ließ sich aber nicht starten ({e}). Öffne AIS.ChatCraft bitte selbst.");
                c.update(|st| {
                    st.update.progress = None;
                    st.update.error = Some(text.clone());
                });
                return Err(Error::unsupported(text));
            }
        }
        Pending::Test => {
            c.0.update_job.restarts.fetch_add(1, Ordering::SeqCst);
        }
    }
    c.update(|st| st.update.restart = true);
    Ok(json!({"restarting": true, "draft_kept": keep}))
}

/// Open the release page ("Was ist neu") or this computer's download in the browser.
pub(crate) fn open(c: &Ctx, p: &Value) -> Result<Value> {
    let st = c.state();
    let latest = st.update.available.clone().or_else(|| saved(c).latest).ok_or_else(|| Error::not_found("Keine neue Version bekannt"))?;
    let url = match p.get("what").and_then(Value::as_str).unwrap_or("notes") {
        "notes" => latest.url,
        "download" => latest.download,
        other => return Err(Error::invalid(format!("what: notes oder download, nicht {}", other.chars().take(40).collect::<String>()))),
    };
    let prefix = format!("https://github.com/{REPO}/");
    if !url.starts_with(&prefix) || !craft_update::release::safe_web_link(&url) {
        return Err(Error::refused("Dieser Link führt nicht zu den Releases von AIS.ChatCraft"));
    }
    if !c.0.browser_allowed {
        return Err(Error::unsupported("In dieser Umgebung öffnet AIS.ChatCraft keinen Browser (Tests, Skripte, AISCRAFT_NO_BROWSER)"));
    }
    webbrowser::open(&url).map_err(|e| Error::unsupported(format!("Browser ließ sich nicht öffnen: {e}")))?;
    Ok(json!({"url": url}))
}

pub(crate) static COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "app.update_now",
        label: "Jetzt aktualisieren",
        group: "App",
        shortcut: None,
        params: "unsigned?: bool (nur nach der Warnung „nicht signiert“, solange update_status unsigned_offer zeigt: installiert ohne Signaturprüfung, mit Prüfsumme)",
        palette: true,
        run: |c, p| Box::pin(async move { now(&c, &p).await }),
    },
    CommandSpec {
        id: "app.update_later",
        label: "Update später",
        group: "App",
        shortcut: None,
        params: "hours?: number (ohne: 4; 1 bis 168, längstens bis zum nächsten Start)",
        palette: false,
        run: |c, p| Box::pin(async move { later(&c, &p) }),
    },
    CommandSpec {
        id: "app.update_status",
        label: "Update-Stand lesen",
        group: "App",
        shortcut: None,
        params: "",
        palette: false,
        run: |c, _| Box::pin(async move { status(&c) }),
    },
    CommandSpec {
        id: "app.update_cancel",
        label: "Update abbrechen",
        group: "App",
        shortcut: None,
        params: "",
        palette: false,
        run: |c, _| Box::pin(async move { cancel(&c) }),
    },
    CommandSpec {
        id: "app.update_restart",
        label: "Neu starten mit der neuen Version",
        group: "App",
        shortcut: None,
        params: "draft?: string (Text im Eingabefeld; kommt nach dem Neustart zurück)",
        palette: false,
        run: |c, p| Box::pin(async move { restart(&c, &p) }),
    },
];

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn versions_compare_like_releases() {
        assert!(newer("0.2.0", "0.1.0"));
        assert!(!newer("0.1.0", "0.1.0"));
        assert!(!newer("v0.0.9", "0.1.0"));
        assert!(!newer("kaputt", "0.1.0"));
        let i = |v: &str| UpdateInfo { version: v.into(), ..Default::default() };
        assert!(offer(Some(i("99.0.0")), None).is_some());
        assert!(offer(Some(i("99.0.0")), Some("99.0.0")).is_none(), "skipped");
        assert!(offer(Some(i("99.1.0")), Some("99.0.0")).is_some(), "newer than the skipped one");
        assert!(offer(Some(i("0.0.1")), None).is_none(), "older than this build");
    }

    #[test]
    fn packages_are_found_by_craft_update_names_only() {
        let release = |names: &[&str]| craft_update::Release {
            assets: names.iter().map(|n| craft_update::Asset { name: (*n).into(), size: 1, url: format!("https://x/{n}"), sha256: None }).collect(),
            ..Default::default()
        };
        // The names before #58 carry no version: no package, the hint links the release page.
        assert_eq!(platform_asset(&release(&["aischatcraft-linux-x86_64.tar.gz", "aischatcraft-windows-x86_64.zip", "aischatcraft-macos-arm64.tar.gz"])), None);
        let all = release(&[
            "aischatcraft-0.2.0-linux-x86_64.tar.gz",
            "aischatcraft-0.2.0-linux-x86_64.AppImage",
            "aischatcraft-0.2.0-linux-aarch64.AppImage",
            "aischatcraft-0.2.0-macos-universal.dmg",
            "aischatcraft-cli-0.2.0-macos-universal.zip",
            "aischatcraft-0.2.0-windows-x64-portable.zip",
            "aischatcraft-0.2.0-windows-x64.msi",
            "SHA256SUMS.txt",
        ]);
        let found = platform_asset(&all).unwrap_or_default();
        if cfg!(windows) {
            assert!(found.ends_with("windows-x64.msi"), "{found}");
        } else if cfg!(target_os = "macos") {
            assert!(found.ends_with("macos-universal.dmg"), "{found}");
        } else if cfg!(target_arch = "x86_64") {
            assert!(found.ends_with("linux-x86_64.AppImage"), "{found}");
        }
    }

    /// #170: the portable Windows copy is offered the portable zip, the installed one the MSI.
    #[test]
    fn the_portable_copy_gets_the_portable_zip() {
        let release = |names: &[&str]| craft_update::Release {
            assets: names.iter().map(|n| craft_update::Asset { name: (*n).into(), size: 1, url: format!("https://x/{n}"), sha256: None }).collect(),
            ..Default::default()
        };
        let windows = craft_update::Platform { os: craft_update::Os::Windows, arch: craft_update::Arch::X64 };
        let both = release(&["aischatcraft-0.5.0-windows-x64.msi", "aischatcraft-0.5.0-windows-x64-portable.zip", "aischatcraft-0.5.0-macos-universal.dmg"]);
        assert_eq!(asset_for(&both, windows, false).as_deref(), Some("https://x/aischatcraft-0.5.0-windows-x64.msi"));
        assert_eq!(asset_for(&both, windows, true).as_deref(), Some("https://x/aischatcraft-0.5.0-windows-x64-portable.zip"));
        // No zip in the release: no package (the hint links the release page), never the MSI.
        assert_eq!(asset_for(&release(&["aischatcraft-0.5.0-windows-x64.msi"]), windows, true), None);
        // Elsewhere `portable.txt` changes nothing.
        let mac = craft_update::Platform { os: craft_update::Os::MacOs, arch: craft_update::Arch::Arm64 };
        assert_eq!(asset_for(&both, mac, true).as_deref(), Some("https://x/aischatcraft-0.5.0-macos-universal.dmg"));
    }

    #[test]
    fn errors_read_as_german() {
        assert!(german("GitHub's request limit was reached").contains("Anfragelimit"));
        assert!(german("couldn't reach GitHub (dns)").contains("nicht erreichbar"));
    }

    /// The portable zip (#58): `portable.txt` beside the program keeps the data beside it too,
    /// in the folder craft-update uses for its own files.
    #[test]
    fn portable_txt_keeps_the_data_next_to_the_program() {
        let dir = std::env::temp_dir().join(format!("aiscraft-portable-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.as_path().join("aiscraft.exe");
        assert_eq!(crate::portable_data_dir(&exe), None);
        crate::disk::write(&dir.as_path().join("portable.txt"), b"AIS.ChatCraft portable.").unwrap();
        assert_eq!(crate::portable_data_dir(&exe), Some(dir.as_path().join("AIS.ChatCraftData").join("aiscraft")));
        let paths = craft_update::Paths::for_exe(&APP, &exe).unwrap();
        assert!(paths.data.starts_with(dir.as_path().join("AIS.ChatCraftData")), "{:?}", paths.data);
        assert_eq!(crate::portable_data_dir(std::path::Path::new("")), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
