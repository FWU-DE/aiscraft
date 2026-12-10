//! Running in the background (#149): the tray icon (Infobereich) with „Öffnen“ and
//! „AIS.ChatCraft beenden“, „Beim Anmelden starten“, keeping the computer awake while it is
//! plugged in and something is planned, and one running copy per profile (a second start brings
//! the window of the first to the front).
//!
//! Only the desktop app does this; tests never create a tray icon, an autostart entry or a wake
//! lock (AGENTS.md rule 2.4): the engine sees all of it through `aiscraft_engine::BackgroundSystem`.
//! Anything that fails here is logged and falls back to the old behaviour (closing quits), never
//! a crash.

use std::io::Write;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, mpsc};
use std::time::Duration;

use aiscraft_engine::Engine;
use aiscraft_ui::UiRequest;
use serde_json::{Value, json};

/// The program's argument for a start at sign-in: straight into the tray, no window.
pub const HIDDEN_ARG: &str = "--hidden";
/// Longest line the wake channel of the running copy reads.
const MAX_WAKE_LINE: usize = 64 * 1024;
/// At most this many connections of the wake channel at once (#166): a local process cannot use
/// up threads and memory with many of them. A second start needs one.
const MAX_WAKE_CONNECTIONS: usize = 4;
/// A connection that sends nothing for this long is closed (#166).
const WAKE_READ_TIMEOUT: Duration = Duration::from_secs(2);

/// One open connection of the wake channel; it frees its place when it ends.
struct WakeSlot(Arc<std::sync::atomic::AtomicUsize>);

impl WakeSlot {
    /// A place for one more connection, or `None` when all are taken.
    fn take(open: &Arc<std::sync::atomic::AtomicUsize>) -> Option<Self> {
        use std::sync::atomic::Ordering;
        // A plain compare-and-swap loop: `fetch_update` is deprecated on newer toolchains, and
        // its successor `try_update` is not stable on every toolchain we build with.
        let mut n = open.load(Ordering::SeqCst);
        loop {
            if n >= MAX_WAKE_CONNECTIONS {
                return None;
            }
            match open.compare_exchange_weak(n, n + 1, Ordering::SeqCst, Ordering::SeqCst) {
                Ok(_) => return Some(Self(open.clone())),
                Err(now) => n = now,
            }
        }
    }
}

impl Drop for WakeSlot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// Wakes the UI thread when the window is hidden (tray menu, a second start); set once the
/// window exists.
#[derive(Clone, Default)]
pub struct Waker(Arc<OnceLock<egui::Context>>);

impl Waker {
    pub fn set(&self, ctx: &egui::Context) {
        let _ = self.0.set(ctx.clone());
    }

    pub fn wake(&self) {
        if let Some(ctx) = self.0.get() {
            ctx.request_repaint();
        }
    }
}

/// Send `req` to the window and wake it.
fn to_ui(tx: &mpsc::Sender<UiRequest>, waker: &Waker, req: UiRequest) {
    if tx.send(req).is_err() {
        log::debug!("Fenster ist schon geschlossen");
    }
    waker.wake();
}

// ---- autostart --------------------------------------------------------------------------------

/// The autostart entry through `auto-launch`: the registry's Run key on Windows, a login item
/// on macOS, `~/.config/autostart` on Linux.
pub struct DesktopSystem;

impl aiscraft_engine::BackgroundSystem for DesktopSystem {
    fn set_autostart(&self, on: bool) -> Result<(), String> {
        let exe = std::env::current_exe().map_err(|e| format!("Programmpfad unbekannt: {e}"))?;
        let exe = exe.to_str().ok_or("Der Programmpfad enthält Zeichen, die der Autostart nicht kann")?;
        let launch = auto_launch::AutoLaunchBuilder::new()
            .set_app_name("AIS.ChatCraft")
            .set_app_path(exe)
            .set_args(&[HIDDEN_ARG])
            .build()
            .map_err(|e| format!("Eintrag nicht vorbereitet: {e}"))?;
        if on {
            launch.enable().map_err(|e| format!("Eintrag nicht angelegt: {e}"))
        } else if launch.is_enabled().unwrap_or(true) {
            launch.disable().map_err(|e| format!("Eintrag nicht entfernt: {e}"))
        } else {
            Ok(())
        }
    }
}

// ---- keeping awake ----------------------------------------------------------------------------

/// Every 30 s: keep the computer from sleeping while the setting is on, something is planned or
/// running and it is not on battery; let it sleep again otherwise.
pub fn keep_awake_loop(engine: Engine) {
    let spawned = std::thread::Builder::new().name("aiscraft-wach".into()).spawn(move || {
        // Windows ties the wake request to this thread, so it is made and dropped here.
        let mut lock: Option<keepawake::KeepAwake> = None;
        let mut failed = false;
        loop {
            let wanted = aiscraft_engine::keep_awake_wanted(&engine.state()) && !on_battery();
            if wanted && lock.is_none() && !failed {
                match keepawake::Builder::default()
                    .idle(true)
                    .reason("Zeitpläne und Aufgaben von AIS.ChatCraft laufen")
                    .app_name("AIS.ChatCraft")
                    .app_reverse_domain("ai.uds.aiscraft")
                    .create()
                {
                    Ok(l) => lock = Some(l),
                    Err(e) => {
                        // Once per run: the system has no way to keep awake that we can use.
                        log::warn!("Rechner wach halten geht hier nicht: {e}");
                        failed = true;
                    }
                }
            } else if !wanted {
                lock = None;
                failed = false;
            }
            engine.set_awake(lock.is_some());
            std::thread::sleep(Duration::from_secs(30));
        }
    });
    if let Err(e) = spawned {
        log::warn!("Wach halten nicht gestartet: {e}");
    }
}

/// On battery: a battery that is discharging. No battery or no answer: on mains.
fn on_battery() -> bool {
    let Ok(manager) = starship_battery::Manager::new() else { return false };
    let Ok(batteries) = manager.batteries() else { return false };
    batteries.flatten().any(|b| b.state() == starship_battery::State::Discharging)
}

// ---- one copy per profile ---------------------------------------------------------------------

/// Held by the first copy: its lock on `instance.lock` in the data folder.
pub struct Instance {
    _lock: std::fs::File,
    dir: PathBuf,
}

/// Is another copy running with this data folder? Then hand it `quick` (or just „show the
/// window“) and return `Err(())`: this start ends. `Ok(None)` without a data folder or when
/// the lock cannot be taken for another reason; the app then starts as before.
pub fn claim(dir: Option<&Path>, quick: Option<&Value>) -> Result<Option<Instance>, ()> {
    let Some(dir) = dir else { return Ok(None) };
    if let Err(e) = std::fs::create_dir_all(dir) {
        log::warn!("Datenordner nicht angelegt: {e}");
        return Ok(None);
    }
    let file = match std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(dir.join("instance.lock")) {
        Ok(f) => f,
        Err(e) => {
            log::warn!("instance.lock nicht geöffnet: {e}");
            return Ok(None);
        }
    };
    match file.try_lock() {
        Ok(()) => Ok(Some(Instance { _lock: file, dir: dir.to_path_buf() })),
        Err(std::fs::TryLockError::WouldBlock) => match wake_running(dir, quick) {
            Ok(()) => Err(()),
            Err(e) => {
                log::warn!("AIS.ChatCraft läuft schon, ist aber nicht erreichbar ({e}); starte trotzdem");
                Ok(None)
            }
        },
        Err(std::fs::TryLockError::Error(e)) => {
            log::warn!("instance.lock nicht gesperrt: {e}");
            Ok(None)
        }
    }
}

/// Tell the running copy to show its window (and take the quick entry).
fn wake_running(dir: &Path, quick: Option<&Value>) -> std::io::Result<()> {
    let text = std::fs::read_to_string(dir.join("instance"))?;
    let (port, token) = text.trim().split_once(' ').ok_or_else(|| std::io::Error::other("instance unlesbar"))?;
    let port: u16 = port.parse().map_err(|_| std::io::Error::other("instance unlesbar"))?;
    let addr = std::net::SocketAddr::from(([127, 0, 0, 1], port));
    let mut stream = std::net::TcpStream::connect_timeout(&addr, Duration::from_secs(1))?;
    let (method, params) = match quick {
        Some(q) => ("chat.quick_ask", q.clone()),
        None => ("app.open", json!({})),
    };
    let line = json!({"token": token, "id": 1, "method": method, "params": params});
    stream.write_all(format!("{line}\n").as_bytes())?;
    // Wait for the answer, so the running copy has it before this one ends.
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reply = String::new();
    let _ = std::io::BufRead::read_line(&mut std::io::BufReader::new(stream), &mut reply);
    Ok(())
}

impl Instance {
    /// Listen on a free local port for a second start: `app.open` shows the window,
    /// `chat.quick_ask` takes a quick entry. The port and a fresh token are in `instance`
    /// (readable only by this user), as with the control channel.
    pub fn listen(&self, engine: Engine, ui: mpsc::Sender<UiRequest>, waker: Waker) -> std::io::Result<()> {
        let token = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
        let listener = TcpListener::bind(("127.0.0.1", 0))?;
        let port = listener.local_addr()?.port();
        let private = craft_atomic::WriteOptions::default().with_new_file_permissions(craft_atomic::NewFilePermissions::Private);
        private.atomic_write(&self.dir.join("instance"), format!("{port} {token}").as_bytes())?;
        std::thread::Builder::new().name("aiscraft-instanz".into()).spawn(move || {
            let open = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            for stream in listener.incoming().flatten() {
                // All places taken: the connection is closed right away (#166).
                let Some(slot) = WakeSlot::take(&open) else { continue };
                if stream.set_read_timeout(Some(WAKE_READ_TIMEOUT)).is_err() || stream.set_write_timeout(Some(WAKE_READ_TIMEOUT)).is_err() {
                    continue;
                }
                let Ok(read) = stream.try_clone() else { continue };
                let (engine, ui, waker, token) = (engine.clone(), ui.clone(), waker.clone(), token.clone());
                let _ = std::thread::Builder::new().name("aiscraft-instanz-conn".into()).spawn(move || {
                    let _slot = slot;
                    craft_control_protocol::serve_lines(read, stream, &token, MAX_WAKE_LINE, |method, params| {
                        Some(match method.as_str() {
                            "app.open" => {
                                to_ui(&ui, &waker, UiRequest::Open);
                                json!({"ok": true, "result": {}})
                            }
                            "chat.quick_ask" => {
                                // The quick entry brings the window to the front itself.
                                engine.dispatch("chat.quick_ask", params);
                                to_ui(&ui, &waker, UiRequest::Open);
                                json!({"ok": true, "result": {}})
                            }
                            _ => json!({"ok": false, "error": {"kind": "invalid", "message": "Nur app.open und chat.quick_ask"}}),
                        })
                    });
                });
            }
        })?;
        Ok(())
    }
}

// ---- tray icon --------------------------------------------------------------------------------

/// The tray icon with its menu, or `None` when this desktop has none (logged; closing the window
/// then quits as before). Created on the UI thread, in the window's creation.
pub fn tray(ui: mpsc::Sender<UiRequest>, waker: Waker) -> Option<Box<dyn std::any::Any>> {
    let icon = match eframe::icon_data::from_png_bytes(include_bytes!("../../../packaging/icons/aischatcraft-64.png")) {
        Ok(i) => i,
        Err(e) => {
            log::warn!("Symbol für den Infobereich nicht lesbar: {e}");
            return None;
        }
    };
    match platform::tray(ui, waker, icon) {
        Ok(t) => Some(t),
        Err(e) => {
            log::warn!("Kein Symbol im Infobereich ({e}); Schließen beendet AIS.ChatCraft");
            None
        }
    }
}

#[cfg(any(windows, target_os = "macos"))]
mod platform {
    use super::*;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    pub fn tray(ui: mpsc::Sender<UiRequest>, waker: Waker, icon: egui::IconData) -> Result<Box<dyn std::any::Any>, String> {
        let open = MenuItem::new("Öffnen", true, None);
        let quit = MenuItem::new("AIS.ChatCraft beenden", true, None);
        let menu = Menu::new();
        menu.append_items(&[&open, &quit]).map_err(|e| e.to_string())?;
        let icon = tray_icon::Icon::from_rgba(icon.rgba, icon.width, icon.height).map_err(|e| e.to_string())?;
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_menu_on_left_click(false)
            .with_tooltip("AIS.ChatCraft")
            .with_icon(icon)
            .build()
            .map_err(|e| e.to_string())?;
        let (open_id, quit_id) = (open.id().clone(), quit.id().clone());
        let (ui2, waker2) = (ui.clone(), waker.clone());
        MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
            if e.id == open_id {
                to_ui(&ui2, &waker2, UiRequest::Open);
            } else if e.id == quit_id {
                to_ui(&ui2, &waker2, UiRequest::Quit);
            }
        })));
        TrayIconEvent::set_event_handler(Some(move |e: TrayIconEvent| {
            let open = matches!(
                e,
                TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. }
                    | TrayIconEvent::DoubleClick { button: MouseButton::Left, .. }
            );
            if open {
                to_ui(&ui, &waker, UiRequest::Open);
            }
        }));
        Ok(Box::new(tray))
    }
}

/// Linux: a StatusNotifierItem over D-Bus (KDE, GNOME with the AppIndicator extension, most
/// panels). Without a host for it, `spawn` fails and closing quits as before.
#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;
    use ksni::blocking::TrayMethods;

    struct AisTray {
        ui: mpsc::Sender<UiRequest>,
        waker: Waker,
        icon: ksni::Icon,
    }

    impl ksni::Tray for AisTray {
        fn id(&self) -> String {
            "ai.uds.aiscraft".into()
        }
        fn title(&self) -> String {
            "AIS.ChatCraft".into()
        }
        fn icon_pixmap(&self) -> Vec<ksni::Icon> {
            vec![self.icon.clone()]
        }
        fn activate(&mut self, _x: i32, _y: i32) {
            to_ui(&self.ui, &self.waker, UiRequest::Open);
        }
        fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
            use ksni::menu::StandardItem;
            vec![
                StandardItem { label: "Öffnen".into(), activate: Box::new(|t: &mut Self| to_ui(&t.ui, &t.waker, UiRequest::Open)), ..Default::default() }
                    .into(),
                StandardItem {
                    label: "AIS.ChatCraft beenden".into(),
                    activate: Box::new(|t: &mut Self| to_ui(&t.ui, &t.waker, UiRequest::Quit)),
                    ..Default::default()
                }
                .into(),
            ]
        }
    }

    pub fn tray(ui: mpsc::Sender<UiRequest>, waker: Waker, icon: egui::IconData) -> Result<Box<dyn std::any::Any>, String> {
        // ksni wants ARGB32 in network byte order; egui has RGBA.
        let data = icon.rgba.as_chunks::<4>().0.iter().flat_map(|&[r, g, b, a]| [a, r, g, b]);
        let icon = ksni::Icon { width: icon.width as i32, height: icon.height as i32, data: data.collect() };
        let handle = AisTray { ui, waker, icon }.spawn().map_err(|e| e.to_string())?;
        Ok(Box::new(handle))
    }
}

#[cfg(not(any(windows, unix)))]
mod platform {
    use super::*;

    pub fn tray(_ui: mpsc::Sender<UiRequest>, _waker: Waker, _icon: egui::IconData) -> Result<Box<dyn std::any::Any>, String> {
        Err("auf diesem System noch nicht verfügbar".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A second start finds the first through the lock and its wake channel: the window comes to
    /// the front, a quick entry goes to the running copy; a wrong token is refused. No window,
    /// no tray icon.
    #[test]
    fn a_second_start_wakes_the_first_copy() {
        let dir = std::env::temp_dir().join(format!("aiscraft-instance-{}", uuid::Uuid::new_v4()));
        let first = claim(Some(&dir), None).unwrap().expect("the first copy holds the lock");
        let engine = Engine::open(aiscraft_engine::Options { data_dir: None, secrets: None }).unwrap();
        let (tx, rx) = mpsc::channel::<UiRequest>();
        first.listen(engine.clone(), tx, Waker::default()).unwrap();
        assert!(claim(Some(&dir), None).is_err(), "a second start ends after waking the first");
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(UiRequest::Open)));
        assert!(claim(Some(&dir), Some(&json!({"text": "", "screenshot": false}))).is_err());
        assert!(engine.wait_for(Duration::from_secs(5), |s| s.quick.as_ref().map(|q| q.seq) == Some(1)), "the quick entry reached the running copy");
        // A wrong token closes the connection without a reply.
        let text = std::fs::read_to_string(dir.join("instance")).unwrap();
        let (port, _) = text.split_once(' ').unwrap();
        std::fs::write(dir.join("instance"), format!("{port} falsch")).unwrap();
        while rx.try_recv().is_ok() {}
        let _ = claim(Some(&dir), None);
        assert!(rx.recv_timeout(Duration::from_millis(500)).is_err(), "nothing without the token");
        drop(first);
        assert!(claim(Some(&dir), None).unwrap().is_some(), "after the first copy ended, a start takes over");
        assert!(claim(None, None).unwrap().is_none(), "no data folder: no lock");
        let _ = std::fs::remove_dir_all(dir);
    }

    /// #166: at most a few connections at once, each closed after a short silence; a second
    /// start still gets through once they are gone.
    #[test]
    fn the_wake_channel_limits_connections_and_silence() {
        use std::io::Read;
        let dir = std::env::temp_dir().join(format!("aiscraft-instance-{}", uuid::Uuid::new_v4()));
        let first = claim(Some(&dir), None).unwrap().expect("the first copy holds the lock");
        let engine = Engine::open(aiscraft_engine::Options { data_dir: None, secrets: None }).unwrap();
        let (tx, rx) = mpsc::channel::<UiRequest>();
        first.listen(engine, tx, Waker::default()).unwrap();
        let text = std::fs::read_to_string(dir.join("instance")).unwrap();
        let port: u16 = text.split_once(' ').unwrap().0.parse().unwrap();
        let connect = || {
            let s = std::net::TcpStream::connect(("127.0.0.1", port)).unwrap();
            s.set_read_timeout(Some(Duration::from_secs(10))).unwrap();
            s
        };
        // Silent connections take every place; one more is closed at once.
        let idle: Vec<_> = (0..MAX_WAKE_CONNECTIONS).map(|_| connect()).collect();
        std::thread::sleep(Duration::from_millis(300));
        let started = std::time::Instant::now();
        let mut extra = connect();
        assert_eq!(extra.read(&mut [0u8; 16]).unwrap_or(0), 0, "no place left: closed");
        assert!(started.elapsed() < WAKE_READ_TIMEOUT, "closed right away, not after the silence");
        // The silent ones are closed after the read time.
        for mut s in idle {
            let started = std::time::Instant::now();
            assert_eq!(s.read(&mut [0u8; 16]).unwrap_or(0), 0, "a silent connection is closed");
            assert!(started.elapsed() < Duration::from_secs(5));
        }
        // Their places are free again: a second start wakes the first copy.
        std::thread::sleep(Duration::from_millis(300));
        assert!(claim(Some(&dir), None).is_err());
        assert!(matches!(rx.recv_timeout(Duration::from_secs(5)), Ok(UiRequest::Open)));
        drop(first);
        let _ = std::fs::remove_dir_all(dir);
    }
}
