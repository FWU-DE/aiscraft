use serde::{Deserialize, Serialize};

use crate::Millis;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    System,
    User,
    Assistant,
    /// The result of a tool call, answering an assistant message's `tool_calls`.
    Tool,
}

impl Role {
    pub fn as_str(self) -> &'static str {
        match self {
            Role::System => "system",
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "system" => Some(Role::System),
            "user" => Some(Role::User),
            "assistant" => Some(Role::Assistant),
            "tool" => Some(Role::Tool),
            _ => None,
        }
    }
}

/// A file attached to a user message. `remote_id` is set once a backend that keeps files
/// server-side (AIS.chat) has accepted the upload; other backends get `text` or `data_base64` inline.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct Attachment {
    pub name: String,
    pub mime: String,
    pub size: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_id: Option<String>,
    /// Extracted text for text-like files, sent inline to backends without uploads.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Image bytes for vision models, base64.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data_base64: Option<String>,
}

/// The type of an attachment that is a web link (its name is the URL).
pub const LINK_MIME: &str = "text/uri-list";

impl Attachment {
    /// A web link attached to a message. Backends without uploads read it as text.
    pub fn link(url: &str) -> Self {
        Attachment { name: url.to_string(), mime: LINK_MIME.into(), size: 0, text: Some(format!("Link: {url}")), ..Default::default() }
    }
    pub fn is_link(&self) -> bool {
        self.mime == LINK_MIME
    }
}

/// One step of server-side agent work (AIS.chat shows "Websuche", "Datei lesen"…).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ActivityStep {
    #[serde(default)]
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    #[serde(default)]
    pub done: bool,
    #[serde(default)]
    pub failed: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<ActivityLink>,
    /// A document the server generated (AIS.chat `generateDocument`), offered for saving.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document: Option<GeneratedDocument>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ActivityLink {
    pub title: String,
    pub url: String,
    /// The server could not read this page.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub failed: bool,
    /// The answer draws on this page (a citation or a page read for it): shown under the answer.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cited: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct GeneratedDocument {
    pub file_name: String,
    pub format: String,
    /// For `docx` and `pdf` AIS.chat sends Markdown and converts it itself; `html` is the page.
    pub content: String,
    /// The document's title (AIS.chat since 2026-11, used for the Word/PDF title).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Message {
    pub id: String,
    pub conversation_id: String,
    pub role: Role,
    pub content: String,
    pub created_at: Millis,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<Attachment>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub activity: Vec<ActivityStep>,
    /// Set when generation failed; the content then holds what arrived before the failure.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<Usage>,
    /// Tools the assistant asked to call in this message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
    /// For `Role::Tool`: which call this answers and whether it failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_result: Option<ToolResultInfo>,
    /// What the model thought before answering, as the backend summarises it (Claude's thinking,
    /// `reasoning_content` of OpenAI-compatible servers). Shown folded above the answer.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub thinking: String,
    /// Passages of attached documents or web pages that back statements of this answer (#39).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub citations: Vec<Citation>,
    /// A failed answer that may simply be sent again („Erneut versuchen“, #147): it failed before
    /// any tool step ran, for a cause that may pass (network, server error, rate limit, timeout).
    /// The engine decides; the UI only shows the button.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub retry: bool,
}

/// A passage that backs a statement of an answer (#39, Claude's citations): where in an attached
/// document or on which web page it stands.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Citation {
    /// The words of the source, as the model quotes them.
    #[serde(default)]
    pub cited_text: String,
    /// The statement of the answer they back.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub claim: String,
    /// The document's title (the file name) or the page's title.
    #[serde(default)]
    pub title: String,
    /// A web page: its address.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Characters `start..end` in a text document (0-based, end excluded).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chars: Option<(u64, u64)>,
    /// Pages `first..=last` of a PDF (1-based).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pages: Option<(u64, u64)>,
    /// Which document of the request (0-based, in the order they were sent).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_index: Option<u64>,
}

impl Citation {
    /// Where the passage stands, for people: "S. 3", "S. 3–4", or the page title.
    pub fn place(&self) -> String {
        match self.pages {
            Some((a, b)) if b > a => format!("S. {a}–{b}"),
            Some((a, _)) => format!("S. {a}"),
            None => String::new(),
        }
    }
}

/// A tool the model may call.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpec {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
    /// What happened: "ok", "error", "denied" (set once it ran).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub outcome: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ToolResultInfo {
    pub call_id: String,
    pub name: String,
    #[serde(default)]
    pub is_error: bool,
    /// The interactive view the tool comes with (MCP Apps, #74): a card „Ansicht öffnen“.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view: Option<ToolView>,
    /// Set when a connector's open view put this entry into the chat (#74): `"message"`
    /// (`ui/message`) or `"context"` (`ui/update-model-context`). Untrusted data, never the
    /// person's words: it goes to the model marked as such, and the trust check never counts it
    /// as a request.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub from_view: Option<String>,
}

/// A connector tool's view (MCP Apps, #74): where it is and what it shows first.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ToolView {
    /// The connector's id.
    pub connector: String,
    /// The tool's name at the connector.
    pub tool: String,
    /// The `ui://` resource.
    pub resource: String,
    /// The tool's structured result, for the view (capped).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub structured: Option<serde_json::Value>,
    /// Why the call did not run (refused, not asked, cut off midway): the view gets
    /// `ui/notifications/tool-cancelled` instead of a result.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cancelled: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Usage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub backend_id: String,
    pub model_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub created_at: Millis,
    pub updated_at: Millis,
    #[serde(default)]
    pub pinned: bool,
    /// What this chat may use besides the conversation itself.
    #[serde(default)]
    pub sources: Sources,
    /// The assistant, character or learning scenario this chat talks to (AIS.chat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<Persona>,
    /// A text chat or an image chat.
    #[serde(default, skip_serializing_if = "ConversationKind::is_chat")]
    pub kind: ConversationKind,
    /// The server's id for this chat when it differs from the local id (AIS.chat image chats,
    /// whose id the server picks).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_id: Option<String>,
    /// A temporary chat (#34): kept in memory only, never written to disk, not searched or
    /// recalled, no memory notes; gone once it is closed.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub temporary: bool,
    /// Archived (#77): out of the sidebar and „Zuletzt bearbeitet“, kept whole; recalled only
    /// with the setting `recall_archived`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub archived: bool,
    /// In the trash since (#77); purged [`TRASH_DAYS`] days later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub deleted_at: Option<Millis>,
}

/// Days a deleted chat stays in the trash before it is purged (#77).
pub const TRASH_DAYS: i64 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConversationKind {
    #[default]
    Chat,
    /// Every message is a prompt for an image model (AIS.chat `generateImageAction`).
    Image,
}

impl ConversationKind {
    pub fn is_chat(&self) -> bool {
        *self == ConversationKind::Chat
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "chat" | "text" => Some(ConversationKind::Chat),
            "image" | "image-generation" | "bild" => Some(ConversationKind::Image),
            _ => None,
        }
    }
}

/// What kind of configured partner a chat can talk to on AIS.chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PersonaKind {
    /// A custom assistant ("Assistent", `assistantId`).
    Assistant,
    /// A character, e.g. a historical figure ("Dialogpartner" in AIS.chat, `characterId`).
    Character,
    /// A learning scenario ("Lernszenario", `learningScenarioId`).
    LearningScenario,
}

impl PersonaKind {
    pub const ALL: [PersonaKind; 3] = [PersonaKind::Assistant, PersonaKind::Character, PersonaKind::LearningScenario];
    pub fn as_str(self) -> &'static str {
        match self {
            PersonaKind::Assistant => "assistant",
            PersonaKind::Character => "character",
            PersonaKind::LearningScenario => "learning_scenario",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "assistant" | "assistent" | "custom_gpt" => Some(PersonaKind::Assistant),
            "character" | "figur" => Some(PersonaKind::Character),
            "learning_scenario" | "learning-scenario" | "lernszenario" | "scenario" => Some(PersonaKind::LearningScenario),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            PersonaKind::Assistant => "Assistent",
            PersonaKind::Character => "Dialogpartner",
            PersonaKind::LearningScenario => "Lernszenario",
        }
    }
    pub fn plural(self) -> &'static str {
        match self {
            PersonaKind::Assistant => "Assistenten",
            PersonaKind::Character => "Dialogpartner",
            PersonaKind::LearningScenario => "Lernszenarien",
        }
    }
}

/// The partner a conversation remembers: enough to send to the right one again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Persona {
    pub kind: PersonaKind,
    pub id: String,
    #[serde(default)]
    pub name: String,
}

/// An assistant, character or learning scenario as the backend lists it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PersonaInfo {
    pub kind: PersonaKind,
    pub id: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Made by the signed-in person (otherwise shared with them).
    #[serde(default)]
    pub own: bool,
    /// The character's first line, shown before the person writes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub initial_message: Option<String>,
    /// The task a learning scenario sets.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exercise: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prompt_suggestions: Vec<String>,
    /// The model it was made for, if it says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model_id: Option<String>,
    /// Its picture: a signed, short-lived https URL (AIS.chat `maybeSignedPictureUrl`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub picture_url: Option<String>,
    /// Marked as a favourite by the signed-in person.
    #[serde(default)]
    pub favorite: bool,
    /// Web search as set in AIS.chat for this entity (`isWebSearchEnabled`), if it says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub web_search: Option<bool>,
    /// Last change in AIS.chat (`updatedAt`, ISO 8601 in UTC), for „Neueste zuerst“.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// How much it was used lately across AIS.chat (`popularity`), for „Beliebteste zuerst“.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub popularity: u64,
    /// Where AIS.chat lists it besides „Meine“: the tabs Offiziell, Schulintern and Community.
    #[serde(default, skip_serializing_if = "PersonaSharing::is_empty")]
    pub sharing: PersonaSharing,
    /// School types, grades, subjects, … it was tagged with (`filterGroup`), as AIS.chat's keys.
    #[serde(default, skip_serializing_if = "PersonaFilters::is_empty")]
    pub filters: PersonaFilters,
}

fn is_zero(n: &u64) -> bool {
    *n == 0
}

/// The overview tabs of AIS.chat an entity shows up in (`OverviewFilter`), besides „Meine“ and
/// „Favoriten“, which [`PersonaInfo::own`] and [`PersonaInfo::favorite`] say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonaSharing {
    /// „Offiziell“: provided for the federal state (`isGlobal`).
    pub official: bool,
    /// „Schulintern“: shared within one of the person's schools.
    pub school: bool,
    /// „Community“: shared with every teacher (`isCommunityShared`).
    pub community: bool,
}

impl PersonaSharing {
    pub fn is_empty(&self) -> bool {
        !self.official && !self.school && !self.community
    }
}

/// The filter values of one entity, as AIS.chat's keys (`grammar-school`, `range-2`, …).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PersonaFilters {
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub school_types: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub grade_ranges: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub subjects: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub categories: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub federal_states: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub languages: Vec<String>,
}

impl PersonaFilters {
    pub fn is_empty(&self) -> bool {
        crate::explore::FilterGroup::ALL.iter().all(|g| self.get(*g).is_empty())
    }
    pub fn get(&self, group: crate::explore::FilterGroup) -> &[String] {
        use crate::explore::FilterGroup as G;
        match group {
            G::SchoolTypes => &self.school_types,
            G::GradeRanges => &self.grade_ranges,
            G::Subjects => &self.subjects,
            G::Categories => &self.categories,
            G::FederalStates => &self.federal_states,
            G::Languages => &self.languages,
        }
    }
    pub fn get_mut(&mut self, group: crate::explore::FilterGroup) -> &mut Vec<String> {
        use crate::explore::FilterGroup as G;
        match group {
            G::SchoolTypes => &mut self.school_types,
            G::GradeRanges => &mut self.grade_ranges,
            G::Subjects => &mut self.subjects,
            G::Categories => &mut self.categories,
            G::FederalStates => &mut self.federal_states,
            G::Languages => &mut self.languages,
        }
    }
}

/// A chat's path in AIS.chat's web app (`getConversationPath`).
pub fn ais_conversation_path(persona: Option<&Persona>, conversation_id: &str) -> String {
    match persona {
        Some(p) => {
            let base = match p.kind {
                PersonaKind::Assistant => "assistants",
                PersonaKind::Character => "characters",
                PersonaKind::LearningScenario => "learning-scenarios",
            };
            format!("/{base}/d/{}/{conversation_id}", p.id)
        }
        None => format!("/d/{conversation_id}"),
    }
}

impl PersonaInfo {
    pub fn persona(&self) -> Persona {
        Persona { kind: self.kind, id: self.id.clone(), name: self.name.clone() }
    }
}

/// The sources a chat draws on. All on by default; each can be switched off per chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sources {
    /// Offer tools at all (documents, history search, connectors).
    pub tools: bool,
    /// The owner's memory notes.
    pub memory: bool,
    /// The project's instructions.
    pub project: bool,
    /// Searching the other chats (the history_search tool).
    pub history: bool,
    /// The web: the backend's own web search (Claude) or the built-in page reader (other
    /// backends with tool calling).
    pub web: bool,
    /// Connectors this chat may use: `None` = every enabled one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connectors: Option<Vec<String>>,
    /// For backends without a system prompt (AIS.chat): the person agreed that memory and project
    /// instructions go along at the top of a message, where they stay in the backend's history.
    /// Off by default, so older chats never start sending them.
    #[serde(default)]
    pub inline: bool,
    /// Fingerprint of the context last sent that way; it is sent again only when it changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inline_sent: Option<String>,
    /// Skills and excerpts from earlier chats already sent that way (AIS.chat keeps them in its
    /// history): each goes along once per chat. Newest last, capped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inline_recalled: Vec<String>,
    /// Recall may also send excerpts from chats with another service (another backend) to this
    /// chat's service. Off by default: chats with Claude never reach AIS.chat unasked, and the
    /// other way round.
    #[serde(default)]
    pub other_services: bool,
    /// „Namen schützen“ (#55): names and personal data become placeholders before sending.
    /// `None` = automatic: on once a class list for the chat's project (or for all chats) exists.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub protect: Option<bool>,
    /// How much the model thinks before answering (#30): `low`, `medium`, `high`, `max`;
    /// `None` = the model's default. Only backends with a thinking switch (Claude) use it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    /// How answers are written (#31): `concise`, `explanatory`, `formal` or `custom` (after
    /// `style_sample`); `None` = normal.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
    /// The example text a custom style imitates.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_sample: Option<String>,
    /// For backends without a system prompt (AIS.chat): fingerprint of the style hint last sent in
    /// a message; the hint goes along again only when the style changes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style_sent: Option<String>,
    /// The owner's own writing style (#20) goes along with writing requests; on by default, as
    /// part of the memory.
    #[serde(default = "yes")]
    pub own_style: bool,
    /// The project's files (#32): fitting parts go along with every message.
    #[serde(default = "yes")]
    pub knowledge: bool,
    /// For backends that keep the chat on their server (AIS.chat): parts of project files sent
    /// already (`file:chunk`), each goes along once per chat. Newest last, capped.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub knowledge_sent: Vec<String>,
}

impl Default for Sources {
    fn default() -> Self {
        Self {
            tools: true,
            memory: true,
            project: true,
            history: true,
            web: true,
            connectors: None,
            inline: false,
            inline_sent: None,
            inline_recalled: Vec::new(),
            other_services: false,
            protect: None,
            effort: None,
            style: None,
            style_sample: None,
            style_sent: None,
            own_style: true,
            knowledge: true,
            knowledge_sent: Vec::new(),
        }
    }
}

impl Sources {
    /// Memory and project instructions as they apply to a backend: without a system prompt only
    /// when the person agreed to send them inline.
    pub fn memory_for(&self, takes_system: bool) -> bool {
        self.memory && (takes_system || self.inline)
    }

    pub fn project_for(&self, takes_system: bool) -> bool {
        self.project && (takes_system || self.inline)
    }

    pub fn allows_connector(&self, id: &str) -> bool {
        self.tools && self.connectors.as_ref().is_none_or(|c| c.iter().any(|x| x == id))
    }
}

/// A project (#146), e.g. „Mathe 7b“: groups chats that share instructions, files (its knowledge,
/// [`ProjectFile`]) and class lists.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub id: String,
    pub name: String,
    /// Custom instructions sent as the system prompt of every chat in the project.
    pub instructions: String,
    pub created_at: Millis,
    /// Class lists („Namen schützen“, #55) the project names, by id: every chat in the project
    /// protects their names automatically (owner's decision on #146). Only ids, never names.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub class_lists: Vec<String>,
}

/// A file in a project's knowledge (#32): its text is extracted on the device and searched; the
/// fitting parts go along with every chat in the project.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectFile {
    pub id: String,
    pub project_id: String,
    pub name: String,
    pub mime: String,
    /// Bytes of the original file.
    pub size: u64,
    /// Characters of the extracted text.
    pub chars: u64,
    /// The kept copy in the data folder.
    pub path: String,
    pub added_at: Millis,
}

/// What kind of artifact: a Markdown document, a whiteboard, a learning app (one self-contained
/// HTML file), an interactive worksheet (`aiscraft-worksheet` JSON, see [`crate::worksheet`]) or
/// H5P content (`aiscraft-h5p` JSON, see [`crate::h5p`]).
/// All are CRDTs (yrs) so they can be shared live without changing their format; documents,
/// apps and worksheets are one text each ([`ArtifactKind::is_text`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArtifactKind {
    Document,
    Board,
    App,
    Worksheet,
    /// H5P content (`aiscraft-h5p` JSON, see [`crate::h5p`]); saved as a `.h5p` package.
    H5p,
}

impl ArtifactKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ArtifactKind::Document => "document",
            ArtifactKind::Board => "board",
            ArtifactKind::App => "app",
            ArtifactKind::Worksheet => "worksheet",
            ArtifactKind::H5p => "h5p",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "document" | "doc" => Some(ArtifactKind::Document),
            "board" | "whiteboard" => Some(ArtifactKind::Board),
            "app" | "learning_app" | "html" => Some(ArtifactKind::App),
            "worksheet" | "arbeitsblatt" => Some(ArtifactKind::Worksheet),
            "h5p" => Some(ArtifactKind::H5p),
            _ => None,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            ArtifactKind::Document => "Dokument",
            ArtifactKind::Board => "Whiteboard",
            ArtifactKind::App => "Lern-App",
            ArtifactKind::Worksheet => "Arbeitsblatt",
            ArtifactKind::H5p => "H5P",
        }
    }
    /// Stored as one yrs text (documents, learning apps, worksheets, H5P), not as a board.
    pub fn is_text(self) -> bool {
        self != ArtifactKind::Board
    }
}

/// A document or board. Its content (the CRDT state) is stored separately.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Artifact {
    pub id: String,
    pub kind: ArtifactKind,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<String>,
    pub created_at: Millis,
    pub updated_at: Millis,
}

/// One saved version of an artifact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ArtifactVersion {
    pub artifact_id: String,
    pub version: i64,
    pub created_at: Millis,
    /// Why it was saved: "KI-Überarbeitung", "Manuell", …
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BackendKind {
    /// AIS.chat through the signed-in web session (cookie).
    AisChat,
    /// Any server speaking the OpenAI chat completions API: OpenAI, Ollama, LM Studio,
    /// OpenRouter, vLLM, and AIS.chat's own `/v1` API with an API key.
    OpenAi,
    Anthropic,
    /// The local Claude Code CLI (`claude -p`), signed in with a claude.ai subscription.
    ClaudeCli,
    /// Google Vertex AI, signed in with a service account key (JSON): Claude through Anthropic's
    /// Messages API, Gemini through Vertex' OpenAI-compatible endpoint. The "address" is the
    /// region (`global`, `us`, `eu`, `europe-west3`, …).
    Vertex,
}

impl BackendKind {
    pub fn label(self) -> &'static str {
        match self {
            BackendKind::AisChat => "AIS.chat (Anmeldung)",
            BackendKind::OpenAi => "OpenAI-kompatibel",
            BackendKind::Anthropic => "Anthropic",
            BackendKind::ClaudeCli => "Claude-Abo (lokale CLI)",
            BackendKind::Vertex => "Google Vertex AI",
        }
    }
    pub fn default_base_url(self) -> &'static str {
        match self {
            BackendKind::AisChat => "https://app.ais-chat.schule",
            BackendKind::OpenAi => "https://api.openai.com/v1",
            BackendKind::Anthropic => "https://api.anthropic.com",
            // For the CLI the "address" is the program to run.
            BackendKind::ClaudeCli => "claude",
            // For Vertex the "address" is the region.
            BackendKind::Vertex => "global",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "ais_chat" | "aischat" | "ais" => Some(BackendKind::AisChat),
            "openai" | "open_ai" => Some(BackendKind::OpenAi),
            "anthropic" => Some(BackendKind::Anthropic),
            "claude_cli" | "claude-cli" | "claude" => Some(BackendKind::ClaudeCli),
            "vertex" | "vertex_ai" | "google_vertex" => Some(BackendKind::Vertex),
            _ => None,
        }
    }
}

/// A configured backend. Secrets (session cookie, API key) are never stored here; they live in
/// the OS keychain under the backend id.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BackendConfig {
    pub id: String,
    pub name: String,
    pub kind: BackendKind,
    pub base_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_model: Option<String>,
    /// Send project instructions and memory notes to this backend. Off by default for AIS.chat,
    /// which builds its own system prompt in a school context.
    #[serde(default = "yes")]
    pub send_context: bool,
}

fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ModelInfo {
    /// What the backend expects in a request.
    pub id: String,
    /// What a person reads.
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default)]
    pub vision: bool,
    /// How many input tokens the model accepts, when the backend says so.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub context_window: Option<u64>,
    /// Who makes the model (AIS.chat `vendor`: openai, anthropic, google, mistral, …), #99.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub vendor: Option<String>,
    /// The model thinks before it answers (AIS.chat `reasoning`), #99.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub reasoning: bool,
    /// Token points per answer relative to the default model (AIS.chat, #99): 1.0 costs the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_factor: Option<f64>,
    /// An image model that takes a style ([`IMAGE_STYLES`], #129). For image models `vision`
    /// says whether it takes input images (a photo or sketch to work from).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub image_styles: bool,
}

impl ModelInfo {
    /// The maker as people know it („OpenAI“, „Anthropic“, …); unknown vendors as they come.
    pub fn vendor_label(&self) -> Option<String> {
        let v = self.vendor.as_deref()?.trim();
        let known = match v.to_ascii_lowercase().as_str() {
            "openai" => "OpenAI",
            "anthropic" => "Anthropic",
            "google" => "Google",
            "meta" => "Meta",
            "mistral" => "Mistral",
            "alibabacloud" => "Alibaba Cloud",
            "microsoft" => "Microsoft",
            "baai" => "BAAI",
            "bfl" => "Black Forest Labs",
            "" => return None,
            _ => return Some(v.to_string()),
        };
        Some(known.to_string())
    }

    /// What the model picker shows next to the name: maker and thinking mode (#99).
    pub fn details(&self) -> String {
        let mut parts: Vec<String> = self.vendor_label().into_iter().collect();
        if self.reasoning {
            parts.push("Denkmodus".into());
        }
        if let Some(f) = self.cost_factor.filter(|f| f.is_finite() && *f > 0.0) {
            parts.push(format!("{}× Punkte", format!("{f:.1}").trim_end_matches(".0").replace('.', ",")));
        }
        parts.join(" · ")
    }
}

/// Assumed context window when neither the service nor the model name tells (most current models
/// take at least this much).
pub const ASSUMED_CONTEXT_WINDOW: u64 = 128_000;

/// The usual context window of well-known model families, by the model id (lower case match).
pub fn known_context_window(model_id: &str) -> Option<u64> {
    let id = model_id.to_ascii_lowercase();
    let table: [(&str, u64); 12] = [
        ("claude", 200_000),
        ("gemini", 1_000_000),
        ("gpt-4.1", 1_000_000),
        ("gpt-5", 400_000),
        ("gpt-4o", 128_000),
        ("o3", 200_000),
        ("o4", 200_000),
        ("mistral-large", 128_000),
        ("llama-3", 128_000),
        ("llama3", 128_000),
        ("qwen", 32_000),
        ("deepseek", 128_000),
    ];
    table.iter().find(|(k, _)| id.contains(k)).map(|(_, w)| *w)
}

/// The model answers through Anthropic's Messages API: Claude (API), or Claude on Vertex AI.
/// Such models take documents with citations, thinking effort and are billed per token.
pub fn speaks_anthropic(kind: BackendKind, model: &str) -> bool {
    kind == BackendKind::Anthropic || (kind == BackendKind::Vertex && model.starts_with("claude-"))
}

impl Capabilities {
    /// What one model of the backend can do: on Vertex AI only Claude searches the web itself.
    pub fn for_model(mut self, kind: BackendKind, model: &str) -> Self {
        if kind == BackendKind::Vertex && !model.starts_with("claude-") {
            self.web = WebAccess::new(WebSearch::Off, WebRead::AppReader);
        }
        self
    }
}

/// The result of trying one model of a backend that finds its usable models itself (Vertex).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelCheck {
    pub id: String,
    pub name: String,
    /// The test call worked: the model goes into the model menu.
    pub usable: bool,
    /// Why it is not usable ("Im Projekt nicht freigeschaltet", …).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct AccountInfo {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// When the session ends, for cookie sessions.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
    /// Tools and features the backend runs on its own servers (AIS.chat), and whether they are on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub server_tools: Vec<ServerTool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerTool {
    pub id: String,
    pub label: String,
    pub enabled: bool,
}

/// How much of a backend's allowance is used (AIS.chat token points; with `cents` the monthly
/// budget of an AIS.chat API key in euro cents, #127).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Quota {
    pub used: f64,
    pub max: f64,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub cents: bool,
    /// Only the share is known: `used` and `max` are percent (AIS.chat's token volume since its
    /// #1789, which no longer sends the points themselves).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub percent: bool,
}

impl Quota {
    /// Share still available, 0..=1.
    pub fn left(&self) -> f64 {
        if self.max <= 0.0 { 0.0 } else { (1.0 - self.used / self.max).clamp(0.0, 1.0) }
    }
}

/// A conversation that exists on the server (AIS.chat history).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RemoteConversation {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub updated_at: Option<String>,
    /// The assistant, character or learning scenario it was held with (name may be empty).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<Persona>,
    #[serde(default, skip_serializing_if = "ConversationKind::is_chat")]
    pub kind: ConversationKind,
}

/// What a backend can do beyond plain chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Capabilities {
    pub remote_history: bool,
    pub uploads: bool,
    pub system_prompt: bool,
    pub vision: bool,
    /// The backend runs tools the client defines (tool calling).
    pub tools: bool,
    /// The backend calls tools through an MCP server the app provides (the Claude CLI).
    #[serde(default)]
    pub tools_via_mcp: bool,
    /// How the backend reaches the web (#122).
    #[serde(default)]
    pub web: WebAccess,
}

/// Who searches the web for a backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebSearch {
    /// No search.
    #[default]
    Off,
    /// A tool on the service's servers, asked for per request (Claude (API), Claude on Vertex AI).
    ServerTool,
    /// The service's own switch on the assistant or chat (AIS.chat `isWebSearchEnabled`), not per request.
    ServerSwitch,
    /// The Claude CLI's own `WebSearch` tool, switched on per request.
    CliTool,
}

/// Who reads web pages for a backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WebRead {
    /// Nobody, or the service as part of its search (AIS.chat).
    #[default]
    Off,
    /// A tool on the service's servers (Claude's `web_fetch`).
    ServerTool,
    /// The app's own reader `web_fetch`: as a tool call, or over the MCP bridge (Claude CLI). It
    /// refuses private addresses, marks the page as untrusted data and logs the call.
    AppReader,
}

/// The web strategy of a backend (#122): who searches and who reads pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct WebAccess {
    #[serde(default)]
    pub search: WebSearch,
    #[serde(default)]
    pub read: WebRead,
}

impl WebAccess {
    pub const fn new(search: WebSearch, read: WebRead) -> Self {
        Self { search, read }
    }

    /// The request's `web` flag switches the search on (see [`ChatRequest::web`]).
    pub fn search_per_request(&self) -> bool {
        matches!(self.search, WebSearch::ServerTool | WebSearch::CliTool)
    }

    /// The service searches by itself, without a search engine set up in the app.
    pub fn own_search(&self) -> bool {
        self.search != WebSearch::Off
    }

    /// Anything reaches the web: a search, or a reader (the app's reader needs tools).
    pub fn reaches_web(&self, tools: bool) -> bool {
        self.own_search() || self.read == WebRead::ServerTool || (self.read == WebRead::AppReader && tools)
    }
}

/// Everything a backend needs to answer the next turn.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatRequest {
    pub conversation_id: String,
    pub model: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub system: Option<String>,
    pub messages: Vec<Message>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<ToolSpec>,
    /// For backends that call tools through MCP themselves (the Claude CLI): where the app's
    /// tool bridge listens and the token for this answer.
    #[serde(skip)]
    pub tool_bridge: Option<ToolBridge>,
    /// The assistant, character or learning scenario to answer as (AIS.chat).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<Persona>,
    /// Let the backend search and read the web itself (see [`WebAccess::search_per_request`]).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub web: bool,
    /// How much to think (see [`Sources::effort`]); backends without such a switch ignore it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolBridge {
    pub url: String,
    pub token: String,
}

/// A prompt for an image model.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ImageRequest {
    pub prompt: String,
    pub model: String,
    /// `quadratic`, `landscape` or `portrait` (AIS.chat's presets).
    pub aspect_ratio: String,
    /// The server's image chat to continue, if there is one already.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    /// Uploaded input images to work from (#129): the backend's file ids.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub input_file_ids: Vec<String>,
    /// A key of [`IMAGE_STYLES`] (#129); `None` for no style.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
}

/// A generated image.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct ImageResult {
    #[serde(skip)]
    pub bytes: Vec<u8>,
    pub mime: String,
    /// The server's image chat it belongs to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message_id: Option<String>,
}

/// Thinking depths a chat can choose (#30): id and label.
pub const EFFORTS: [(&str, &str); 4] = [("low", "Wenig"), ("medium", "Mittel"), ("high", "Gründlich"), ("max", "Sehr gründlich")];

/// Answer styles a chat can choose (#31): id and label. Without one, answers are normal.
pub const STYLES: [(&str, &str); 4] = [("concise", "Knapp"), ("explanatory", "Erklärend"), ("formal", "Formell"), ("custom", "Eigener Stil")];

/// Longest example text for a custom style.
pub const MAX_STYLE_SAMPLE: usize = 4000;

impl Sources {
    /// The instruction for the chosen answer style, or `None` for normal answers.
    pub fn style_instruction(&self) -> Option<String> {
        Some(match self.style.as_deref()? {
            "concise" => "Antwortstil: knapp. Kurze Sätze, nur das Wichtigste, keine Einleitung und keine Zusammenfassung am Ende.".to_string(),
            "explanatory" => {
                "Antwortstil: erklärend. Schritt für Schritt, mit Beispielen und dem Warum, so dass auch Einsteigerinnen und Einsteiger folgen können."
                    .to_string()
            }
            "formal" => "Antwortstil: formell. Sachlich und höflich, in vollständigen Sätzen, ohne Umgangssprache; Personen mit „Sie“ ansprechen.".to_string(),
            "custom" => {
                let sample = self.style_sample.as_deref().map(str::trim).filter(|s| !s.is_empty())?;
                let sample: String = sample.chars().take(MAX_STYLE_SAMPLE).collect();
                format!(
                    "Antwortstil: wie im folgenden Beispieltext (Ton, Satzlänge, Wortwahl, Aufbau). Übernimm nur den Stil, nicht den Inhalt.\n<beispiel>\n{sample}\n</beispiel>"
                )
            }
            _ => return None,
        })
    }
}

/// The aspect ratios AIS.chat offers for images.
pub const ASPECT_RATIOS: [(&str, &str); 3] = [("quadratic", "Quadratisch"), ("landscape", "Querformat"), ("portrait", "Hochformat")];

/// The image styles AIS.chat offers (#129): key, label and the prompt AIS.chat adds
/// (`image-style-provider.tsx`, labels from `messages/de.json`). No style is `None`.
pub const IMAGE_STYLES: [(&str, &str, &str); 2] = [
    ("photorealistic", "Fotorealistisch", "Create a photorealistic image with natural lighting and realistic textures"),
    ("cartoon", "Cartoon", "Create a cartoon-style image with vibrant colors and stylized features"),
];

/// How many input images AIS.chat takes for one image (`IMAGE_GENERATION_INPUT_LIMIT`).
pub const IMAGE_INPUT_LIMIT: usize = 4;

/// One piece of a streamed answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StreamEvent {
    /// Server-assigned id of the answer (AIS.chat), so later edits refer to the same message.
    MessageId {
        id: String,
    },
    Delta {
        text: String,
    },
    /// A piece of the model's thinking (summarised), shown folded above the answer.
    Thinking {
        text: String,
    },
    /// The full list of activity steps so far (replaces the previous list).
    Activity {
        steps: Vec<ActivityStep>,
    },
    Usage {
        usage: Usage,
    },
    /// The model wants this tool called (arguments complete).
    ToolCall {
        call: ToolCall,
    },
    /// Passages that back the text just streamed (#39).
    Citations {
        citations: Vec<Citation>,
    },
    Done,
}

/// The first line of a user message, shortened, as a conversation title.
pub fn title_from(text: &str) -> String {
    let line = text.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("Neuer Chat");
    let mut title: String = line.chars().take(60).collect();
    // A placeholder such as "[Geburtsdatum 1]" (#55) is never cut in half.
    if title.rfind('[') > title.rfind(']')
        && let Some(close) = line.chars().skip(60).take(24).position(|c| c == ']')
    {
        title = line.chars().take(61 + close).collect();
    }
    if line.chars().count() > title.chars().count() {
        title.push('…');
    }
    title
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #99: maker and thinking mode next to the model's name.
    #[test]
    fn model_details_name_maker_and_thinking() {
        let m = |vendor: Option<&str>, reasoning| ModelInfo { vendor: vendor.map(str::to_string), reasoning, ..Default::default() };
        assert_eq!(m(Some("anthropic"), true).details(), "Anthropic · Denkmodus");
        assert_eq!(m(Some("alibabacloud"), false).details(), "Alibaba Cloud");
        assert_eq!(m(Some("neu-ki"), false).details(), "neu-ki");
        assert_eq!(m(None, true).details(), "Denkmodus");
        assert_eq!(m(Some("  "), false).details(), "");
        let costly = ModelInfo { vendor: Some("openai".into()), cost_factor: Some(2.5), ..Default::default() };
        assert_eq!(costly.details(), "OpenAI · 2,5× Punkte");
        assert_eq!(ModelInfo { cost_factor: Some(1.0), ..Default::default() }.details(), "1× Punkte");
    }

    #[test]
    fn title_is_first_nonempty_line_capped() {
        assert_eq!(title_from("\n  Hallo Welt \nmehr"), "Hallo Welt");
        let t = title_from("Schreib eine Zeugnisbemerkung für [S1] [N1] (geb. [Geburtsdatum 1]): mehr Text");
        assert!(t.ends_with("[Geburtsdatum 1]…"), "{t}");
        assert_eq!(title_from(""), "Neuer Chat");
        let long = "ä".repeat(80);
        assert_eq!(title_from(&long).chars().count(), 61);
    }

    #[test]
    fn stream_event_json_shape() {
        let e = StreamEvent::Delta { text: "x".into() };
        assert_eq!(serde_json::to_string(&e).unwrap(), r#"{"type":"delta","text":"x"}"#);
    }
}
