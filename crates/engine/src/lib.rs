//! The AIS.ChatCraft engine (layer 2). It owns the state, the store, the secrets and the backends,
//! and exposes one registry of commands. The egui shell, the CLI and the JSON control channel
//! all dispatch the same commands by id, so everything a person can do, an agent can do.

mod abilities;
mod accounts;
mod action_log;
pub mod ai_badge;
mod ai_label;
mod approval_edit;
mod apps;
mod archive;
mod artifacts;
mod attach;
pub mod background;
mod bots;
mod bridge;
pub mod cards;
mod chat;
mod chat_import;
pub mod citations;
#[cfg(feature = "collab")]
mod collab;
pub mod collabhub;
mod commands;
pub(crate) mod computer;
mod delegate;
mod disk;
mod error_report;
pub mod explore;
mod ext;
mod fallback;
mod files;
pub mod find;
pub mod highlights;
pub mod hub_projects;
pub mod hub_skills;
mod inbox;
mod knowledge;
pub mod learn;
mod links;
mod local_files;
mod mcp_auth;
mod memory;
pub mod office;
mod onboarding;
pub mod openui;
pub mod panel;
mod pictures;
pub mod privacy;
mod proactive;
mod projects;
pub mod quick;
pub mod readability;
pub mod research;
mod room;
pub mod sandbox;
mod schedule_ideas;
mod schedule_templates;
mod schedule_text;
mod schedules;
mod secrets;
mod skills;
mod state;
mod style;
mod tasks;
pub mod templates;
mod temporary;
#[cfg(test)]
mod test_zip;
mod tool_images;
pub mod tools;
mod trust;
mod update;
mod usage;
mod vault;
mod view;
mod voice;
pub mod voice_mode;
mod whats_new;
mod windows;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use aiscraft_backends::{Backend, SecretSink};
use aiscraft_core::{BackendConfig, BackendKind, Error, Result};
use aiscraft_store::Store;
use futures::future::BoxFuture;
use serde_json::Value;

pub use accounts::{BUILTIN_GOOGLE_CLIENT_ID, BUILTIN_MICROSOFT_CLIENT_ID, CatalogEntry, CatalogField, catalog as connector_catalog, catalog_categories};
pub use aiscraft_backends::SESSION_COOKIE;
pub use apps::EmbeddedView;
pub use artifacts::{change_blocks, doc_replace, doc_text, markdown_html, merge_states};
pub use attach::{AIS_ACCEPTS, AttachmentPreview, RangeKind};
pub use background::{BackgroundState, System as BackgroundSystem, TRAY_HINT, keep_awake_wanted, what_stops};
pub use bots::{
    Bot, COLORS as BOT_COLORS, MAX_IDEAS as MAX_BOT_IDEAS, for_conversation as bot_for_conversation, removal_text as bot_removal_text, status as bot_status,
};
pub use chat::{LEFT_OUT, SENT_ALONG};
pub use commands::{CommandSpec, commands};
pub use computer::ComputerState;
pub use delegate::{BOT_ANSWER, BOT_RESULT, BotAnswer, blocked as bot_blocked, bot_answer, chats_asking, mentioned as mentioned_bots};
pub use ext::{ConfigField, ExtensionOffer, ExtensionView, ExtensionsState, PackageRule, PluginSkill};
pub use fallback::{FALLBACK, FallbackModel};
pub use files::{MAX_FILE_BYTES, mime_of};
pub use inbox::InboxItem;
pub use links::{LINK_CHECK, has_links};
pub use local_files::LocalFilesState;
pub use schedule_ideas::ScheduleIdea;
pub use schedule_templates::{TemplateView, template_views};
pub use schedule_text::{CostEstimate, estimate as schedule_cost, rule_text as schedule_rule_text, when_text as schedule_when_text};
pub use schedules::{
    Cron, RunIssue, Schedule, for_conversation as schedule_for_conversation, incomplete as schedule_incomplete, next_run as schedule_next_run, parse_when,
};
pub use secrets::Secrets;
pub use skills::{MAX_SKILLS, MAX_VERSIONS as MAX_SKILL_VERSIONS, Skill};
pub use state::*;
pub use tasks::{
    ENDED_WITH_APP, MAX_TASKS, OpenJob, TASK_RESULT, TaskCard, TaskRecord, TaskStatus, open_jobs, running_summary, schedule_status, task_card, task_status,
};
pub use tools::{obsidian_vaults, presets as connector_presets};
pub use update::{CURRENT_VERSION, finish_update_helper};
pub use vault::{EntryInfo as VaultEntry, totp_at};
pub use view::{VIEWS, ViewAreas};
pub use whats_new::{CHANGELOG, ChangelogSection, WhatsNew, changelog};
pub use windows::{DetachedView, WindowPlace};

pub fn now_ms() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

/// The person at this computer, for greetings when no sign-in (SSO) names them: the full name
/// of the OS account where the system has one, else the login name. Windows, Linux and macOS.
pub fn local_user_name() -> String {
    static NAME: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    NAME.get_or_init(|| {
        let login = std::env::var("USER").or_else(|_| std::env::var("USERNAME")).or_else(|_| std::env::var("LOGNAME")).unwrap_or_default();
        let run = |cmd: &str, args: &[&str]| -> Option<String> {
            let out = std::process::Command::new(cmd).args(args).output().ok()?;
            out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_string()).filter(|s| !s.is_empty())
        };
        let full = if cfg!(target_os = "macos") {
            run("id", &["-F"])
        } else if cfg!(windows) || login.is_empty() {
            None
        } else {
            // passwd: name:x:uid:gid:GECOS:home:shell; the full name is GECOS up to the first comma.
            run("getent", &["passwd", &login])
                .and_then(|l| l.split(':').nth(4).map(|g| g.split(',').next().unwrap_or("").trim().to_string()))
                .filter(|g| !g.is_empty())
        };
        full.unwrap_or(login)
    })
    .clone()
}

/// "04.12. 07:30" in local time.
pub fn format_local(ms: i64) -> String {
    local_at(ms).map(|t| strftime("%d.%m. %H:%M", &t)).unwrap_or_default()
}

/// Local weekday (0 = Monday), day of month, month (1–12) and hour of a moment.
pub fn local_date_parts(ms: i64) -> Option<(u32, u32, u32, u32)> {
    let t = local_at(ms)?;
    Some((t.weekday().to_monday_zero_offset() as u32, t.day() as u32, t.month() as u32, t.hour() as u32))
}

/// When something happened, as people say it: "heute, 10:42", "gestern" or "03.11.".
pub fn friendly_time(ms: i64, now: i64) -> String {
    let (Some(t), Some(n)) = (local_at(ms), local_at(now)) else {
        return String::new();
    };
    if t.date() == n.date() {
        format!("heute, {}", strftime("%H:%M", &t))
    } else if n.date().yesterday().ok() == Some(t.date()) {
        "gestern".to_string()
    } else {
        strftime("%d.%m.", &t)
    }
}

/// A moment (ms since 1970) in the system's time zone; `None` outside the years jiff knows.
pub(crate) fn local_at(ms: i64) -> Option<jiff::ZonedDateTime> {
    jiff::Timestamp::from_millisecond(ms).ok().map(|t| t.to_zoned_datetime(jiff::tz::TimeZone::system()))
}

/// A time written with a `strftime` format; empty when the format does not fit the value, so a
/// format never panics as `Display` would.
pub(crate) fn strftime(format: &str, t: impl Into<jiff::fmt::strtime::BrokenDownTime>) -> String {
    jiff::fmt::strtime::format(format, t).unwrap_or_default()
}

/// The instant of a wall-clock time in `tz`: the earlier one when the clock goes back (autumn),
/// `None` for a time the clock skips (spring).
pub(crate) fn earliest(tz: &jiff::tz::TimeZone, wall: jiff::civil::DateTime) -> Option<jiff::Timestamp> {
    use jiff::tz::AmbiguousOffset;
    let offset = match tz.to_ambiguous_timestamp(wall).offset() {
        AmbiguousOffset::Unambiguous { offset } => offset,
        // `before` is the offset in force before the change: the first of the two instants.
        AmbiguousOffset::Fold { before, .. } => before,
        AmbiguousOffset::Gap { .. } => return None,
    };
    offset.to_timestamp(wall).ok()
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub(crate) struct Inner {
    handle: tokio::runtime::Handle,
    store: Mutex<Store>,
    state: Mutex<Arc<State>>,
    secrets: Secrets,
    backends: Mutex<HashMap<String, Arc<dyn Backend>>>,
    listeners: Mutex<Vec<Box<dyn Fn() + Send + Sync>>>,
    revision: tokio::sync::watch::Sender<u64>,
    /// Per-conversation cancel signals of running generations.
    cancels: Mutex<HashMap<String, tokio::sync::watch::Sender<bool>>>,
    /// How long an answer may go without progress, and at most (#227); shorter in tests.
    pub(crate) answer_limits: Mutex<chat::AnswerLimits>,
    next_notice: std::sync::atomic::AtomicU64,
    tools: tools::ToolRuntime,
    /// Connected apps (#26): the browser opener, test endpoints, one token refresh at a time.
    pub(crate) accounts: accounts::Runtime,
    /// Local files, connector packages, plug-ins and connector views (#25, #43, #28, #74).
    ext: ext::Runtime,
    /// Computer use (#97): the accessibility backend and the programs opened per request.
    pub(crate) computer: computer::Runtime,
    bridge: bridge::Bridge,
    voice: voice::Voice,
    research: research::Stops,
    #[cfg(feature = "collab")]
    collab: collab::Hub,
    /// Copies of attached files, so they stay readable for later requests.
    pub(crate) attachments_dir: PathBuf,
    /// The browser profile for signing in to AIS.chat.
    pub(crate) browser_profile: PathBuf,
    /// May this engine start a browser? Only the real app (with a data folder) does; engines in
    /// memory (tests, scripts) never open windows or start browsers.
    pub(crate) browser_allowed: bool,
    /// Copies of learning apps and printed worksheets to open (`<data>/open`).
    pub(crate) open_dir: PathBuf,
    /// The HTML preview program (`aiscraft-preview`), set by the app when it is installed.
    pub(crate) preview: Mutex<Option<PathBuf>>,
    /// Running previews; they exit when their stdin (held here) closes.
    pub(crate) previews: Mutex<Vec<std::process::Child>>,
    /// The optional H5P player (#62), unpacked (`<data>/h5p-player`).
    pub(crate) h5p_player_dir: PathBuf,
    /// Where the H5P player is downloaded from; `None` for engines in memory unless a test
    /// hands them a local server.
    pub(crate) h5p_player_source: Mutex<Option<learn::h5p_player::Source>>,
    /// Cached pictures of assistants, characters and scenarios (`<data>/personas`).
    pub(crate) pictures_dir: PathBuf,
    /// Per-backend cache kept across restarts (AIS.chat action ids, the persona list), so the
    /// app does not search the web app's JS and reload all lists on every start. None in tests.
    pub(crate) cache_dir: Option<PathBuf>,
    /// Engines in memory fetch pictures only from this local server (tests, the demo).
    pub(crate) picture_origin: Mutex<Option<String>>,
    /// Only the real app (with a data folder) fetches pictures from the network.
    pub(crate) pictures_online: bool,
    /// Test hook: the page reader may reach local addresses (the tests' scripted servers).
    /// Never set outside tests; the real app refuses loopback and private addresses.
    pub(crate) web_local_ok: std::sync::atomic::AtomicBool,
    /// Pages the page reader read over the tool bridge (#122), per chat, until the answer takes them.
    /// See [`Ctx::settings_lock`].
    settings_lock: Mutex<()>,
    pub(crate) bridge_pages: Mutex<HashMap<String, Vec<aiscraft_core::ActivityLink>>>,
    /// Chats in which a tool ran over the tool bridge during the current answer, until the answer
    /// takes the mark: such an answer is never offered „Erneut versuchen“ (#147).
    pub(crate) bridge_used: Mutex<std::collections::HashSet<String>>,
    /// Where the update check reads releases from; off for engines in memory.
    pub(crate) update_feed: Mutex<update::Feed>,
    /// The self-update (#125): release found, running download, prepared restart.
    pub(crate) update_job: update::Runtime,
    /// Placeholder mappings of chats read so far (#55), so drawing never waits for the database.
    pub(crate) privacy_maps: Mutex<HashMap<String, Arc<privacy::Mapping>>>,
    /// The downloadable name recognition (#73): its folder, source and the loaded model.
    pub(crate) ner: privacy::ner::Runtime,
    /// „Eigener Rechner“ (#94): the private machine, where its image comes from.
    pub(crate) sandbox: sandbox::Runtime,
    /// The desktop app's autostart (#149); `None` in tests and the CLI.
    pub(crate) system: Mutex<Option<Arc<dyn background::System>>>,
}

/// What commands and tasks hold. It never owns the runtime, so it can be dropped anywhere.
#[derive(Clone)]
pub struct Ctx(Arc<Inner>);

/// The handle surfaces hold. Owns the async runtime; create it outside of any runtime.
#[derive(Clone)]
pub struct Engine {
    ctx: Ctx,
    _rt: Arc<tokio::runtime::Runtime>,
}

pub struct Options {
    /// Where the database (and the fallback secrets file) live. `None` = in memory, for tests.
    pub data_dir: Option<PathBuf>,
    pub secrets: Option<Secrets>,
}

impl Options {
    /// The per-user data folder, or in portable mode (#58: `portable.txt` next to the program, as
    /// in the portable zip) a folder next to the program, so the stick carries the data along.
    pub fn default_dirs() -> Self {
        let portable = std::env::current_exe().ok().and_then(|exe| portable_data_dir(&exe));
        let dir = portable.or_else(|| directories::ProjectDirs::from("ai", "uds", "aiscraft").map(|d| d.data_dir().to_path_buf()));
        Self { data_dir: dir, secrets: None }
    }
}

/// Portable mode: with `portable.txt` beside `exe`, the data live in `AIS.ChatCraftData/aiscraft`
/// next to it (craft-update keeps its own files in the same `AIS.ChatCraftData` folder).
pub fn portable_data_dir(exe: &std::path::Path) -> Option<PathBuf> {
    let parent = exe.parent()?;
    parent.join("portable.txt").is_file().then(|| parent.join("AIS.ChatCraftData").join("aiscraft"))
}

impl Engine {
    pub fn open(opts: Options) -> Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .thread_name("aiscraft-engine")
            .build()
            .map_err(|e| Error::storage(format!("Laufzeit: {e}")))?;
        let (store, secrets, secret_notice) = match &opts.data_dir {
            Some(dir) => {
                let store = Store::open(&dir.join("aiscraft.db"))?;
                let (secrets, notice) = match opts.secrets {
                    Some(s) => (s, None),
                    None => Secrets::detect(dir.join("secrets.json")),
                };
                (store, secrets, notice)
            }
            None => (Store::open_in_memory()?, opts.secrets.unwrap_or_else(Secrets::memory), None),
        };
        let (tx, _) = tokio::sync::watch::channel(0);
        let ctx = Ctx(Arc::new(Inner {
            handle: rt.handle().clone(),
            store: Mutex::new(store),
            state: Mutex::new(Arc::new(State::default())),
            secrets,
            backends: Mutex::new(HashMap::new()),
            listeners: Mutex::new(Vec::new()),
            revision: tx,
            cancels: Mutex::new(HashMap::new()),
            answer_limits: Mutex::new(chat::AnswerLimits::DEFAULT),
            next_notice: std::sync::atomic::AtomicU64::new(1),
            tools: Default::default(),
            accounts: accounts::Runtime::new(opts.data_dir.is_some() && std::env::var_os("AISCRAFT_NO_BROWSER").is_none()),
            ext: ext::Runtime::new(opts.data_dir.clone()),
            // Only the real app reads real windows; engines in memory (tests, scripts) never do.
            computer: computer::Runtime::new(opts.data_dir.is_some() && !cfg!(test) && std::env::var_os("AISCRAFT_NO_BROWSER").is_none()),
            bridge: Default::default(),
            voice: Default::default(),
            research: Default::default(),
            #[cfg(feature = "collab")]
            collab: Default::default(),
            browser_allowed: opts.data_dir.is_some() && std::env::var_os("AISCRAFT_NO_BROWSER").is_none(),
            browser_profile: opts
                .data_dir
                .clone()
                .map(|d| d.join("browser-profile"))
                .unwrap_or_else(|| std::env::temp_dir().join(format!("aiscraft-browser-{}", std::process::id()))),
            picture_origin: Mutex::new(None),
            pictures_online: opts.data_dir.is_some(),
            web_local_ok: std::sync::atomic::AtomicBool::new(false),
            settings_lock: Mutex::new(()),
            bridge_pages: Mutex::new(HashMap::new()),
            bridge_used: Mutex::new(std::collections::HashSet::new()),
            update_feed: Mutex::new(if opts.data_dir.is_some() && !cfg!(test) && std::env::var_os("AISCRAFT_NO_UPDATE_CHECK").is_none() {
                update::Feed::GitHub
            } else {
                update::Feed::Off
            }),
            update_job: Default::default(),
            cache_dir: opts.data_dir.clone().map(|d| d.join("cache")),
            pictures_dir: opts
                .data_dir
                .clone()
                .map(|d| d.join("personas"))
                .unwrap_or_else(|| std::env::temp_dir().join(format!("aiscraft-personas-{}", std::process::id()))),
            open_dir: opts
                .data_dir
                .clone()
                .map(|d| d.join("open"))
                .unwrap_or_else(|| std::env::temp_dir().join(format!("aiscraft-open-{}", std::process::id()))),
            preview: Mutex::new(None),
            privacy_maps: Mutex::new(HashMap::new()),
            ner: privacy::ner::Runtime::new(opts.data_dir.as_deref()),
            sandbox: sandbox::Runtime::new(opts.data_dir.as_deref()),
            system: Mutex::new(None),
            previews: Mutex::new(Vec::new()),
            // Engines in memory get a folder of their own, so tests never share an install.
            h5p_player_dir: opts
                .data_dir
                .clone()
                .map(|d| d.join("h5p-player"))
                .unwrap_or_else(|| std::env::temp_dir().join(format!("aiscraft-h5p-player-{}", new_id()))),
            h5p_player_source: Mutex::new((opts.data_dir.is_some() && !cfg!(test)).then(learn::h5p_player::Source::github)),
            attachments_dir: opts
                .data_dir
                .clone()
                .map(|d| d.join("attachments"))
                .unwrap_or_else(|| std::env::temp_dir().join(format!("aiscraft-attachments-{}", std::process::id()))),
        }));
        ctx.load()?;
        // Chats longer than 30 days in the trash go for good (#77).
        archive::purge_expired(&ctx);
        // And what tools returned more than 14 days ago (#287).
        archive::expire_tool_results(&ctx);
        // What earlier versions deleted without overwriting it leaves the file, once (#310).
        archive::sweep(&ctx, std::time::Duration::from_secs(30));
        // Messages that waited for an answer when the app ended are normal messages now (#142).
        chat::restore_queued(&ctx);
        // Leftovers of a run that ended without closing (engines in memory share a folder, skip).
        if opts.data_dir.is_some() {
            temporary::clean_up(&ctx);
            quick::clean_up(&ctx);
        }
        if let Some(n) = secret_notice {
            ctx.notice(NoticeLevel::Warning, n);
        }
        let engine = Self { ctx, _rt: Arc::new(rt) };
        engine.ctx.spawn_startup_checks();
        {
            let _guard = engine._rt.enter();
            tools::load(&engine.ctx);
            accounts::load(&engine.ctx);
            mcp_auth::delete_leftovers(&engine.ctx);
            ext::load(&engine.ctx);
            let schedules = schedules::load(&engine.ctx);
            let skills = skills::load(&engine.ctx);
            let bots = bots::load(&engine.ctx);
            let tasks = tasks::load(&engine.ctx);
            let inbox = inbox::load(&engine.ctx);
            let templates = templates::load(&engine.ctx);
            let project_files = knowledge::load(&engine.ctx);
            let search_url = research::load(&engine.ctx);
            engine.ctx.update(|s| {
                s.research.search_url = search_url;
                s.templates = templates;
                s.project_files = project_files;
                s.schedules = schedules;
                s.skills = skills;
                s.bots = bots;
                s.tasks = tasks;
                s.inbox = inbox;
            });
            schedules::start(&engine.ctx);
            vault::refresh(&engine.ctx);
            tools::settle_claims(&engine.ctx);
            privacy::refresh(&engine.ctx);
            sandbox::load(&engine.ctx);
            update::start(&engine.ctx);
            whats_new::start(&engine.ctx);
            learn::h5p_player::refresh(&engine.ctx);
            collabhub::load(&engine.ctx);
            hub_projects::load(&engine.ctx);
            #[cfg(feature = "collab")]
            collab::load(&engine.ctx);
        }
        Ok(engine)
    }

    pub fn ctx(&self) -> &Ctx {
        &self.ctx
    }

    /// Where the HTML preview program is (`aiscraft-preview`, feature `preview` of the app).
    /// Without it, learning apps open in the system browser.
    pub fn set_preview_program(&self, path: Option<PathBuf>) {
        *self.ctx.0.preview.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = path;
        learn::h5p_player::refresh(&self.ctx);
    }

    /// Download the H5P player from a local server instead of the GitHub release (tests and the
    /// offscreen demo): `base` is the folder holding `SHA256SUMS.txt` and the zip, `pinned` the
    /// SHA-256 the code would pin. Only `http://127.0.0.1:…`, only for engines in memory.
    pub fn set_h5p_player_source(&self, base: &str, pinned: Option<&str>) -> Result<()> {
        if self.ctx.0.pictures_online {
            return Err(Error::refused("Nur ohne Datenordner (Tests, Vorschau) erlaubt"));
        }
        if !(base.starts_with("http://127.0.0.1:") || base.starts_with("http://localhost:")) {
            return Err(Error::invalid("Nur ein lokaler Server (http://127.0.0.1:…) ist erlaubt"));
        }
        let source = learn::h5p_player::Source { base: base.trim_end_matches('/').to_string(), pinned: pinned.map(str::to_string) };
        *self.ctx.0.h5p_player_source.lock().unwrap_or_else(PoisonError::into_inner) = Some(source);
        learn::h5p_player::refresh(&self.ctx);
        Ok(())
    }

    /// The current state. Cheap: an `Arc` that stays valid while the engine moves on.
    pub fn state(&self) -> Arc<State> {
        self.ctx.state()
    }

    /// What the desktop app offers here (#149): autostart (`system`), whether it has a tray icon
    /// (closing the window keeps it running) and whether it can keep the computer awake.
    pub fn set_system(&self, system: Option<Arc<dyn background::System>>, tray: bool, keep_awake_available: bool) {
        background::install(&self.ctx, system, tray, keep_awake_available);
    }

    /// The app kept the computer awake (`true`) or let it sleep again, for the settings.
    pub fn set_awake(&self, awake: bool) {
        if self.ctx.state().background.awake != awake {
            self.ctx.update(|s| s.background.awake = awake);
        }
    }

    /// The open chat's messages as people read them: placeholders of „Namen schützen“ translated
    /// back (#55). Drawing, copying and editing use these; the state keeps what the backend saw.
    pub fn shown_messages(&self, state: &State) -> Vec<aiscraft_core::Message> {
        privacy::shown_messages(&self.ctx, state)
    }

    /// Placeholders of chat `conv` in `text` translated back (titles, single texts).
    pub fn reveal(&self, conv: &str, text: &str) -> String {
        privacy::reveal(&self.ctx, conv, text)
    }

    /// The microphone level while dictating, 0..1.
    pub fn mic_level(&self) -> f32 {
        voice::level(&self.ctx)
    }

    /// Run a command and wait for it (CLI, control channel, tests).
    pub fn call(&self, id: &str, params: Value) -> Result<Value> {
        let fut = self.ctx.run(id, params);
        self._rt.block_on(fut)
    }

    /// Run a command in the background; failures become notices (UI).
    pub fn dispatch(&self, id: &str, params: Value) {
        let ctx = self.ctx.clone();
        let fut = ctx.run(id, params);
        let id = id.to_string();
        self.ctx.0.handle.spawn(async move {
            if let Err(e) = fut.await
                && e.kind != aiscraft_core::ErrorKind::Cancelled
            {
                log::warn!("{id}: {e}");
                ctx.notice(NoticeLevel::Error, e.message);
            }
        });
    }

    /// Run a command in the background without a notice on failure (pictures, prefetches).
    pub fn dispatch_quiet(&self, id: &str, params: Value) {
        let fut = self.ctx.run(id, params);
        let id = id.to_string();
        self.ctx.0.handle.spawn(async move {
            if let Err(e) = fut.await {
                log::debug!("{id}: {e}");
            }
        });
    }

    /// Fetch persona pictures from a local server instead of their own hosts, keeping path and
    /// query (tests and the offscreen demo). Only `http://127.0.0.1:…` and `http://localhost:…`.
    pub fn set_picture_origin(&self, origin: Option<&str>) -> Result<()> {
        let origin = match origin {
            Some(o) if o.starts_with("http://127.0.0.1:") || o.starts_with("http://localhost:") => Some(o.trim_end_matches('/').to_string()),
            Some(_) => return Err(Error::invalid("Nur ein lokaler Server (http://127.0.0.1:…) ist erlaubt")),
            None => None,
        };
        *self.ctx.0.picture_origin.lock().unwrap_or_else(PoisonError::into_inner) = origin;
        Ok(())
    }

    /// Let the page reader reach local addresses (tests and the offscreen demo read pages from
    /// their scripted servers). Only for engines in memory; the real app always refuses them.
    pub fn allow_local_web(&self) -> Result<()> {
        if self.ctx.0.pictures_online {
            return Err(Error::refused("Nur ohne Datenordner (Tests, Vorschau) erlaubt"));
        }
        self.ctx.0.web_local_ok.store(true, std::sync::atomic::Ordering::Relaxed);
        Ok(())
    }

    /// Move one of the owner's messages back in time, as if it had been written then (tests and
    /// the offscreen demo: schedule ideas need weeks of history). Only for engines in memory.
    pub fn backdate_message(&self, id: &str, at: i64) -> Result<()> {
        if self.ctx.0.pictures_online {
            return Err(Error::refused("Nur ohne Datenordner (Tests, Vorschau) erlaubt"));
        }
        if self.ctx.store(|st| st.set_message_time(id, at))? { Ok(()) } else { Err(Error::not_found("Nachricht nicht gefunden")) }
    }

    /// Hand the update check a release list (JSON as GitHub's `/releases` sends it) or the error
    /// it should report, instead of asking GitHub (tests and the offscreen demo). Only for
    /// engines in memory; the real app always asks GitHub.
    pub fn set_update_feed(&self, feed: std::result::Result<String, String>) -> Result<()> {
        if self.ctx.0.pictures_online {
            return Err(Error::refused("Nur ohne Datenordner (Tests, Vorschau) erlaubt"));
        }
        *self.ctx.0.update_feed.lock().unwrap_or_else(PoisonError::into_inner) = update::Feed::Scripted(feed);
        Ok(())
    }

    /// Show the self-update as if this copy could replace itself and, with `progress`, as if an
    /// update ran (the offscreen snapshot). Only for engines in memory; nothing is downloaded.
    pub fn set_update_preview(&self, progress: Option<UpdateProgress>) -> Result<()> {
        if self.ctx.0.pictures_online {
            return Err(Error::refused("Nur ohne Datenordner (Tests, Vorschau) erlaubt"));
        }
        self.ctx.update(|s| {
            s.update.can_install = true;
            s.update.progress = progress;
        });
        Ok(())
    }

    /// Where persona pictures are cached.
    pub fn pictures_dir(&self) -> PathBuf {
        self.ctx.0.pictures_dir.clone()
    }

    /// Call `f` after every state change (the UI asks egui to repaint).
    pub fn on_change(&self, f: impl Fn() + Send + Sync + 'static) {
        self.ctx.0.listeners.lock().unwrap_or_else(PoisonError::into_inner).push(Box::new(f));
    }

    /// Block until `pred` holds for the state or the timeout passes. For CLI and tests.
    pub fn wait_for(&self, timeout: Duration, pred: impl Fn(&State) -> bool) -> bool {
        let mut rx = self.ctx.0.revision.subscribe();
        let ctx = self.ctx.clone();
        self._rt.block_on(async move {
            let deadline = tokio::time::Instant::now() + timeout;
            loop {
                if pred(&ctx.state()) {
                    return true;
                }
                if tokio::time::timeout_at(deadline, rx.changed()).await.is_err() {
                    return pred(&ctx.state());
                }
            }
        })
    }

    pub fn block_on<F: std::future::Future>(&self, f: F) -> F::Output {
        self._rt.block_on(f)
    }

    /// A connector view opened as the embedded side panel (`view.open` with `place: panel`),
    /// for the window to show in its sandboxed webview; taken once.
    pub fn take_embedded_view(&self, id: u64) -> Option<EmbeddedView> {
        apps::take_embedded(self.ctx(), id)
    }
}

impl Ctx {
    pub fn state(&self) -> Arc<State> {
        self.0.state.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    pub(crate) fn update<R>(&self, f: impl FnOnce(&mut State) -> R) -> R {
        let (r, rev) = {
            let mut guard = self.0.state.lock().unwrap_or_else(PoisonError::into_inner);
            let s = Arc::make_mut(&mut guard);
            let before = s.open_artifact.clone();
            let r = f(s);
            crate::panel::sync(s, before.as_deref());
            s.revision = s.revision.wrapping_add(1);
            (r, s.revision)
        };
        self.0.revision.send_replace(rev);
        for l in self.0.listeners.lock().unwrap_or_else(PoisonError::into_inner).iter() {
            l();
        }
        r
    }

    /// Held from reading the settings to saving them. They are stored as a whole and commands run
    /// side by side: without it, of two changes at the same moment one was lost.
    pub(crate) fn settings_lock(&self) -> std::sync::MutexGuard<'_, ()> {
        self.0.settings_lock.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    pub(crate) fn store<R>(&self, f: impl FnOnce(&Store) -> Result<R>) -> Result<R> {
        let guard = self.0.store.lock().unwrap_or_else(PoisonError::into_inner);
        f(&guard)
    }

    pub(crate) fn spawn<F>(&self, fut: F)
    where
        F: std::future::Future<Output = ()> + Send + 'static,
    {
        self.0.handle.spawn(fut);
    }

    /// Desktop notifications only from the real app; engines in memory (tests, scripts) stay quiet.
    pub(crate) fn desktop_allowed(&self) -> bool {
        self.0.browser_allowed
    }

    pub fn notice(&self, level: NoticeLevel, text: impl Into<String>) -> u64 {
        self.notice_with(level, text, None)
    }

    pub(crate) fn notice_with(&self, level: NoticeLevel, text: impl Into<String>, action: Option<NoticeAction>) -> u64 {
        let id = self.0.next_notice.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let text = text.into();
        self.update(|s| {
            s.notices.push(Notice { id, level, text, action });
            let excess = s.notices.len().saturating_sub(6);
            s.notices.drain(..excess);
        });
        if level != NoticeLevel::Error {
            let ctx = self.clone();
            self.spawn(async move {
                tokio::time::sleep(Duration::from_secs(if level == NoticeLevel::Warning { 12 } else { 6 })).await;
                ctx.update(|s| s.notices.retain(|n| n.id != id));
            });
        }
        id
    }

    pub(crate) fn backend(&self, id: &str) -> Result<Arc<dyn Backend>> {
        self.0.backends.lock().unwrap_or_else(PoisonError::into_inner).get(id).cloned().ok_or_else(|| Error::not_found(format!("Kein Backend {id}")))
    }

    pub(crate) fn secret_sink(&self) -> SecretSink {
        let ctx = self.clone();
        Arc::new(move |id: &str, secret: String| {
            if let Err(e) = ctx.0.secrets.set(id, Some(&secret)) {
                log::warn!("Sitzung für {id} nicht gespeichert: {e}");
            }
        })
    }

    /// (Re)build the live backend for a config and refresh its view.
    pub(crate) fn install_backend(&self, config: BackendConfig) -> Result<()> {
        let secret = self.0.secrets.get(&config.id)?;
        let has_secret = secret.is_some();
        // An entry from before #315 may have an unencrypted address: it stays and says why it is off.
        let backend = match aiscraft_backends::refused(&config) {
            Some(b) => b,
            None => aiscraft_backends::build(config.clone(), secret, self.secret_sink())?,
        };
        let cached = self.read_backend_cache(&config.id);
        if let Some(actions) = cached.actions {
            backend.seed_actions(actions);
        }
        // Models tried in an earlier run (Vertex): the menu is there before any request.
        let cached_checks = cached.models.filter(|_| has_secret).unwrap_or_default();
        if !cached_checks.is_empty() {
            backend.seed_model_checks(cached_checks.clone());
        }
        let caps = backend.capabilities();
        self.0.backends.lock().unwrap_or_else(PoisonError::into_inner).insert(config.id.clone(), backend);
        self.update(|s| {
            let mut models = s.backend(&config.id).map(|b| b.models.clone()).unwrap_or_default();
            let mut model_checks = s.backend(&config.id).map(|b| b.model_checks.clone()).unwrap_or_default();
            if model_checks.is_empty() {
                model_checks = cached_checks.clone();
            }
            if models.is_empty() {
                models = cached_checks
                    .iter()
                    .filter(|m| m.usable)
                    .map(|m| aiscraft_core::ModelInfo { id: m.id.clone(), name: m.name.clone(), description: None, vision: true, context_window: None })
                    .collect();
            }
            let quota = s.backend(&config.id).and_then(|b| b.quota);
            let speech = s.backend(&config.id).and_then(|b| b.speech.clone());
            let personas = s.backend(&config.id).and_then(|b| b.personas.clone()).or(cached.personas);
            let image_models = s.backend(&config.id).map(|b| b.image_models.clone()).unwrap_or_default();
            let view = BackendView {
                config: config.clone(),
                capabilities: caps,
                has_secret,
                status: BackendStatus::Unknown,
                models,
                quota,
                personas,
                personas_error: None,
                image_models,
                model_checks,
                speech,
            };
            match s.backends.iter_mut().find(|b| b.config.id == config.id) {
                Some(b) => *b = view,
                None => s.backends.push(view),
            }
        });
        Ok(())
    }

    fn cache_file(&self, backend: &str, what: &str) -> Option<PathBuf> {
        let safe: String = backend.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        self.0.cache_dir.as_ref().map(|d| d.join(format!("{safe}.{what}.json")))
    }

    /// What an earlier run remembered for a backend; nothing when missing, too big or unreadable.
    fn read_backend_cache(&self, backend: &str) -> BackendCache {
        fn read<T: serde::de::DeserializeOwned>(path: Option<PathBuf>, cap: u64) -> Option<T> {
            let path = path?;
            if std::fs::metadata(&path).ok()?.len() > cap {
                return None;
            }
            serde_json::from_slice(&std::fs::read(path).ok()?).ok()
        }
        BackendCache {
            actions: read::<std::collections::BTreeMap<String, String>>(self.cache_file(backend, "actions"), 256 * 1024)
                .map(|m| m.into_iter().take(200).filter(|(k, v)| k.len() <= 100 && v.len() <= 100).collect()),
            personas: read(self.cache_file(backend, "personas"), 16 * 1024 * 1024),
            models: read::<Vec<aiscraft_core::ModelCheck>>(self.cache_file(backend, "models"), 1024 * 1024).map(|m| m.into_iter().take(100).collect()),
        }
    }

    /// Keep a backend's action ids and persona list for the next start. Failures only log: the
    /// cache is a speed-up, never needed.
    pub(crate) fn save_backend_cache(&self, backend: &str) {
        let Some(dir) = &self.0.cache_dir else { return };
        let Ok(b) = self.backend(backend) else { return };
        let actions = b.known_actions();
        let personas = self.state().backend(backend).and_then(|v| v.personas.clone());
        let mut files: Vec<(Option<PathBuf>, Vec<u8>)> = Vec::new();
        if !actions.is_empty() {
            files.push((self.cache_file(backend, "actions"), serde_json::to_vec(&actions).unwrap_or_default()));
        }
        if let Some(list) = personas {
            files.push((self.cache_file(backend, "personas"), serde_json::to_vec(&list).unwrap_or_default()));
        }
        let checks = b.model_checks();
        if !checks.is_empty() {
            files.push((self.cache_file(backend, "models"), serde_json::to_vec(&checks).unwrap_or_default()));
        }
        if files.is_empty() {
            return;
        }
        // Only a cache: a full disk or a broken folder is logged (named as such), never shown.
        if let Err(e) = crate::disk::create_dir(dir) {
            log::warn!("Zwischenspeicher: {e}");
            return;
        }
        for (path, bytes) in files {
            if let Some(path) = path
                && !bytes.is_empty()
                && std::fs::read(&path).ok().as_deref() != Some(&bytes[..])
                && let Err(e) = crate::disk::write(&path, &bytes)
            {
                log::warn!("Zwischenspeicher: {e}");
            }
        }
    }

    fn load(&self) -> Result<()> {
        let (mut backends, conversations, trash, projects, memory, settings, artifacts) = self.store(|st| {
            let stored = st.setting("settings")?;
            let mut settings: Settings = stored.clone().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            // Archived chats come along (marked), so they open and are found by title (#77).
            let mut conversations = st.conversations(500)?;
            conversations.extend(st.archived_conversations(2000)?);
            view::keep_for_existing(&mut settings, stored.as_ref(), !conversations.is_empty());
            Ok((st.backends()?, conversations, st.trashed_conversations(2000)?, st.projects()?, st.memory()?, settings, st.artifacts()?))
        })?;
        if backends.is_empty() {
            let ais = BackendConfig {
                id: "ais-chat".into(),
                name: "AIS.chat".into(),
                kind: BackendKind::AisChat,
                base_url: BackendKind::AisChat.default_base_url().into(),
                default_model: None,
                send_context: false,
            };
            self.store(|st| st.save_backend(&ais))?;
            backends.push(ais);
        }
        let selection = self.store(|st| Ok(st.setting("selection")?.and_then(|v| serde_json::from_value::<Selection>(v).ok())))?;
        self.update(|s| {
            s.conversations = conversations;
            s.trash = trash;
            s.projects = projects;
            s.memory = memory;
            s.settings = settings;
            s.artifacts = artifacts;
        });
        for b in &backends {
            if let Err(e) = self.install_backend(b.clone()) {
                self.notice(NoticeLevel::Warning, format!("{}: {e}", b.name));
            }
        }
        let first = backends.first().map(|b| b.id.clone()).unwrap_or_default();
        self.update(|s| {
            s.selection = selection.filter(|sel| s.backend(&sel.backend_id).is_some()).unwrap_or(Selection { backend_id: first, ..Default::default() });
        });
        Ok(())
    }

    fn spawn_startup_checks(&self) {
        for b in self.state().backends.iter().filter(|b| b.has_secret || matches!(b.config.kind, BackendKind::OpenAi | BackendKind::ClaudeCli)) {
            let ctx = self.clone();
            let id = b.config.id.clone();
            let kind = b.config.kind;
            self.spawn(async move {
                let r = commands::refresh_backend(&ctx, &id).await;
                // An expired AIS.chat session: sign in again without a window if the browser
                // profile still has the identity provider's session. Never opens a window.
                if kind == BackendKind::AisChat
                    && r.as_ref().is_err_and(|e| e.kind == aiscraft_core::ErrorKind::Auth)
                    && aiscraft_backends::browser_login::profile_was_used(&aiscraft_backends::browser_login::profile_for(None, &ctx.0.browser_profile))
                    && commands::browser_login(ctx.clone(), serde_json::json!({"id": id, "silent": true, "window": false})).await.is_ok()
                {
                    ctx.notice(NoticeLevel::Info, "AIS.chat-Sitzung automatisch erneuert");
                }
            });
        }
    }

    /// Run a command by id.
    pub fn run(&self, id: &str, params: Value) -> BoxFuture<'static, Result<Value>> {
        match commands::find(id) {
            Some(spec) => (spec.run)(self.clone(), params),
            None => {
                let id = id.to_string();
                Box::pin(async move { Err(Error::not_found(format!("Unbekannter Befehl: {id}"))) })
            }
        }
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod trust_tests;

#[cfg(test)]
mod abilities_tests;
#[cfg(test)]
mod accounts_tests;
#[cfg(test)]
mod agui_tests;
#[cfg(test)]
mod approval_edit_tests;
#[cfg(test)]
mod apps_tests;
#[cfg(test)]
mod archive_tests;
#[cfg(test)]
mod background_tests;
#[cfg(test)]
mod bot_tests;
#[cfg(test)]
mod cards_tests;
#[cfg(test)]
mod chatux_tests;
#[cfg(test)]
mod collabhub_tests;
#[cfg(test)]
mod computer_tests;
#[cfg(test)]
mod hub_projects_tests;
#[cfg(test)]
mod hub_skills_tests;
#[cfg(test)]
mod know_tests;
#[cfg(test)]
mod limits_tests;
#[cfg(test)]
mod local_files_tests;
#[cfg(test)]
mod openui_tests;
#[cfg(test)]
mod panel_tests;
#[cfg(test)]
mod project_tests;
#[cfg(test)]
mod tokens_tests;
#[cfg(test)]
mod voice_tests;

#[cfg(test)]
mod error_report_tests;
#[cfg(test)]
mod nod_tests;
#[cfg(test)]
mod notice_tests;
#[cfg(test)]
mod queue_tests;
#[cfg(test)]
mod sandbox_browser_tests;
#[cfg(test)]
mod sandbox_tests;
#[cfg(test)]
mod schedule_tests;
#[cfg(test)]
mod tool_images_tests;
#[cfg(test)]
mod update_tests;
#[cfg(test)]
mod view_tests;

#[cfg(test)]
pub(crate) fn chat_system_prompt_for_test(c: &Ctx, conv: &aiscraft_core::Conversation, send: bool, takes: bool) -> Option<String> {
    chat::system_prompt_pub(c, conv, send, takes)
}

/// What an earlier run remembered for one backend.
#[derive(Default)]
struct BackendCache {
    actions: Option<std::collections::BTreeMap<String, String>>,
    personas: Option<Vec<aiscraft_core::PersonaInfo>>,
    models: Option<Vec<aiscraft_core::ModelCheck>>,
}
