//! Sign in to AIS.chat in a real browser and take the session cookie from it.
//!
//! AIS.ChatCraft has no webview. Instead it starts an installed browser with its own profile and
//! a remote protocol on localhost, opens the AIS.chat login there, and reads the session cookie as
//! soon as the person has signed in (VIDIS, school account or Microsoft 365): Chromium-based
//! browsers (Chrome, Chromium, Edge, Brave, Vivaldi) over the DevTools protocol
//! (`Storage.getCookies`), Firefox over WebDriver BiDi (`storage.getCookies`, #173), because
//! Firefox no longer offers CDP. The profile stays, so a later sign-in can usually run headless and
//! silently while the identity provider's session holds.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use aiscraft_core::{Error, Result};
use futures::{SinkExt, StreamExt};
use serde_json::{Value, json};
use tokio_tungstenite::tungstenite::Message as WsMessage;

use crate::aischat::SESSION_COOKIE;
use crate::browser_host::{self, Probe};

/// Browsers to try, most common first, per platform. `AISCRAFT_BROWSER` overrides. In the
/// Flatpak they are looked for on the host (#174).
pub fn candidates() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from);
    let mut seen = std::collections::HashSet::new();
    // Chromium-based browsers first, wherever they were found.
    let mut found: Vec<PathBuf> = browser_host::find(&probes(home.as_deref())).into_iter().filter(|p| seen.insert(p.clone())).collect();
    found.sort_by_key(|p| engine_of(p) == Engine::Firefox && std::env::var_os("AISCRAFT_BROWSER").is_none_or(|b| Path::new(&b) != p));
    found
}

/// Browser Flatpaks, by their application ID: the host starts them through
/// `<installation>/exports/bin/<id>` (#174).
const BROWSER_FLATPAKS: [&str; 7] = [
    "com.google.Chrome",
    "org.chromium.Chromium",
    "com.microsoft.Edge",
    "com.brave.Browser",
    "com.vivaldi.Vivaldi",
    "org.mozilla.firefox",
    "io.gitlab.librewolf-community",
];

/// What [`candidates`] looks for, in order.
fn probes(home: Option<&Path>) -> Vec<Probe> {
    let mut out = Vec::new();
    if let Ok(b) = std::env::var("AISCRAFT_BROWSER")
        && !b.is_empty()
    {
        out.push(Probe::Path(PathBuf::from(b)));
    }
    if cfg!(target_os = "macos") {
        for app in ["Google Chrome", "Chromium", "Microsoft Edge", "Brave Browser", "Vivaldi"] {
            out.push(Probe::Path(PathBuf::from(format!("/Applications/{app}.app/Contents/MacOS/{app}"))));
        }
        out.push(Probe::Path(PathBuf::from("/Applications/Firefox.app/Contents/MacOS/firefox")));
    } else if cfg!(windows) {
        let roots: Vec<String> = ["ProgramFiles", "ProgramFiles(x86)", "LocalAppData"].iter().filter_map(|v| std::env::var(v).ok()).collect();
        for r in roots {
            for rel in [
                r"Google\Chrome\Application\chrome.exe",
                r"Microsoft\Edge\Application\msedge.exe",
                r"BraveSoftware\Brave-Browser\Application\brave.exe",
                r"Chromium\Application\chrome.exe",
                r"Mozilla Firefox\firefox.exe",
            ] {
                out.push(Probe::Path(Path::new(&r).join(rel)));
            }
        }
    } else {
        for name in
            ["chromium", "chromium-browser", "google-chrome-stable", "google-chrome", "brave-browser", "brave", "microsoft-edge-stable", "vivaldi-stable"]
        {
            out.push(Probe::Name(name));
        }
        // Snaps (Ubuntu's only Chromium) also when /snap/bin is not in PATH (started from a
        // launcher with a short PATH).
        for name in ["chromium", "brave"] {
            out.push(Probe::Path(Path::new("/snap/bin").join(name)));
        }
        // Firefox last: Ubuntu's default browser, the fallback when no Chromium is installed.
        for name in ["firefox", "firefox-esr"] {
            out.push(Probe::Name(name));
        }
        out.push(Probe::Path(PathBuf::from("/snap/bin/firefox")));
        // Browser Flatpaks (Fedora Silverblue, Steam Deck, Endless), system-wide and per user.
        let mut installs = vec![PathBuf::from("/var/lib/flatpak")];
        if let Some(home) = home {
            installs.push(home.join(".local/share/flatpak"));
        }
        for install in &installs {
            for id in BROWSER_FLATPAKS {
                out.push(Probe::Path(install.join("exports/bin").join(id)));
            }
        }
    }
    out
}

/// How AIS.ChatCraft talks to a browser.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Engine {
    /// Chromium-based: DevTools protocol, `DevToolsActivePort`, `--user-data-dir`.
    Chromium,
    /// Firefox: WebDriver BiDi, `WebDriverBiDiServer.json`, `-profile`.
    Firefox,
}

/// Firefox by its program name (also Ubuntu's `/usr/bin/firefox` launcher, LibreWolf and the
/// Flatpak `org.mozilla.firefox`), every other browser is Chromium-based.
pub fn engine_of(browser: &Path) -> Engine {
    let name = browser.file_name().map(|n| n.to_string_lossy().to_lowercase()).unwrap_or_default();
    if name.contains("firefox") || name.contains("librewolf") { Engine::Firefox } else { Engine::Chromium }
}

#[cfg(test)]
fn which(name: &str) -> Option<PathBuf> {
    std::env::var_os("PATH").and_then(|paths| std::env::split_paths(&paths).map(|d| d.join(name)).find(|p| p.is_file()))
}

/// The snap a browser belongs to, if it is one: `/snap/bin/<name>`, a path inside `/snap/<name>/`
/// (`canonical`), or a small launcher script that starts `/snap/bin/<name>` or `snap run <name>`
/// (Ubuntu's `/usr/bin/chromium-browser`).
fn snap_name_of(browser: &Path, canonical: Option<&Path>, script: Option<&str>) -> Option<String> {
    let valid = |n: &str| -> Option<String> {
        let n = n.split('.').next().unwrap_or("");
        (!n.is_empty() && n.len() <= 40 && n.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')).then(|| n.to_string())
    };
    if let Ok(rest) = browser.strip_prefix("/snap/bin") {
        return rest.to_str().and_then(valid);
    }
    if let Some(rest) = canonical.and_then(|c| c.strip_prefix("/snap").ok())
        && let Some(first) = rest.components().next()
        && let Some(n) = first.as_os_str().to_str().and_then(valid)
        && n != "bin"
    {
        return Some(n);
    }
    let script = script.filter(|s| s.starts_with("#!"))?;
    for marker in ["/snap/bin/", "snap run "] {
        if let Some(i) = script.find(marker) {
            let tail = script.get(i + marker.len()..).unwrap_or("");
            let word: String = tail.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '.').collect();
            if let Some(n) = valid(&word) {
                return Some(n);
            }
        }
    }
    None
}

/// The snap of an installed browser (reads at most a small launcher script).
fn snap_name(browser: &Path) -> Option<String> {
    let canonical = browser_host::canonicalize(browser);
    let script = browser_host::read_small(browser, 16 * 1024).map(|b| String::from_utf8_lossy(&b).into_owned());
    snap_name_of(browser, canonical.as_deref(), script.as_deref())
}

/// The application ID of a browser Flatpak started through its exported launcher
/// (`…/flatpak/exports/bin/<id>`), if it is one.
fn flatpak_id_of(browser: &Path) -> Option<String> {
    let dir = browser.parent()?;
    if !dir.ends_with("flatpak/exports/bin") {
        return None;
    }
    let id = browser.file_name()?.to_str()?;
    let valid = id.len() <= 255
        && id.split('.').count() >= 3
        && id.split('.').all(|part| !part.is_empty() && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'));
    valid.then(|| id.to_string())
}

/// A browser Flatpak may only write its own folders: the profile goes to its
/// `~/.var/app/<id>/data`, named after the app's profile like for a snap.
fn flatpak_profile_in(home: &Path, id: &str, profile: &Path) -> PathBuf {
    home.join(".var").join("app").join(id).join("data").join(format!("aiscraft-browser-{:08x}", profile_hash(profile)))
}

/// FNV-1a of the app's profile path: stable across runs and Rust versions, unlike the std hasher.
fn profile_hash(profile: &Path) -> u32 {
    profile.to_string_lossy().bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)) as u32
}

/// Where the sign-in profile lives for this browser. A snap may not write hidden folders at the
/// top of the home folder (`~/.local/share/…`, where the app keeps its data): Chromium then cannot
/// lock its profile and ends at once without a window (#172). For a snap the profile goes to the
/// snap's own `~/snap/<name>/common` (`$SNAP_USER_COMMON`), named after the app's profile so two
/// app profiles keep two browser profiles.
fn profile_in(home: Option<&Path>, snap: Option<&str>, profile: &Path) -> PathBuf {
    match (home, snap) {
        (Some(home), Some(snap)) => home.join("snap").join(snap).join("common").join(format!("aiscraft-browser-{:08x}", profile_hash(profile))),
        _ => profile.to_path_buf(),
    }
}

/// The profile folder the sign-in uses with `browser` (None: the first browser found) for the
/// app's profile folder `profile`.
pub fn profile_for(browser: Option<&Path>, profile: &Path) -> PathBuf {
    let browser = browser.map(Path::to_path_buf).or_else(|| candidates().into_iter().next());
    let home = std::env::var_os("HOME").filter(|h| !h.is_empty()).map(PathBuf::from);
    let engine = browser.as_deref().map_or(Engine::Chromium, engine_of);
    let profile = engine_profile(engine, profile);
    if let (Some(home), Some(id)) = (home.as_deref(), browser.as_deref().and_then(flatpak_id_of)) {
        return flatpak_profile_in(home, &id, &profile);
    }
    let snap = browser.as_deref().and_then(snap_name);
    profile_in(home.as_deref(), snap.as_deref(), &profile)
}

/// Firefox keeps its own profile next to the Chromium one: the two formats never share a folder,
/// also when the person switches browsers.
fn engine_profile(engine: Engine, profile: &Path) -> PathBuf {
    match engine {
        Engine::Chromium => profile.to_path_buf(),
        Engine::Firefox => {
            let mut name = profile.file_name().map(std::ffi::OsStr::to_os_string).unwrap_or_default();
            name.push("-firefox");
            profile.with_file_name(name)
        }
    }
}

/// Whether a sign-in profile has been used before (it may still hold the identity provider's
/// session): Chromium's `Default` folder or Firefox's cookie database.
pub fn profile_was_used(profile: &Path) -> bool {
    profile.join("Default").is_dir() || profile.join("cookies.sqlite").is_file()
}

/// The session cookie as a `Cookie` header, from a `Storage.getCookies` (CDP) or
/// `storage.getCookies` (BiDi) result.
pub fn cookie_from_cdp(result: &Value, host: &str) -> Option<String> {
    let host = host.trim_start_matches('.');
    let mut parts: Vec<(String, String)> = result
        .get("cookies")
        .and_then(Value::as_array)?
        .iter()
        .filter_map(|c| {
            let name = c.get("name")?.as_str()?;
            // CDP gives the value as a string, BiDi as `{"type": "string", "value": "…"}`.
            let value = c.get("value").and_then(|v| v.as_str().or_else(|| v.get("value").and_then(Value::as_str)))?;
            let domain = c.get("domain").and_then(Value::as_str).unwrap_or("").trim_start_matches('.');
            (name.starts_with(SESSION_COOKIE) && !value.is_empty() && (domain == host || host.ends_with(&format!(".{domain}"))))
                .then(|| (name.to_string(), value.to_string()))
        })
        .collect();
    if parts.is_empty() {
        return None;
    }
    parts.sort();
    Some(parts.into_iter().map(|(k, v)| format!("{k}={v}")).collect::<Vec<_>>().join("; "))
}

/// Ask a DevTools endpoint for cookies until the session cookie appears or `timeout` passes.
pub async fn wait_for_cookie(engine: Engine, port: u16, host: &str, timeout: Duration, alive: &mut (dyn FnMut() -> bool + Send)) -> Result<String> {
    let deadline = Instant::now() + timeout;
    let http = crate::http::client(false)?;
    let mut last_err = String::new();
    while Instant::now() < deadline {
        if !alive() {
            return Err(Error::cancelled());
        }
        match read_cookies(engine, &http, port).await {
            Ok(result) => {
                if let Some(c) = cookie_from_cdp(&result, host) {
                    return Ok(c);
                }
            }
            Err(e) => last_err = e.message,
        }
        tokio::time::sleep(Duration::from_millis(1200)).await;
    }
    Err(Error::auth(if last_err.is_empty() {
        "Anmeldung nicht abgeschlossen (Zeit abgelaufen)".into()
    } else {
        format!("Anmeldung nicht abgeschlossen: {last_err}")
    }))
}

async fn read_cookies(engine: Engine, http: &reqwest::Client, port: u16) -> Result<Value> {
    match engine {
        Engine::Chromium => cdp_call(http, port, "Storage.getCookies").await,
        Engine::Firefox => bidi_call(port, "storage.getCookies", json!({})).await,
    }
}

/// Waits for the reply with `id` on a WebDriver BiDi socket (events and other replies are skipped).
async fn bidi_reply<S>(sock: &mut S, id: u64) -> Result<Value>
where
    S: futures::Stream<Item = std::result::Result<WsMessage, tokio_tungstenite::tungstenite::Error>> + Unpin,
{
    let reply = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(m) = sock.next().await {
            if let Ok(WsMessage::Text(t)) = m
                && t.len() <= 4 * 1024 * 1024
                && let Ok(v) = serde_json::from_str::<Value>(&t)
                && v.get("id").and_then(Value::as_u64) == Some(id)
            {
                return Some(v);
            }
        }
        None
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| Error::protocol("WebDriver BiDi: keine Antwort"))?;
    if reply.get("type").and_then(Value::as_str) == Some("error") || reply.get("error").is_some() {
        let what = reply.get("message").or_else(|| reply.get("error")).and_then(Value::as_str).unwrap_or("Fehler");
        return Err(Error::protocol(format!("WebDriver BiDi: {}", what.chars().take(200).collect::<String>())));
    }
    Ok(reply.get("result").cloned().unwrap_or(Value::Null))
}

/// One WebDriver BiDi command in its own short session (Firefox allows one session at a time, so
/// the session ends right after the command).
async fn bidi_call(port: u16, method: &str, params: Value) -> Result<Value> {
    let url = format!("ws://127.0.0.1:{port}/session");
    let (sock, _) = tokio::time::timeout(Duration::from_secs(5), tokio_tungstenite::connect_async(url))
        .await
        .map_err(|_| Error::network("WebDriver BiDi antwortet nicht"))?
        .map_err(|e| Error::network(format!("WebDriver BiDi: {e}")))?;
    let (mut tx, mut rx) = sock.split();
    let send = |id: u64, method: &str, params: Value| WsMessage::Text(json!({"id": id, "method": method, "params": params}).to_string().into());
    tx.send(send(1, "session.new", json!({"capabilities": {}}))).await.map_err(|e| Error::network(format!("WebDriver BiDi: {e}")))?;
    bidi_reply(&mut rx, 1).await?;
    tx.send(send(2, method, params)).await.map_err(|e| Error::network(format!("WebDriver BiDi: {e}")))?;
    let result = bidi_reply(&mut rx, 2).await;
    if method != "browser.close" {
        let _ = tx.send(send(3, "session.end", json!({}))).await;
        let _ = bidi_reply(&mut rx, 3).await;
    }
    let _ = tx.close().await;
    result
}

/// One DevTools call on the browser target; returns its `result`.
async fn cdp_call(http: &reqwest::Client, port: u16, method: &str) -> Result<Value> {
    let v: Value = http
        .get(format!("http://127.0.0.1:{port}/json/version"))
        .send()
        .await
        .map_err(crate::http::net_err)?
        .json()
        .await
        .map_err(|e| Error::protocol(format!("DevTools: {e}")))?;
    let ws = v.get("webSocketDebuggerUrl").and_then(Value::as_str).ok_or_else(|| Error::protocol("DevTools: keine Adresse"))?;
    if !ws.starts_with("ws://127.0.0.1:") && !ws.starts_with("ws://localhost:") {
        return Err(Error::protocol("DevTools-Adresse ist nicht lokal"));
    }
    let (mut sock, _) = tokio::time::timeout(Duration::from_secs(5), tokio_tungstenite::connect_async(ws))
        .await
        .map_err(|_| Error::network("DevTools antwortet nicht"))?
        .map_err(|e| Error::network(format!("DevTools: {e}")))?;
    sock.send(WsMessage::Text(json!({"id": 1, "method": method}).to_string().into())).await.map_err(|e| Error::network(format!("DevTools: {e}")))?;
    let reply = tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(m) = sock.next().await {
            if let Ok(WsMessage::Text(t)) = m
                && let Ok(v) = serde_json::from_str::<Value>(&t)
                && v.get("id").and_then(Value::as_u64) == Some(1)
            {
                return Some(v);
            }
        }
        None
    })
    .await
    .ok()
    .flatten()
    .ok_or_else(|| Error::protocol("DevTools: keine Antwort"))?;
    let _ = sock.close(None).await;
    if let Some(e) = reply.get("error") {
        return Err(Error::protocol(format!("DevTools: {e}")));
    }
    Ok(reply.get("result").cloned().unwrap_or(Value::Null))
}

/// The file a browser writes its local port into, inside the profile.
fn port_file(engine: Engine) -> &'static str {
    match engine {
        Engine::Chromium => "DevToolsActivePort",
        Engine::Firefox => "WebDriverBiDiServer.json",
    }
}

fn read_port(profile: &Path, engine: Engine) -> Option<u16> {
    let text = String::from_utf8(browser_host::read_small(&profile.join(port_file(engine)), 4096)?).ok()?;
    match engine {
        Engine::Chromium => text.lines().next()?.trim().parse().ok(),
        // {"ws_host": "127.0.0.1", "ws_port": 12345}; only a local host counts.
        Engine::Firefox => {
            let v: Value = serde_json::from_str(&text).ok()?;
            let host = v.get("ws_host").and_then(Value::as_str)?;
            if !matches!(host, "127.0.0.1" | "localhost" | "::1" | "[::1]") {
                return None;
            }
            u16::try_from(v.get("ws_port").and_then(Value::as_u64)?).ok().filter(|p| *p != 0)
        }
    }
}

/// A browser from an earlier sign-in that still holds the profile (the app was ended while its
/// window was open) would take over the new start: Chromium hands the window to the running
/// instance and the new process ends. Close it through DevTools while it still answers.
async fn close_leftover_browser(profile: &Path, engine: Engine) {
    let Some(port) = read_port(profile, engine) else { return };
    let Ok(http) = crate::http::client(false) else { return };
    let closed = match engine {
        Engine::Chromium => cdp_call(&http, port, "Browser.close").await.is_ok(),
        // Firefox answers `browser.close` and ends; a missing reply still means it went away.
        Engine::Firefox => match bidi_call(port, "browser.close", json!({})).await {
            Ok(_) => true,
            Err(e) => e.message.contains("keine Antwort"),
        },
    };
    if !closed {
        return;
    }
    // Firefox has no HTTP endpoint: wait until its socket no longer takes connections.
    if engine == Engine::Firefox {
        let deadline = Instant::now() + Duration::from_secs(5);
        while Instant::now() < deadline && tokio::net::TcpStream::connect(("127.0.0.1", port)).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        return;
    }
    let deadline = Instant::now() + Duration::from_secs(5);
    while Instant::now() < deadline && http.get(format!("http://127.0.0.1:{port}/json/version")).send().await.is_ok() {
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    // The profile lock goes a moment after the endpoint.
    tokio::time::sleep(Duration::from_millis(500)).await;
}

/// A start handed over to another browser that holds the profile. The sign-in ends such leftovers
/// itself and tries again; this text only stays when even that did not help.
const LEFTOVER: &str = "Ein anderer Browser hält das Anmeldeprofil von AIS.ChatCraft und ließ sich nicht beenden. Bitte den Rechner neu anmelden oder im Task-Manager Browser-Prozesse ohne Fenster beenden, dann erneut anmelden.";

/// Whether a process's command line uses exactly this profile folder (Chromium:
/// `--user-data-dir=<dir>`, Firefox: `-profile <dir>`). Only browsers started with the app's own
/// AIS.chat profile match, never the person's browser.
fn uses_profile(cmd: &[std::ffi::OsString], profile: &Path) -> bool {
    let want = profile.to_string_lossy().trim_end_matches(['/', '\\']).to_lowercase();
    if want.is_empty() {
        return false;
    }
    let same = |v: &str| v.trim_matches('"').trim_end_matches(['/', '\\']).to_lowercase() == want;
    let args: Vec<String> = cmd.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    args.iter().enumerate().any(|(i, a)| {
        a.strip_prefix("--user-data-dir=").is_some_and(same)
            || a.strip_prefix("--profile=").is_some_and(same)
            || (matches!(a.as_str(), "-profile" | "--profile") && args.get(i + 1).is_some_and(|v| same(v)))
    })
}

/// Ends browser processes without a window (a hidden sign-in from before, a background process
/// after the app ended) that still hold the app's own profile, so a new sign-in can start.
/// Returns how many were ended.
fn end_profile_processes(profile: &Path) -> usize {
    profile_processes(profile, true)
}

/// Browser processes that use the app's profile; with `kill`, ends them and counts the ended ones.
fn profile_processes(profile: &Path, kill: bool) -> usize {
    // The Flatpak sees only its own processes; the browser runs on the host (#174).
    if browser_host::sandboxed() {
        return browser_host::host_processes(|cmd| uses_profile(cmd, profile), kill);
    }
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always));
    sys.processes().values().filter(|p| uses_profile(p.cmd(), profile) && (!kill || p.kill())).count()
}

/// The started browser ended without a port file and no other process holds the profile: it
/// could not start at all (a snap without access to the profile, a broken installation).
fn ended_at_once(browser: &Path, profile: &Path) -> String {
    format!(
        "Der Browser {} hat sich gleich nach dem Start beendet, ohne ein Fenster zu öffnen. Bitte einen anderen Chromium-Browser installieren (z. B. Google Chrome) oder mit AISCRAFT_BROWSER einen Browser angeben. Zum Nachsehen im Terminal starten: {} --user-data-dir={}",
        browser.display(),
        browser.display(),
        profile.display()
    )
}

/// How long a browser that relaunched itself (Edge on Windows starts a second process and the
/// first one ends at once) gets to write its port file after the started process ended.
const RELAUNCH_GRACE: Duration = if cfg!(test) { Duration::from_millis(500) } else { Duration::from_secs(10) };

/// Waits for the port file of the browser just started. `alive` says whether that process still
/// runs; when it ended and no port file came within [`RELAUNCH_GRACE`], another browser has the
/// profile.
async fn wait_for_port(profile: &Path, engine: Engine, timeout: Duration, grace: Duration, alive: &mut (dyn FnMut() -> bool + Send)) -> Result<u16> {
    let deadline = Instant::now() + timeout;
    let mut ended_at: Option<Instant> = None;
    while Instant::now() < deadline {
        if let Some(port) = read_port(profile, engine) {
            return Ok(port);
        }
        if !alive() {
            // The started process ended: a browser that relaunched itself writes the port file
            // a moment later; only when none comes did another browser take the start over.
            let since = *ended_at.get_or_insert_with(Instant::now);
            if since.elapsed() >= grace {
                return read_port(profile, engine).ok_or_else(|| Error::protocol(LEFTOVER));
            }
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
    }
    Err(Error::protocol("Der Browser hat seine Fernsteuerung (DevTools bzw. WebDriver BiDi) nicht geöffnet"))
}

pub struct LoginOptions {
    pub base_url: String,
    /// The browser profile AIS.ChatCraft keeps for AIS.chat.
    pub profile_dir: PathBuf,
    /// Without a window: only works while the identity provider still knows the person.
    pub headless: bool,
    pub timeout: Duration,
    pub browser: Option<PathBuf>,
}

/// Open the AIS.chat login in a browser and return the session cookie header.
pub async fn login(opts: LoginOptions) -> Result<String> {
    let browser = opts.browser.clone().or_else(|| candidates().into_iter().next()).ok_or_else(|| Error::not_found(no_browser_message()))?;
    let engine = engine_of(&browser);
    let host =
        reqwest::Url::parse(&opts.base_url).ok().and_then(|u| u.host_str().map(str::to_string)).ok_or_else(|| Error::invalid("Ungültige AIS.chat-Adresse"))?;
    let profile = profile_for(Some(&browser), &opts.profile_dir);
    browser_host::create_private_dir(&profile).map_err(|e| Error::storage(format!("Browser-Profil: {e}")))?;
    if engine == Engine::Firefox {
        write_firefox_prefs(&profile);
    }
    free_profile(&profile, engine).await;
    // Already signed in (the profile still holds a valid AIS.chat session): a short hidden look
    // finds the cookie, and no window opens at all. A browser that cannot start at all says so
    // here already, without a second try.
    if !opts.headless {
        let quick = run(&browser, engine, &profile, &opts.base_url, &host, true, SIGNED_IN_LOOK).await;
        free_profile(&profile, engine).await;
        match quick {
            Ok(cookie) => return Ok(cookie),
            Err(e) if e.kind == aiscraft_core::ErrorKind::NotFound => return Err(e),
            Err(_) => {}
        }
    }
    match run(&browser, engine, &profile, &opts.base_url, &host, opts.headless, opts.timeout).await {
        // A browser without a window still held the profile: end it and try once more.
        Err(e) if e.message == LEFTOVER => {
            free_profile(&profile, engine).await;
            run(&browser, engine, &profile, &opts.base_url, &host, opts.headless, opts.timeout).await
        }
        other => other,
    }
}

/// How long the hidden look for an existing session may take before the window opens.
const SIGNED_IN_LOOK: Duration = Duration::from_secs(8);

/// Closes a browser from before that still holds the profile (politely over DevTools, then by
/// ending its processes) and removes its port file.
async fn free_profile(profile: &Path, engine: Engine) {
    close_leftover_browser(profile, engine).await;
    if end_profile_processes(profile) > 0 {
        // The profile lock goes a moment after the processes.
        tokio::time::sleep(Duration::from_millis(800)).await;
    }
    browser_host::remove(&profile.join(port_file(engine)));
}

/// Without a browser. The Flatpak looks on the host (#174); one that cannot (an older bundle
/// without the permission) finds nothing there either.
fn no_browser_message() -> String {
    if browser_host::sandboxed() {
        "Auf diesem Rechner wurde kein passender Browser gefunden (Chrome, Chromium, Edge, Brave, Vivaldi oder Firefox, auch als Flatpak). Einen davon installieren, den Cookie von Hand einfügen oder AISCRAFT_BROWSER setzen.".into()
    } else {
        "Kein passender Browser gefunden (Chrome, Chromium, Edge, Brave, Vivaldi oder Firefox). Einen davon installieren, den Cookie von Hand einfügen oder AISCRAFT_BROWSER setzen.".into()
    }
}

/// Firefox's own sign-in profile: no welcome pages, no default-browser question, no data
/// reporting notice. Written before every start (`user.js` overrides the profile's prefs).
const FIREFOX_PREFS: &str = r#"// AIS.ChatCraft: Profil nur für die Anmeldung bei AIS.chat
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.startup.homepage_override.mstone", "ignore");
user_pref("startup.homepage_welcome_url", "");
user_pref("startup.homepage_welcome_url.additional", "");
user_pref("browser.startup.firstrunSkipsHomepage", true);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("toolkit.telemetry.reportingpolicy.firstRun", false);
user_pref("browser.tabs.warnOnClose", false);
user_pref("browser.sessionstore.resume_from_crash", false);
"#;

fn write_firefox_prefs(profile: &Path) {
    browser_host::write(&profile.join("user.js"), FIREFOX_PREFS.as_bytes());
}

/// The program arguments for one start: hidden or as a small window on the login page.
fn launch_args(engine: Engine, profile: &Path, login_url: &str, headless: bool) -> Vec<std::ffi::OsString> {
    let mut a: Vec<std::ffi::OsString> = Vec::new();
    match engine {
        Engine::Chromium => {
            a.push(format!("--user-data-dir={}", profile.display()).into());
            for s in ["--remote-debugging-port=0", "--remote-debugging-address=127.0.0.1", "--no-first-run", "--no-default-browser-check"] {
                a.push(s.into());
            }
            if headless {
                a.push("--headless=new".into());
                a.push(login_url.into());
            } else {
                a.push(format!("--app={login_url}").into());
                a.push("--window-size=520,760".into());
            }
        }
        Engine::Firefox => {
            a.push("-profile".into());
            a.push(profile.as_os_str().to_os_string());
            for s in ["-no-remote", "--remote-debugging-port", "0"] {
                a.push(s.into());
            }
            if headless {
                a.push("-headless".into());
            } else {
                for s in ["-width", "520", "-height", "760"] {
                    a.push(s.into());
                }
            }
            a.push(login_url.into());
        }
    }
    a
}

/// One browser start with the profile: hidden or as a small app window on the login page; the
/// session cookie as soon as it is there.
async fn run(browser: &Path, engine: Engine, profile: &Path, base_url: &str, host: &str, headless: bool, timeout: Duration) -> Result<String> {
    let login_url = format!("{}/login", base_url.trim_end_matches('/'));
    // In the Flatpak the browser starts on the host through `flatpak-spawn --host` (#174).
    let (program, args) = browser_host::wrap(browser_host::sandboxed(), browser.as_os_str(), launch_args(engine, profile, &login_url, headless));
    let mut cmd = tokio::process::Command::new(program);
    cmd.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| Error::not_found(format!("Browser {} lässt sich nicht starten: {e}", browser.display())))?;
    let result = async {
        let mut started = || matches!(child.try_wait(), Ok(None));
        let port = wait_for_port(profile, engine, Duration::from_secs(20), RELAUNCH_GRACE, &mut started).await?;
        // The window is open as long as its DevTools endpoint answers, also when the browser
        // relaunched itself and the process started here has long ended (Edge on Windows).
        let mut open = || {
            matches!(child.try_wait(), Ok(None))
                || std::net::TcpStream::connect_timeout(&std::net::SocketAddr::from(([127, 0, 0, 1], port)), Duration::from_millis(300)).is_ok()
        };
        wait_for_cookie(engine, port, host, timeout, &mut open).await
    }
    .await;
    // A relaunched browser is not our child: close it over DevTools as well.
    close_leftover_browser(profile, engine).await;
    if browser_host::sandboxed()
        && let Some(pid) = child.id()
    {
        // flatpak-spawn passes SIGTERM on to the browser on the host, a hard kill would not.
        browser_host::terminate(pid);
        let _ = tokio::time::timeout(Duration::from_secs(2), child.wait()).await;
    }
    let _ = child.start_kill();
    let _ = child.wait().await;
    match result {
        Err(e) if e.kind == aiscraft_core::ErrorKind::Cancelled => Err(Error::auth("Das Anmeldefenster wurde geschlossen, bevor die Anmeldung fertig war.")),
        // Nobody else holds the profile: the browser itself could not start.
        Err(e) if e.message == LEFTOVER && profile_processes(profile, false) == 0 => Err(Error::not_found(ended_at_once(browser, profile))),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn picks_only_the_session_cookie_of_the_host() {
        let r = json!({"cookies": [
            {"name": SESSION_COOKIE, "value": "abc", "domain": "app.ais-chat.schule"},
            {"name": "__Secure-ais-chat-app.authjs.csrf-token", "value": "x", "domain": "app.ais-chat.schule"},
            {"name": SESSION_COOKIE, "value": "other", "domain": "evil.example"},
            {"name": format!("{SESSION_COOKIE}.1"), "value": "b2", "domain": ".ais-chat.schule"},
            {"name": format!("{SESSION_COOKIE}.0"), "value": "b1", "domain": ".ais-chat.schule"},
        ]});
        assert_eq!(cookie_from_cdp(&r, "app.ais-chat.schule").unwrap(), format!("{SESSION_COOKIE}=abc; {SESSION_COOKIE}.0=b1; {SESSION_COOKIE}.1=b2"));
        assert_eq!(cookie_from_cdp(&json!({"cookies": []}), "x"), None);
        assert_eq!(cookie_from_cdp(&json!("garbage"), "x"), None);
    }

    /// A start handed to a browser that already holds the profile ends at once without a port
    /// file: say so right away instead of waiting 20 s for nothing.
    #[tokio::test]
    async fn a_start_taken_over_by_a_leftover_browser_is_named_at_once() {
        let dir = std::env::temp_dir().join(format!("aiscraft-port-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::fs::remove_file(dir.join("DevToolsActivePort"));
        let started = Instant::now();
        let err = wait_for_port(&dir, Engine::Chromium, Duration::from_secs(20), Duration::from_millis(600), &mut || false).await.unwrap_err();
        assert!(started.elapsed() < Duration::from_secs(2));
        assert_eq!(err.message, LEFTOVER);

        std::fs::write(dir.join("DevToolsActivePort"), "9222\n/devtools/browser/x\n").unwrap();
        assert_eq!(wait_for_port(&dir, Engine::Chromium, Duration::from_secs(1), Duration::ZERO, &mut || false).await.unwrap(), 9222);
        // Nothing answers on that port: closing a leftover is a no-op, never an error.
        close_leftover_browser(&dir, Engine::Chromium).await;
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Edge on Windows relaunches itself: the started process ends at once and the real one
    /// writes the port file a moment later. That is a normal start, not a leftover.
    #[tokio::test]
    async fn a_browser_that_relaunches_itself_is_waited_for() {
        let dir = std::env::temp_dir().join(format!("aiscraft-relaunch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let _ = std::fs::remove_file(dir.join("DevToolsActivePort"));
        let file = dir.join("DevToolsActivePort");
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(700)).await;
            let _ = std::fs::write(file, "9333\n/devtools/browser/y\n");
        });
        let port = wait_for_port(&dir, Engine::Chromium, Duration::from_secs(10), Duration::from_secs(5), &mut || false).await.unwrap();
        assert_eq!(port, 9333);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// Only browsers started with exactly the app's profile count as leftovers, never the
    /// person's own browser or another profile that merely starts the same way.
    #[test]
    fn only_processes_with_the_apps_profile_are_leftovers() {
        let os = |v: &[&str]| v.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
        let profile = Path::new(r"C:\Users\x\AppData\Roaming\uds\aiscraft\data\browser-profile");
        assert!(uses_profile(&os(&["msedge.exe", r"--user-data-dir=C:\Users\x\AppData\Roaming\uds\aiscraft\data\browser-profile", "--headless=new"]), profile));
        assert!(uses_profile(&os(&["chrome", r#"--user-data-dir="c:\users\x\appdata\roaming\uds\aiscraft\data\browser-profile\""#]), profile));
        assert!(!uses_profile(&os(&["msedge.exe"]), profile), "the person's browser");
        assert!(!uses_profile(&os(&["chrome", r"--user-data-dir=C:\Users\x\AppData\Roaming\uds\aiscraft\data\browser-profile-2"]), profile));
        assert!(!uses_profile(&os(&["chrome", r"--profile-directory=browser-profile"]), profile));
        assert!(!uses_profile(&os(&["chrome", "--user-data-dir="]), Path::new("")));
    }

    /// Browser Flatpaks start through their exported launcher and may only write their own
    /// `~/.var/app/<id>` (#174); Firefox is recognized by its ID too.
    #[test]
    fn a_browser_flatpak_gets_a_profile_in_its_own_folder() {
        let sys = Path::new("/var/lib/flatpak/exports/bin/org.chromium.Chromium");
        let user = Path::new("/home/l/.local/share/flatpak/exports/bin/org.mozilla.firefox");
        assert_eq!(flatpak_id_of(sys).as_deref(), Some("org.chromium.Chromium"));
        assert_eq!(flatpak_id_of(user).as_deref(), Some("org.mozilla.firefox"));
        assert_eq!(flatpak_id_of(Path::new("/usr/bin/chromium")), None);
        assert_eq!(flatpak_id_of(Path::new("/var/lib/flatpak/exports/bin/..")), None);
        assert_eq!(flatpak_id_of(Path::new("/var/lib/flatpak/exports/bin/no-id")), None);
        assert_eq!(engine_of(user), Engine::Firefox);
        assert_eq!(engine_of(Path::new("/var/lib/flatpak/exports/bin/io.gitlab.librewolf-community")), Engine::Firefox);
        assert_eq!(engine_of(sys), Engine::Chromium);
        assert_eq!(engine_of(Path::new(r"C:\Program Files\Mozilla Firefox\firefox.exe")), Engine::Firefox);

        let app = Path::new("/home/l/.var/app/ai.uds.aischatcraft/data/aiscraft/browser-profile");
        let p = flatpak_profile_in(Path::new("/home/l"), "org.chromium.Chromium", app);
        assert!(p.starts_with("/home/l/.var/app/org.chromium.Chromium/data"), "{}", p.display());
        assert_eq!(p, flatpak_profile_in(Path::new("/home/l"), "org.chromium.Chromium", app), "stable across runs");
        assert_ne!(p, flatpak_profile_in(Path::new("/home/l"), "org.chromium.Chromium", Path::new("/other")));
        if let Some(home) = std::env::var_os("HOME").filter(|h| !h.is_empty()) {
            assert!(profile_for(Some(sys), app).starts_with(Path::new(&home).join(".var/app/org.chromium.Chromium/data")));
        }
    }

    /// Linux also looks for browser Flatpaks, system-wide and per user, after the native ones.
    #[cfg(target_os = "linux")]
    #[test]
    fn linux_looks_for_browser_flatpaks_too() {
        let probes = probes(Some(Path::new("/home/l")));
        assert!(probes.contains(&Probe::Path(PathBuf::from("/var/lib/flatpak/exports/bin/org.chromium.Chromium"))));
        assert!(probes.contains(&Probe::Path(PathBuf::from("/home/l/.local/share/flatpak/exports/bin/org.mozilla.firefox"))));
        let native = probes.iter().position(|p| *p == Probe::Name("chromium"));
        let flatpak = probes.iter().position(|p| *p == Probe::Path(PathBuf::from("/var/lib/flatpak/exports/bin/com.google.Chrome")));
        assert!(native < flatpak);
    }

    /// Ubuntu's Chromium is a snap, which may not write `~/.local/share/…` (#172): the profile
    /// moves into the snap's own common folder, one per app profile; other browsers keep it.
    #[test]
    fn a_snap_browser_gets_a_profile_it_may_write() {
        let wrapper = "#!/bin/sh\n# transitional package\nexec /snap/bin/chromium \"$@\"\n";
        assert_eq!(snap_name_of(Path::new("/snap/bin/chromium"), Some(Path::new("/usr/bin/snap")), None).as_deref(), Some("chromium"));
        assert_eq!(snap_name_of(Path::new("/snap/bin/brave.browser"), None, None).as_deref(), Some("brave"));
        assert_eq!(snap_name_of(Path::new("/usr/bin/chromium-browser"), None, Some(wrapper)).as_deref(), Some("chromium"));
        assert_eq!(snap_name_of(Path::new("/usr/bin/x"), None, Some("#!/bin/sh\nsnap run chromium.chromedriver \"$@\"")).as_deref(), Some("chromium"));
        assert_eq!(
            snap_name_of(Path::new("/usr/local/bin/c"), Some(Path::new("/snap/chromium/3369/usr/lib/chromium-browser/chrome")), None).as_deref(),
            Some("chromium")
        );
        // Not snaps: a deb browser, a binary that mentions the path, hostile names.
        assert_eq!(snap_name_of(Path::new("/usr/bin/google-chrome-stable"), Some(Path::new("/opt/google/chrome/google-chrome")), None), None);
        assert_eq!(snap_name_of(Path::new("/usr/bin/x"), None, Some("\x7fELF … /snap/bin/chromium")), None);
        assert_eq!(snap_name_of(Path::new("/snap/bin/../../etc"), None, None), None);
        assert_eq!(snap_name_of(Path::new("/usr/bin/x"), None, Some("#!/bin/sh\nexec /snap/bin/../x")), None);

        let app = Path::new("/home/lehrer/.local/share/aiscraft/browser-profile");
        let home = Path::new("/home/lehrer");
        let snap = profile_in(Some(home), Some("chromium"), app);
        assert!(snap.starts_with("/home/lehrer/snap/chromium/common"), "{}", snap.display());
        assert!(!snap.components().any(|c| c.as_os_str().to_string_lossy().starts_with('.')), "no hidden folder: {}", snap.display());
        assert_eq!(snap, profile_in(Some(home), Some("chromium"), app), "stable across runs");
        assert_ne!(snap, profile_in(Some(home), Some("chromium"), Path::new("/home/lehrer/.local/share/aiscraft-2/browser-profile")));
        assert_eq!(profile_in(Some(home), None, app), app, "deb/rpm browsers keep the app's folder");
        assert_eq!(profile_in(None, Some("chromium"), app), app, "without HOME nothing moves");
        // A browser given by path that is no snap keeps the app's folder.
        assert_eq!(profile_for(Some(Path::new("/nonexistent/chrome")), app), app);
    }

    /// A browser that ends at once while nobody else holds the profile is named as such, with
    /// the next step, instead of the leftover text that sends people to the task manager.
    #[tokio::test]
    async fn a_browser_that_cannot_start_is_named() {
        let dir = std::env::temp_dir().join(format!("aiscraft-ended-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // `true` starts and ends at once, like Chromium without access to its profile.
        let Some(t) = which("true") else { return };
        let err = run(&t, Engine::Chromium, &dir, "http://127.0.0.1:9", "127.0.0.1", true, Duration::from_secs(1)).await.unwrap_err();
        assert_eq!(err.kind, aiscraft_core::ErrorKind::NotFound);
        assert!(err.message.contains("gleich nach dem Start beendet") && err.message.contains("AISCRAFT_BROWSER"), "{}", err.message);
        assert_ne!(err.message, LEFTOVER);
        assert_eq!(profile_processes(&dir, false), 0);
        let _ = std::fs::remove_dir_all(dir);
    }

    /// A fake DevTools endpoint: the cookie appears on the third ask.
    #[tokio::test]
    async fn waits_until_the_cookie_appears() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let asks = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let asks2 = asks.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let asks = asks2.clone();
                tokio::spawn(async move {
                    let mut peek = [0u8; 4];
                    let _ = sock.peek(&mut peek).await;
                    let mut buf = vec![0u8; 4096];
                    let n = sock.peek(&mut buf).await.unwrap_or(0);
                    let head = String::from_utf8_lossy(&buf[..n]).to_string();
                    if head.starts_with("GET /json/version") {
                        let _ = sock.read(&mut buf).await;
                        let body = format!(r#"{{"webSocketDebuggerUrl":"ws://127.0.0.1:{port}/devtools/browser/x"}}"#);
                        let _ = sock
                            .write_all(
                                format!(
                                    "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}",
                                    body.len()
                                )
                                .as_bytes(),
                            )
                            .await;
                        return;
                    }
                    let Ok(mut ws) = tokio_tungstenite::accept_async(sock).await else { return };
                    while let Some(Ok(WsMessage::Text(t))) = ws.next().await {
                        let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                        let n = asks.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                        let cookies = if n >= 2 { json!([{"name": SESSION_COOKIE, "value": "tok", "domain": "app.ais-chat.schule"}]) } else { json!([]) };
                        let _ = ws.send(WsMessage::Text(json!({"id": v["id"], "result": {"cookies": cookies}}).to_string().into())).await;
                    }
                });
            }
        });
        let mut alive = || true;
        let c = wait_for_cookie(Engine::Chromium, port, "app.ais-chat.schule", Duration::from_secs(20), &mut alive).await.unwrap();
        assert_eq!(c, format!("{SESSION_COOKIE}=tok"));
        assert!(asks.load(std::sync::atomic::Ordering::SeqCst) >= 3);
        // A closed window ends the wait.
        let mut dead = || false;
        assert_eq!(
            wait_for_cookie(Engine::Chromium, port, "x", Duration::from_secs(5), &mut dead).await.unwrap_err().kind,
            aiscraft_core::ErrorKind::Cancelled
        );
    }

    /// Firefox (#173): its own profile next to the Chromium one, BiDi arguments, the port from
    /// `WebDriverBiDiServer.json` (local only), its `-profile` processes and BiDi cookies.
    #[test]
    fn firefox_is_started_and_read_over_webdriver_bidi() {
        assert_eq!(engine_of(Path::new("/usr/bin/firefox")), Engine::Firefox);
        assert_eq!(engine_of(Path::new("/snap/bin/firefox")), Engine::Firefox);
        assert_eq!(engine_of(Path::new(r"C:\Program Files\Mozilla Firefox\firefox.exe")), Engine::Firefox);
        assert_eq!(engine_of(Path::new("/usr/bin/firefox-esr")), Engine::Firefox);
        assert_eq!(engine_of(Path::new("/usr/bin/google-chrome-stable")), Engine::Chromium);
        assert_eq!(engine_of(Path::new(r"C:\x\msedge.exe")), Engine::Chromium);

        let app = Path::new("/home/l/.local/share/aiscraft/browser-profile");
        let ff = engine_profile(Engine::Firefox, app);
        assert_eq!(ff, Path::new("/home/l/.local/share/aiscraft/browser-profile-firefox"));
        assert_eq!(engine_profile(Engine::Chromium, app), app);
        // Snap Firefox (Ubuntu's default): in the snap's common folder, apart from Chromium's.
        let snap_ff = profile_in(Some(Path::new("/home/l")), Some("firefox"), &ff);
        assert!(snap_ff.starts_with("/home/l/snap/firefox/common"));
        assert_ne!(snap_ff, profile_in(Some(Path::new("/home/l")), Some("firefox"), app));

        let os = |v: &[&str]| v.iter().map(std::ffi::OsString::from).collect::<Vec<_>>();
        let args = launch_args(Engine::Firefox, &ff, "https://app.ais-chat.schule/login", false);
        assert_eq!(
            args,
            os(&[
                "-profile",
                // The profile as the platform joins it (`\` on Windows).
                &ff.to_string_lossy(),
                "-no-remote",
                "--remote-debugging-port",
                "0",
                "-width",
                "520",
                "-height",
                "760",
                "https://app.ais-chat.schule/login"
            ])
        );
        assert!(launch_args(Engine::Firefox, &ff, "u", true).contains(&"-headless".into()));
        let chromium = launch_args(Engine::Chromium, app, "u", false);
        assert!(chromium.contains(&"--app=u".into()) && chromium.contains(&"--remote-debugging-address=127.0.0.1".into()));
        assert!(launch_args(Engine::Chromium, app, "u", true).contains(&"--headless=new".into()));
        assert!(uses_profile(&args, &ff), "a Firefox started with the profile is found as a leftover");
        assert!(!uses_profile(&os(&["firefox", "-profile"]), &ff));
        assert!(!uses_profile(&os(&["firefox", "-P", "default"]), &ff), "the person's Firefox");
        assert!(uses_profile(&os(&["firefox", &format!("--profile={}/", ff.display())]), &ff));

        let dir = std::env::temp_dir().join(format!("aiscraft-ff-port-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("WebDriverBiDiServer.json");
        for (text, want) in [
            (r#"{"ws_host": "127.0.0.1", "ws_port": 41234}"#, Some(41234)),
            (r#"{"ws_host": "localhost", "ws_port": 9222}"#, Some(9222)),
            (r#"{"ws_host": "10.0.0.5", "ws_port": 41234}"#, None),
            (r#"{"ws_host": "127.0.0.1", "ws_port": 70000}"#, None),
            (r#"{"ws_host": "127.0.0.1", "ws_port": 0}"#, None),
            ("garbage", None),
        ] {
            std::fs::write(&file, text).unwrap();
            assert_eq!(read_port(&dir, Engine::Firefox), want, "{text}");
        }
        assert_eq!(read_port(&dir, Engine::Chromium), None, "the other engine's file is not read");
        assert!(!profile_was_used(&dir));
        std::fs::write(dir.join("cookies.sqlite"), b"").unwrap();
        assert!(profile_was_used(&dir));
        write_firefox_prefs(&dir);
        assert!(std::fs::read_to_string(dir.join("user.js")).unwrap().contains("browser.shell.checkDefaultBrowser\", false"));
        let _ = std::fs::remove_dir_all(dir);

        // BiDi cookies carry their value as an object.
        let r = json!({"cookies": [
            {"name": SESSION_COOKIE, "value": {"type": "string", "value": "bidi"}, "domain": "app.ais-chat.schule"},
            {"name": format!("{SESSION_COOKIE}.0"), "value": {"type": "base64", "value": 5}, "domain": "app.ais-chat.schule"},
        ], "partitionKey": {}});
        assert_eq!(cookie_from_cdp(&r, "app.ais-chat.schule").unwrap(), format!("{SESSION_COOKIE}=bidi"));
    }

    /// A fake Firefox: WebDriver BiDi at `/session`, one session at a time, an event before each
    /// reply; the cookie appears on the third ask, and every session is ended again.
    #[tokio::test]
    async fn waits_until_the_cookie_appears_over_webdriver_bidi() {
        use std::sync::Arc;
        use std::sync::atomic::{AtomicU32, Ordering};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let asks = Arc::new(AtomicU32::new(0));
        let open_sessions = Arc::new(AtomicU32::new(0));
        let (asks2, open2) = (asks.clone(), open_sessions.clone());
        tokio::spawn(async move {
            loop {
                let Ok((sock, _)) = listener.accept().await else { return };
                let (asks, open) = (asks2.clone(), open2.clone());
                tokio::spawn(async move {
                    let mut head = [0u8; 32];
                    let n = sock.peek(&mut head).await.unwrap_or(0);
                    if !String::from_utf8_lossy(&head[..n]).starts_with("GET /session ") {
                        return; // BiDi lives at /session only
                    }
                    let Ok(mut ws) = tokio_tungstenite::accept_async(sock).await else { return };
                    while let Some(Ok(WsMessage::Text(t))) = ws.next().await {
                        let v: Value = serde_json::from_str(&t).unwrap_or(Value::Null);
                        let id = v["id"].clone();
                        let result = match v["method"].as_str().unwrap_or("") {
                            "session.new" => {
                                if open.fetch_add(1, Ordering::SeqCst) > 0 {
                                    open.fetch_sub(1, Ordering::SeqCst);
                                    let err =
                                        json!({"type": "error", "id": id, "error": "session not created", "message": "Maximum number of active sessions"});
                                    let _ = ws.send(WsMessage::Text(err.to_string().into())).await;
                                    continue;
                                }
                                json!({"sessionId": "s", "capabilities": {}})
                            }
                            "storage.getCookies" => {
                                let n = asks.fetch_add(1, Ordering::SeqCst);
                                let cookies = if n >= 2 {
                                    json!([{"name": SESSION_COOKIE, "value": {"type": "string", "value": "ff-tok"}, "domain": "app.ais-chat.schule"}])
                                } else {
                                    json!([])
                                };
                                json!({"cookies": cookies, "partitionKey": {}})
                            }
                            "session.end" => {
                                open.fetch_sub(1, Ordering::SeqCst);
                                json!({})
                            }
                            _ => json!({}),
                        };
                        let event = json!({"type": "event", "method": "log.entryAdded", "params": {}});
                        let _ = ws.send(WsMessage::Text(event.to_string().into())).await;
                        let _ = ws.send(WsMessage::Text(json!({"type": "success", "id": id, "result": result}).to_string().into())).await;
                    }
                });
            }
        });
        let mut alive = || true;
        let c = wait_for_cookie(Engine::Firefox, port, "app.ais-chat.schule", Duration::from_secs(20), &mut alive).await.unwrap();
        assert_eq!(c, format!("{SESSION_COOKIE}=ff-tok"));
        assert!(asks.load(Ordering::SeqCst) >= 3);
        assert_eq!(open_sessions.load(Ordering::SeqCst), 0, "every BiDi session is ended again");
        // An error reply is an error, never a cookie.
        let err = bidi_call(1, "storage.getCookies", json!({})).await.unwrap_err();
        assert_eq!(err.kind, aiscraft_core::ErrorKind::Network);
    }

    /// The real Firefox, headless. `cargo test -p aiscraft-backends -- --ignored real_firefox_login`
    #[tokio::test]
    #[ignore]
    async fn real_firefox_login() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let Some(firefox) = candidates().into_iter().find(|p| engine_of(p) == Engine::Firefox) else {
            eprintln!("skipped: no Firefox");
            return;
        };
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let _ = sock.read(&mut buf).await;
                    let body = "<html><body>angemeldet</body></html>";
                    let _ = sock
                        .write_all(format!("HTTP/1.1 200 OK\r\nset-cookie: {SESSION_COOKIE}=ff-live; Path=/; HttpOnly\r\ncontent-type: text/html\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes())
                        .await;
                });
            }
        });
        let profile = std::env::temp_dir().join(format!("aiscraft-firefox-test-{}", std::process::id()));
        let cookie = login(LoginOptions {
            base_url: format!("http://localhost:{port}"),
            profile_dir: profile.clone(),
            headless: true,
            timeout: Duration::from_secs(30),
            browser: Some(firefox),
        })
        .await
        .unwrap();
        assert_eq!(cookie, format!("{SESSION_COOKIE}=ff-live"));
        let _ = std::fs::remove_dir_all(profile_for(None, &profile));
        let _ = std::fs::remove_dir_all(profile);
    }

    /// The real thing, headless (no window): Chromium signs in at a local page that sets the
    /// session cookie. `cargo test -p aiscraft-backends -- --ignored real_browser_login`
    #[tokio::test]
    #[ignore]
    async fn real_browser_login() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        if candidates().is_empty() {
            eprintln!("skipped: no Chromium-based browser");
            return;
        }
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                tokio::spawn(async move {
                    let mut buf = vec![0u8; 4096];
                    let _ = sock.read(&mut buf).await;
                    let body = "<html><body>angemeldet</body></html>";
                    let _ = sock
                        .write_all(format!("HTTP/1.1 200 OK\r\nset-cookie: {SESSION_COOKIE}=live-token; Path=/; Secure; HttpOnly\r\ncontent-type: text/html\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes())
                        .await;
                });
            }
        });
        let profile = std::env::temp_dir().join(format!("aiscraft-browser-test-{}", std::process::id()));
        let cookie = login(LoginOptions {
            base_url: format!("http://localhost:{port}"),
            profile_dir: profile.clone(),
            headless: true,
            timeout: Duration::from_secs(30),
            browser: None,
        })
        .await
        .unwrap();
        assert_eq!(cookie, format!("{SESSION_COOKIE}=live-token"));
        let _ = std::fs::remove_dir_all(profile);
    }
}
