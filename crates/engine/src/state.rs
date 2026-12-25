//! Everything the UI, CLI and control channel can see. Serde, so agents can read it.

use std::collections::BTreeMap;

use aiscraft_core::{AccountInfo, Artifact, BackendConfig, Capabilities, Conversation, MemoryNote, Message, ModelInfo, Project, RemoteConversation};
use aiscraft_store::SearchHit;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct State {
    /// The last quick entry (#35): the window comes to the front with a new chat.
    pub quick: Option<crate::quick::QuickEntry>,
    /// The settings over the current view (#228, as Nod v0.11.0): open or not, and which part.
    pub settings_view: SettingsView,
    /// The citation opened from an answer (#39): the passage where it stands.
    pub citation: Option<crate::citations::CitationView>,
    /// The connector views in the side panel (MCP Apps, #74), one tab each (`panel`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub panel_views: Vec<DockedView>,
    /// The tabs of the side panel (as in Buzz): contents and connector views, and which one is
    /// in front (`panel.show`, `panel.close`).
    #[serde(default)]
    pub panel: crate::panel::PanelTabs,
    /// The search in the open chat (Strg+F, #41).
    pub find: Option<crate::find::FindState>,
    /// „Entdecken“: tab, kind, search, sort order and filters, for this run (`explore.*`).
    #[serde(default)]
    pub explore: aiscraft_core::ExploreFilter,
    /// Increases with every change; surfaces redraw when it moves.
    pub revision: u64,
    pub backends: Vec<BackendView>,
    /// The chats: in use and archived (`archived`, #77), not those in the trash.
    pub conversations: Vec<Conversation>,
    /// Chats in the trash (#77), most recently deleted first; purged after
    /// [`aiscraft_core::TRASH_DAYS`] days.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trash: Vec<Conversation>,
    pub projects: Vec<Project>,
    /// Files in the projects' knowledge (#32), without their text.
    #[serde(default)]
    pub project_files: Vec<aiscraft_core::ProjectFile>,
    pub memory: Vec<MemoryNote>,
    /// The open conversation; `None` = a new chat that starts on the first message.
    pub current: Option<String>,
    pub messages: Vec<Message>,
    /// Messages of the open chat that have other versions (after edit or regenerate), by id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variants: BTreeMap<String, aiscraft_store::Variant>,
    /// Backend, model and project for the open (or new) chat.
    pub selection: Selection,
    /// Conversations with an answer being generated right now.
    pub generating: Vec<String>,
    /// Messages the person sent while an answer was running (#142), by chat: shown as „wartet“,
    /// answered in the same turn.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub queued: BTreeMap<String, Vec<Message>>,
    /// Tasks, schedules and page watches running in the background (#69), for the status line.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub running: Vec<RunningJob>,
    pub remote: BTreeMap<String, Vec<RemoteConversation>>,
    pub search: Option<SearchState>,
    pub notices: Vec<Notice>,
    /// Benachrichtigungen (schedules, watches, check-ins, hints, tasks), newest first, kept on disk.
    #[serde(default)]
    pub inbox: Vec<crate::inbox::InboxItem>,
    pub settings: Settings,
    pub artifacts: Vec<Artifact>,
    /// The artifact shown next to the chat.
    pub open_artifact: Option<String>,
    /// Increases when any artifact's content changes, so open views reload.
    pub artifact_rev: u64,
    /// Contents in their own window (#75), in the order they were lifted out.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub detached: Vec<crate::windows::DetachedView>,
    pub connectors: Vec<ConnectorView>,
    /// The connected app whose sign-in in the browser is running (#26), by catalog name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub app_sign_in: Option<String>,
    /// Local files (#25): on or off, folders kept out.
    #[serde(default)]
    pub local_files: crate::local_files::LocalFilesState,
    /// Computer use (#97): on or off, the person's own list „Hier nie“.
    #[serde(default)]
    pub computer: crate::computer::ComputerState,
    /// „Eigener Rechner (Sandbox)“ (#94): installed, on, network, what is missing.
    #[serde(default)]
    pub sandbox: crate::sandbox::SandboxState,
    /// Installed connector packages and plug-ins, and the one being installed (#43, #28).
    #[serde(default)]
    pub extensions: crate::ext::ExtensionsState,
    /// Tool calls waiting for the owner's yes or no.
    pub approvals: Vec<Approval>,
    pub schedules: Vec<crate::schedules::Schedule>,
    /// Schedules suggested from the owner's recurring requests (#68).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub schedule_ideas: Vec<crate::schedule_ideas::ScheduleIdea>,
    pub skills: Vec<crate::skills::Skill>,
    /// Bots for separate jobs (#199), each with a chat of its own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub bots: Vec<crate::bots::Bot>,
    /// Tasks started with `task.start` (#196), newest first: working, waiting, failed or done.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tasks: Vec<crate::tasks::TaskRecord>,
    /// A message of the open chat to show (`task.open` jumps to a task's result); the UI scrolls
    /// to it once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub focus_message: Option<String>,
    /// Dictation is recording.
    pub recording: bool,
    /// The voice mode (#40), while it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_mode: Option<crate::voice_mode::VoiceModeView>,
    /// Vault entries, without their secrets.
    pub vault: Vec<crate::vault::EntryInfo>,
    /// „Namen schützen“: class lists (without names) and the composer's preview (#55).
    #[serde(default)]
    pub privacy: crate::privacy::PrivacyState,
    /// Live collaboration (the `collab` plug-in); empty and unavailable without it.
    #[serde(default)]
    pub collab: CollabState,
    /// The last match of the skills from KI-CollabHub (#281).
    #[serde(default)]
    pub hub_skill_sync: crate::hub_skills::SyncState,
    /// Documents shared through KI-CollabHub (#269): local id → the copy there.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hub_links: BTreeMap<String, crate::collabhub::HubLink>,
    /// Projects linked with a project in KI-CollabHub (#283): project id → the project there.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub hub_projects: BTreeMap<String, crate::hub_projects::HubProject>,
    /// The KI-CollabHub projects to choose from in the project dialog (#283).
    #[serde(default)]
    pub hub_project_choices: crate::hub_projects::Choices,
    /// Pictures of assistants, characters and scenarios fetched so far, by
    /// `backend/kind/id`: the cached file, or `None` when there is none (or it failed).
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub persona_pictures: BTreeMap<String, Option<String>>,
    /// Files in the composer, by path: what will be sent (converted, pages picked, location
    /// removed) or why not. Filled by `attachment.prepare`.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub attachments: BTreeMap<String, crate::attach::AttachmentPreview>,
    /// The update check: running version, what the last check found.
    #[serde(default)]
    pub update: UpdateState,
    /// „Neu in Version X“ (#153): open after an update or on `app.whats_new`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub whats_new: Option<crate::whats_new::WhatsNew>,
    /// How often „Neu in Version X“ was opened in this run; never goes back, so the window
    /// opens again after it was closed.
    #[serde(default)]
    pub whats_new_openings: u64,
    /// The optional H5P player (#62): installed or not, and whether it can be shown here.
    #[serde(default)]
    pub h5p_player: crate::learn::h5p_player::PlayerState,
    /// Research in the background (#37).
    #[serde(default)]
    pub research: crate::research::ResearchState,
    /// Templates for recurring tasks (#54).
    #[serde(default)]
    pub templates: Vec<crate::templates::Template>,
    /// Text for the composer from a template or a connector (#53, #54); the UI takes each `seq` once.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub composer_fill: Option<crate::templates::ComposerFill>,
    /// Readability shown under answers (`message.readability`, #48), by message id.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub readability: BTreeMap<String, crate::readability::Readability>,
    /// Running in the background (#149): tray, autostart, wake lock, quit.
    #[serde(default)]
    pub background: crate::background::BackgroundState,
}

/// Whether the settings lie over the current view (#228). The window opens or closes them
/// when `seq` moves and reports when the person closes them, so `app.settings` can toggle.
/// The view in the side panel: its number among the open views and its name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DockedView {
    pub id: u64,
    pub title: String,
    /// The tool message the view belongs to.
    pub message: String,
    /// Embedded in the main window (a sandboxed webview there), else the preview window lies
    /// over the panel.
    pub embedded: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SettingsView {
    pub open: bool,
    /// The part to show: one of [`SETTINGS_TABS`]; `None` for where they were.
    pub tab: Option<String>,
    /// Counts up with every `app.settings`.
    pub seq: u64,
}

/// The parts of the settings, as `app.settings` and `ui.show` name them.
pub const SETTINGS_TABS: [&str; 11] = ["view", "backends", "connectors", "schedules", "skills", "vault", "privacy", "usage", "memory", "appearance", "about"];

/// Work running in the background (#69).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunningJob {
    /// The chat it works in.
    pub id: String,
    pub kind: JobKind,
    pub title: String,
    pub started_at: i64,
    /// What it does right now: the open step of its answer („Webseite lesen“, #224).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// The chat a bot was asked from (#293): its questions show there too.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobKind {
    Task,
    Schedule,
    Watch,
}

/// The update check (`app.check_update`) and, after the person's yes, the self-update
/// (`app.update_now`, #125).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateState {
    /// The running version (`0.1.0`).
    pub current: String,
    /// A newer published release to point out; `None` when there is none, it was skipped or
    /// dismissed for this run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub available: Option<UpdateInfo>,
    pub checking: bool,
    /// Last check (ms since 1970), 0 = never.
    pub last_check: i64,
    /// The result of the last manual check, for the settings ("Du hast die neueste Version").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// "Diese Version überspringen".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<String>,
    /// Hidden until the next start.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dismissed: Option<String>,
    /// This copy can replace itself (craft-update knows how it was installed and may install
    /// there); otherwise the hint offers the download in the browser.
    pub can_install: bool,
    /// „Später“: no hint before this time (ms since 1970); 0 = none. Lasts until the next start.
    pub remind_at: i64,
    /// „Jetzt aktualisieren“ is running or ready for the restart.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub progress: Option<UpdateProgress>,
    /// Why the last update did not go through (German, with the next step).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The restart was started: the window closes so the new version can start.
    pub restart: bool,
    /// The package failed only its signature check, and this copy is not signed by a publisher
    /// either: after the warning in `error`, „Trotzdem installieren“ (`app.update_now` with
    /// `unsigned: true`) may install it with the checksum check alone.
    pub unsigned_offer: bool,
    /// The release tag the warning in `error` was about: „Trotzdem installieren“ installs only
    /// this one, even if a later check found another meanwhile.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unsigned_tag: Option<String>,
}

/// The running self-update.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateProgress {
    /// The version being installed.
    pub version: String,
    pub phase: UpdatePhase,
    /// Bytes downloaded so far and in all (0 when not known).
    pub done: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdatePhase {
    /// The package is being downloaded.
    #[default]
    Download,
    /// It is checked against the release's checksums.
    Verify,
    /// An answer is still being written; the update waits for it.
    WaitAnswer,
    /// craft-update puts it in place.
    Install,
    /// Checked and in place (Windows: ready for the helper); the restart is next.
    Ready,
}

/// A published release newer than the running version.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateInfo {
    /// `0.2.0`
    pub version: String,
    pub tag: String,
    pub name: String,
    /// The release page ("Was ist neu").
    pub url: String,
    /// This computer's download, else the release page.
    pub download: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub published_at: Option<i64>,
    /// Release notes (Markdown, shortened).
    pub notes: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct CollabState {
    /// The plug-in is built in.
    pub available: bool,
    /// The relay new shares go to; empty = none set.
    pub server: String,
    pub shares: Vec<CollabView>,
}

/// One shared artifact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CollabView {
    pub artifact_id: String,
    pub server: String,
    /// The join code (`XXXXX-XXXXX`) and link, to hand on.
    pub code: String,
    pub link: String,
    /// Made this room (may end it for everyone).
    pub owner: bool,
    /// "connecting", "online", "offline" or "ended".
    pub status: String,
    /// The status for people, in German.
    pub detail: String,
    pub peers: u32,
}

/// The key of a persona's picture in [`State::persona_pictures`].
pub fn picture_key(backend: &str, kind: aiscraft_core::PersonaKind, id: &str) -> String {
    format!("{backend}/{}/{id}", kind.as_str())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorView {
    pub id: String,
    pub name: String,
    pub enabled: bool,
    /// "Befehl …" or the URL, without secrets.
    pub target: String,
    /// "off", "connecting", "connected", "error".
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    pub tools: Vec<ConnectorTool>,
    /// The installed package or plug-in it comes from (#43, #28); managed there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub extension: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectorTool {
    /// The name the model sees (unique across connectors).
    pub llm_name: String,
    pub name: String,
    pub title: String,
    pub description: String,
    pub read_only: bool,
    pub destructive: bool,
    #[serde(skip)]
    pub input_schema: serde_json::Value,
    /// The `ui://` view the tool comes with (MCP Apps, #74).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_resource: Option<String>,
    /// Only for the view: the model neither sees nor calls it.
    #[serde(default)]
    pub app_only: bool,
    /// A view of the same connector may call it.
    #[serde(default)]
    pub app_callable: bool,
}

/// A tool call the model wants to make and the owner has to allow.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Approval {
    pub id: String,
    pub conversation_id: String,
    pub tool: String,
    /// Connector and tool title, for people.
    pub label: String,
    pub arguments: serde_json::Value,
    pub destructive: bool,
    /// The trust check's verdict, when it ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trust: Option<TrustVerdict>,
    /// Why the owner is asked, where the verdict does not say it (#292): the check failed or is
    /// switched off, or the action asks although the owner's words cover it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The few values to check, shown in bold on the card (#67); the yes still covers exactly
    /// `arguments`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub highlights: Vec<Highlight>,
    /// A warning for the card, e.g. that the same action may have run already (#24).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    /// Computer use (#97): the window content around the control the step works on, as the
    /// trust check saw it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<String>,
    /// What the yes allows, in plain words, for the card (#197: a schedule reads and drafts).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub info: Option<String>,
    /// The top-level values the owner may change before the yes (#145): text, numbers, yes/no.
    /// Empty where an edit is not offered (computer use, the own computer, schedules).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub editable: Vec<EditField>,
}

/// A value on an approval card that can be changed before the yes (#145).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EditField {
    /// The argument's key.
    pub key: String,
    /// For people: „Betreff“, „An“, or the key.
    pub label: String,
}

/// One value worth checking before a yes: „An“ kollegium@schule.de.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Highlight {
    pub label: String,
    pub value: String,
}

/// Whether the owner's own words cover an action (Nod's trust check).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrustVerdict {
    pub covered: bool,
    /// The owner's words the permission rests on, taken by the app from the named source (never
    /// copied from the checker's answer).
    pub quote: String,
    pub reason: String,
    /// Where the permission comes from: `message:N` (one of the owner's messages) or `rule:N`
    /// (one of the owner's rules, #22).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub source: String,
    /// Each explicit term of the source next to the action's value (#63).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terms: Vec<TrustTerm>,
    /// The owner's prohibition that applies (#22): then the action never runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub forbidden: Option<String>,
    /// The allowing rule the permission rests on, in the owner's words.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rule: Option<String>,
}

/// One explicit term of the owner's words (recipient, date, file, amount) and the action's value.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrustTerm {
    pub term: String,
    pub value: String,
    pub matches: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Selection {
    pub backend_id: String,
    pub model_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    /// Sources of the open chat, or of the next new one.
    #[serde(default)]
    pub sources: aiscraft_core::Sources,
    /// The assistant, character or learning scenario of the open (or next) chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<aiscraft_core::Persona>,
    /// A text chat or an image chat.
    #[serde(default, skip_serializing_if = "aiscraft_core::ConversationKind::is_chat")]
    pub kind: aiscraft_core::ConversationKind,
    /// Aspect ratio for the next image (`quadratic`, `landscape`, `portrait`).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub aspect_ratio: String,
    /// The next new chat is temporary (#34): not kept, not searched, no memory notes.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub temporary: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackendView {
    pub config: BackendConfig,
    pub capabilities: Capabilities,
    pub has_secret: bool,
    pub status: BackendStatus,
    pub models: Vec<ModelInfo>,
    /// The allowance used, where the backend has one (AIS.chat token points).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quota: Option<aiscraft_core::Quota>,
    /// Assistants, characters and learning scenarios (AIS.chat), once loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personas: Option<Vec<aiscraft_core::PersonaInfo>>,
    /// Models that draw images (AIS.chat image generation), if the backend has any.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub image_models: Vec<ModelInfo>,
    /// Why the last attempt to load them failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub personas_error: Option<String>,
    /// Every model tried and whether it worked (Vertex AI: models the project has not enabled).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_checks: Vec<aiscraft_core::ModelCheck>,
    /// Voices and the person's speech settings there (#232, AIS.chat), once loaded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speech: Option<aiscraft_core::SpeechInfo>,
}

impl BackendView {
    /// AIS.chat, signed in, with its speech feature on for the person (or no list of features).
    pub fn ais_speech(&self) -> bool {
        self.config.kind == aiscraft_core::BackendKind::AisChat
            && match &self.status {
                BackendStatus::Ready { account } => account.server_tools.is_empty() || account.server_tools.iter().any(|t| t.id == "speech" && t.enabled),
                _ => false,
            }
    }
    /// A connection with a problem the person can fix (#195, Nod 0.10.15 „Needs attention“): the
    /// sign-in ran out or was refused, or the check failed. Not while it is being checked, and not
    /// one that was never checked.
    pub fn needs_attention(&self) -> bool {
        matches!(self.status, BackendStatus::SignedOut { .. } | BackendStatus::Failed { .. })
    }
    /// An OpenAI-compatible backend with a key, which speaks through `/audio/speech`.
    pub fn openai_speech(&self) -> bool {
        self.config.kind == aiscraft_core::BackendKind::OpenAi && self.has_secret
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "state")]
pub enum BackendStatus {
    #[default]
    Unknown,
    Checking,
    Ready {
        account: AccountInfo,
    },
    SignedOut {
        message: String,
    },
    Failed {
        message: String,
    },
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SearchState {
    pub query: String,
    pub hits: Vec<SearchHit>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoticeLevel {
    Info,
    Success,
    Warning,
    Error,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Notice {
    pub id: u64,
    pub level: NoticeLevel,
    pub text: String,
    /// A command the notice offers ("Rückgängig"), with its label and params.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action: Option<NoticeAction>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NoticeAction {
    pub label: String,
    pub command: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// The look, one of [`THEMES`]: "modern", "glas" (each also "-light" or "-dark", else like the
    /// system) or "omarchy" (follow the desktop theme). "system", "light" and "dark" are the
    /// values of the removed Klassisch look, still accepted and shown as Modern.
    pub theme: String,
    /// Glas: "gradient" (translucent panels over the gradient) or "off" (opaque panels).
    pub transparency: String,
    /// What a chat shows while an answer is on its way, one of [`WAIT_ANIMATIONS`]: "mix" (a
    /// different animation per answer, the default), one animation, or "plain" (the spinner).
    pub wait_animation: String,
    /// The person has picked a look (or closed the question) once; until then the welcome
    /// dialog asks on start.
    pub look_chosen: bool,
    /// Ansicht (#303), one of [`crate::VIEWS`]: "office", "teaching" or "all"; changed with
    /// `view.set`, as are the areas and switches below.
    pub view: String,
    /// The person has chosen a view, or used the app before there were views; until then the
    /// first start may ask.
    pub view_chosen: bool,
    /// The areas the sidebar shows.
    pub view_areas: crate::ViewAreas,
    /// The composer shows every switch instead of keeping them in the plus menu.
    pub all_controls: bool,
    /// The one-time offer to put „Erstellen“ into the sidebar was answered (#303).
    pub create_hint_done: bool,
    /// „Namen schützen“ was set up once (`privacy.onboarding_done`, #73); until then switching
    /// protection on opens the setup.
    pub privacy_onboarded: bool,
    /// Keep notes from "Merke dir: …" and send them to backends that allow context.
    pub memory: bool,
    /// UI zoom.
    pub zoom: f32,
    /// Send with Enter (Shift+Enter for a new line); otherwise Ctrl+Enter.
    pub enter_sends: bool,
    /// Offer tools (connectors, history search, documents) to backends that can call them.
    pub tools: bool,
    /// Before asking, check with a model whether the owner's words cover a tool call.
    pub trust_check: bool,
    /// Run a tool call without asking when the trust check found the owner's words cover it.
    pub auto_allow_covered: bool,
    /// Ask before sending once this month's tokens reach this number (0 = no limit).
    pub monthly_token_limit: u64,
    /// After answers with several tool steps, keep the procedure as a skill.
    pub learn_skills: bool,
    /// Interactive answers in OpenUI Lang (#321, beta; off by default).
    pub openui: bool,
    /// Put fitting skills and excerpts from earlier chats into the context.
    pub recall: bool,
    /// Recall also takes excerpts from archived chats (#77; off by default).
    pub recall_archived: bool,
    /// Skills from KI-CollabHub that nobody verified go along, too (#281; off: only verified ones).
    pub collabhub_unverified_skills: bool,
    /// Check the links in every answer once it is complete (off: only on click).
    pub check_links: bool,
    /// Hourly hints for concrete open needs (off by default).
    pub proactive: bool,
    /// No hints from this hour …
    pub quiet_start: u8,
    /// … until this hour.
    pub quiet_end: u8,
    /// Look for a new version on GitHub once a day (one anonymous request).
    pub update_check: bool,
    /// New worksheets count points (on by default); off: they count right tasks, and models
    /// are told to leave points out. Each sheet has its own switch afterwards.
    pub worksheet_points: bool,
    /// „Erstellt mit KI“ on exports (#57): `ais-chat` (only content from AIS.chat, the
    /// default, as its terms of use ask), `all` or `off`.
    pub ai_label: String,
    /// Write the prompt along with the label (off: a prompt may hold things not meant for a
    /// handout).
    pub ai_label_prompt: bool,
    /// The owner's own rules for the trust check (#22); changed with `trust.rule_add` and
    /// `trust.rule_remove`.
    pub trust_rules: Vec<TrustRule>,
    /// Connectors whose changing tools run without asking in a chat with the person (Jan's
    /// „alle CollabHub-Sachen erlauben“): deleting tools and vault values still ask, prohibitions
    /// still win, tasks and schedules still refuse. Changed with `connector.trust`.
    pub trusted_connectors: Vec<String>,
    /// Backup models in order (#66): when a model request fails because of the model, the answer
    /// continues on the first one that may take it. Changed with `fallback.set`.
    pub fallback_models: Vec<crate::fallback::FallbackModel>,
    /// Backup models at another service may get the chat (off by default).
    pub fallback_other_services: bool,
    /// Closing the window keeps AIS.ChatCraft running in the tray (#149, on by default: owner's
    /// decision 2026-11-30), so schedules, watches, check-ins and tasks keep working.
    pub tray: bool,
    /// The one-time hint after the first close was shown.
    pub tray_hint_shown: bool,
    /// „Rechner wach halten, solange er am Strom hängt“ while something is planned (off by default).
    pub keep_awake: bool,
    /// „Beim Anmelden starten“, in the tray (off by default); changed with `app.autostart`.
    pub autostart: bool,
    /// The model for background work (#198, Nod 0.10.12): schedules, check-ins and tasks the app
    /// or the model starts. Empty: the model of the chat they come from. Changed with
    /// `background.model`.
    pub background_backend: String,
    pub background_model: String,
    /// The voice answers are read with (#232, a name from `voice.voices`). Empty: the default
    /// voice set in AIS.chat. An assistant or character with its own voice keeps that one.
    pub voice: String,
    /// „Nur Sprache“ (#232): answers are read aloud on their own, and a character's greeting.
    /// None: as set in AIS.chat (`defaultIsSpeechOnly`). An assistant or character set to
    /// „Nur Sprache“ in AIS.chat reads aloud either way.
    pub speech_only: Option<bool>,
}

/// What a rule does: let matching actions run without asking, or never let them run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum RuleKind {
    Allow,
    Forbid,
}

/// One of the owner's rules, in their words („Lesen in Obsidian immer“, „nie Mails an Eltern
/// senden“).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TrustRule {
    pub id: String,
    pub kind: RuleKind,
    pub text: String,
    /// Only for this connector (id); empty: every connector.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub connector: String,
}

/// Accepted values of the `wait_animation` setting.
pub const WAIT_ANIMATIONS: &[&str] = &["mix", "pencil", "bulb", "books", "planets", "plane", "brush", "plain"];

/// Accepted values of the `theme` setting.
pub const THEMES: &[&str] = &["modern", "modern-light", "modern-dark", "glas", "glas-light", "glas-dark", "system", "light", "dark", "omarchy"];

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "modern".into(),
            transparency: "gradient".into(),
            wait_animation: "mix".into(),
            look_chosen: false,
            view: "all".into(),
            view_chosen: false,
            view_areas: crate::ViewAreas::default(),
            all_controls: true,
            create_hint_done: false,
            privacy_onboarded: false,
            memory: true,
            zoom: 1.0,
            enter_sends: true,
            tools: true,
            trust_check: true,
            auto_allow_covered: true,
            monthly_token_limit: 0,
            learn_skills: true,
            openui: false,
            recall: true,
            recall_archived: false,
            collabhub_unverified_skills: false,
            check_links: false,
            proactive: false,
            quiet_start: 22,
            quiet_end: 7,
            update_check: true,
            worksheet_points: true,
            ai_label: "ais-chat".into(),
            ai_label_prompt: false,
            trust_rules: Vec::new(),
            trusted_connectors: Vec::new(),
            fallback_models: Vec::new(),
            fallback_other_services: false,
            tray: true,
            tray_hint_shown: false,
            keep_awake: false,
            autostart: false,
            background_backend: String::new(),
            background_model: String::new(),
            voice: String::new(),
            speech_only: None,
        }
    }
}

impl State {
    /// A service is set up that can read answers aloud: AIS.chat signed in with its speech
    /// feature on, or an OpenAI-compatible backend with a key. Same rule as `voice.speak`
    /// (`voice::tts_provider`), so the „Vorlesen“ button shows only where it can work.
    pub fn speech_available(&self) -> bool {
        self.backends.iter().any(|b| b.ais_speech() || b.openai_speech())
    }
    pub fn backend(&self, id: &str) -> Option<&BackendView> {
        self.backends.iter().find(|b| b.config.id == id)
    }
    /// Whether a connection needs attention (#195): the settings show a dot at „Dienste“.
    pub fn backends_need_attention(&self) -> bool {
        self.backends.iter().any(BackendView::needs_attention)
    }
    pub fn conversation(&self, id: &str) -> Option<&Conversation> {
        self.conversations.iter().find(|c| c.id == id)
    }
    /// The chats in use: neither archived nor temporary (#77, #34), as the sidebar lists them.
    pub fn listed_conversations(&self) -> impl Iterator<Item = &Conversation> {
        self.conversations.iter().filter(|c| !c.archived && !c.temporary)
    }
    /// Archived chats (#77), most recently updated first.
    pub fn archived_conversations(&self) -> Vec<&Conversation> {
        let mut out: Vec<&Conversation> = self.conversations.iter().filter(|c| c.archived).collect();
        out.sort_by_key(|c| std::cmp::Reverse(c.updated_at));
        out
    }
    /// A temporary chat (#34) needs a backend that keeps no history of its own. AIS.chat stores
    /// every chat in its own history, so there is none with it.
    pub fn temporary_possible(&self, backend_id: &str) -> bool {
        self.backend(backend_id).is_none_or(|b| b.config.kind != aiscraft_core::BackendKind::AisChat)
    }
    pub fn share(&self, artifact: &str) -> Option<&CollabView> {
        self.collab.shares.iter().find(|s| s.artifact_id == artifact)
    }
    pub fn is_generating(&self, conv: &str) -> bool {
        self.generating.iter().any(|g| g == conv)
    }
    /// What a backend lists about a persona (description, greeting, suggestions), if loaded.
    pub fn persona_info(&self, backend: &str, p: &aiscraft_core::Persona) -> Option<&aiscraft_core::PersonaInfo> {
        self.backend(backend)?.personas.as_ref()?.iter().find(|x| x.kind == p.kind && x.id == p.id)
    }
    /// The model for background work (#198), when one is set and its service is still there.
    pub fn background_model(&self) -> Option<(String, String)> {
        let s = &self.settings;
        (!s.background_model.is_empty() && self.backend(&s.background_backend).is_some()).then(|| (s.background_backend.clone(), s.background_model.clone()))
    }
    pub fn model_name(&self, backend: &str, model: &str) -> String {
        self.backend(backend)
            .and_then(|b| b.models.iter().chain(&b.image_models).find(|m| m.id == model))
            .map(|m| m.name.clone())
            .unwrap_or_else(|| model.to_string())
    }
}
