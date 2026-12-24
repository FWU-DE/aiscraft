//! Chat backends (layer 1). Every backend streams [`StreamEvent`]s for a [`ChatRequest`]; the
//! engine never knows which wire protocol is behind it.

mod agui;
mod aischat;
mod anthropic;
mod browser_host;
pub mod browser_login;
mod claude_cli;
pub mod download;
pub mod http;
pub mod oauth;
mod openai;
pub mod picture;
pub mod programs;
mod refused;
mod sse;
pub mod vertex;
#[cfg(any(test, feature = "test-support"))]
pub mod vertex_fake;
pub mod web;

use std::sync::Arc;

use aiscraft_core::{
    AccountInfo, BackendConfig, BackendKind, Capabilities, ChatRequest, Error, ImageRequest, ImageResult, ModelCheck, ModelInfo, PersonaInfo,
    RemoteConversation, Result, StreamEvent,
};
use futures::future::BoxFuture;
use futures::stream::BoxStream;

pub use agui::AGENT_MODEL as AGUI_MODEL;
pub use aischat::{SESSION_COOKIE, normalize_session_cookie};
pub use anthropic::DEFAULT_MODEL as ANTHROPIC_DEFAULT_MODEL;
pub use refused::refused;

pub type EventStream = BoxStream<'static, Result<StreamEvent>>;

/// Upper bound for one tool call's streamed arguments.
pub(crate) const MAX_TOOL_ARGS: usize = 2 * 1024 * 1024;

/// A finished tool call. Arguments that are not a JSON object become `{"_invalid_json": raw}`, so
/// the engine can answer the model with an error instead of running anything.
pub(crate) fn tool_call(id: String, name: String, raw: &str) -> aiscraft_core::ToolCall {
    let raw = if raw.trim().is_empty() { "{}" } else { raw };
    let arguments = match serde_json::from_str::<serde_json::Value>(raw) {
        Ok(v) if v.is_object() => v,
        _ => serde_json::json!({ "_invalid_json": raw.chars().take(2000).collect::<String>() }),
    };
    let id = if id.is_empty() { format!("call_{}", name) } else { id };
    aiscraft_core::ToolCall { id, name, arguments, outcome: None }
}

/// Called when a backend's secret changes on its own (AIS.chat renews the session cookie).
pub type SecretSink = Arc<dyn Fn(&str, String) + Send + Sync>;

pub trait Backend: Send + Sync {
    fn config(&self) -> &BackendConfig;
    fn capabilities(&self) -> Capabilities;
    /// Who is signed in, or an `Auth` error.
    fn check(&self) -> BoxFuture<'_, Result<AccountInfo>>;
    /// Ids of server functions found so far (AIS.chat), to keep across restarts.
    fn known_actions(&self) -> std::collections::BTreeMap<String, String> {
        std::collections::BTreeMap::new()
    }
    /// Ids remembered from an earlier run. A stale one is found again on its first use.
    fn seed_actions(&self, _ids: std::collections::BTreeMap<String, String>) {}
    fn models(&self) -> BoxFuture<'_, Result<Vec<ModelInfo>>>;
    /// Every model tried and whether it worked (Vertex finds its usable models by trying them).
    fn model_checks(&self) -> Vec<ModelCheck> {
        Vec::new()
    }
    /// Checks remembered from an earlier run; an empty list forgets them (a new key).
    fn seed_model_checks(&self, _checks: Vec<ModelCheck>) {}
    /// Try every model again.
    fn discover_models(&self) -> BoxFuture<'_, Result<Vec<ModelCheck>>> {
        Box::pin(async { Err(Error::unsupported("Dieser Dienst prüft seine Modelle nicht einzeln")) })
    }
    fn chat(&self, req: ChatRequest) -> BoxFuture<'_, Result<EventStream>>;
    /// Upload a file the server keeps; returns its id for [`aiscraft_core::Attachment::remote_id`].
    fn upload(&self, _name: String, _mime: String, _bytes: Vec<u8>) -> BoxFuture<'_, Result<String>> {
        Box::pin(async { Err(Error::unsupported("Dieses Backend nimmt keine Dateien an")) })
    }
    fn remote_conversations(&self) -> BoxFuture<'_, Result<Vec<RemoteConversation>>> {
        Box::pin(async { Err(Error::unsupported("Dieses Backend hat keinen Verlauf auf dem Server")) })
    }
    /// The allowance used so far, for backends with one (AIS.chat token points).
    fn quota(&self) -> BoxFuture<'_, Result<Option<aiscraft_core::Quota>>> {
        Box::pin(async { Ok(None) })
    }
    /// Voices and the person's speech settings (#232, AIS.chat); none where the service reads
    /// nothing aloud.
    fn speech(&self) -> BoxFuture<'_, Result<Option<aiscraft_core::SpeechInfo>>> {
        Box::pin(async { Ok(None) })
    }
    /// The messages of a server-side conversation, oldest first: `(id, role, content)`.
    fn remote_messages(&self, _id: String) -> BoxFuture<'_, Result<Vec<(String, aiscraft_core::Role, String)>>> {
        Box::pin(async { Err(Error::unsupported("Dieses Backend hat keinen Verlauf auf dem Server")) })
    }
    /// Assistants, characters and learning scenarios the person may chat with (own and shared).
    fn personas(&self) -> BoxFuture<'_, Result<Vec<PersonaInfo>>> {
        Box::pin(async { Err(Error::unsupported("Dieses Backend kennt keine Assistenten, Dialogpartner oder Lernszenarien")) })
    }
    /// Mark or unmark an assistant, character or learning scenario as a favourite.
    fn set_favorite(&self, _kind: aiscraft_core::PersonaKind, _id: String, _favorite: bool) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { Err(Error::unsupported("Dieses Backend kennt keine Favoriten")) })
    }
    /// Delete a conversation in the service's own history (#77; AIS.chat
    /// `deleteConversationAction`). Only on the owner's explicit yes, one chat at a time.
    fn delete_conversation(&self, _id: String) -> BoxFuture<'_, Result<()>> {
        Box::pin(async { Err(Error::unsupported("Dieser Dienst hat keinen eigenen Verlauf zum Löschen")) })
    }
    /// Models that draw images instead of writing text.
    fn image_models(&self) -> BoxFuture<'_, Result<Vec<ModelInfo>>> {
        Box::pin(async { Ok(Vec::new()) })
    }
    fn generate_image(&self, _req: ImageRequest) -> BoxFuture<'_, Result<ImageResult>> {
        Box::pin(async { Err(Error::unsupported("Dieses Backend erzeugt keine Bilder")) })
    }
    /// Let the server read a web page a message refers to. `Ok(false)`: not checked (the backend
    /// cannot), `Ok(true)`: the server read it, `Err`: it cannot.
    fn check_link(&self, _url: String) -> BoxFuture<'_, Result<bool>> {
        Box::pin(async { Ok(false) })
    }
    /// The conversation in the backend's own web app, if it has one.
    fn web_url(&self, _conversation_id: &str) -> Option<String> {
        None
    }
}

/// Build a backend from its config and secret. An unencrypted address on another computer is an
/// error (#315); [`refused`] stands in for an entry that already has one.
pub fn build(config: BackendConfig, secret: Option<String>, on_secret: SecretSink) -> Result<Arc<dyn Backend>> {
    oauth::require_encrypted(&config.base_url)?;
    let base = config.base_url.trim().trim_end_matches('/').to_string();
    if config.kind == BackendKind::Vertex {
        // The "address" is a region (or a full address for tests).
        return Ok(Arc::new(vertex::Vertex::new(config, secret)?));
    }
    if config.kind == BackendKind::ClaudeCli {
        return Ok(Arc::new(claude_cli::ClaudeCli::new(config, base)?));
    }
    if !(base.starts_with("https://") || base.starts_with("http://")) {
        return Err(Error::invalid(format!("Adresse muss mit https:// beginnen: {base}")));
    }
    Ok(match config.kind {
        BackendKind::AisChat => Arc::new(aischat::AisChat::new(config, base, secret, on_secret)?),
        BackendKind::OpenAi => Arc::new(openai::OpenAi::new(config, base, secret)?),
        BackendKind::Anthropic => Arc::new(anthropic::Anthropic::new(config, base, secret)?),
        BackendKind::ClaudeCli => Arc::new(claude_cli::ClaudeCli::new(config, base)?),
        BackendKind::Vertex => Arc::new(vertex::Vertex::new(config, secret)?),
        BackendKind::AgUi => Arc::new(agui::AgUi::new(config, base, secret)?),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiscraft_core::{WebAccess, WebRead, WebSearch};

    /// Every backend names its web strategy (#122): who searches, who reads pages.
    #[test]
    fn each_backend_names_its_web_strategy() {
        let web = |kind: BackendKind, base: &str, model: &str| {
            let cfg = BackendConfig { id: "b".into(), name: "B".into(), kind, base_url: base.into(), default_model: None, send_context: true };
            let b = build(cfg, Some("k".into()), Arc::new(|_, _| {})).unwrap();
            b.capabilities().for_model(kind, model).web
        };
        let ais = web(BackendKind::AisChat, "https://ais.example", "m");
        assert_eq!(ais, WebAccess::new(WebSearch::ServerSwitch, WebRead::Off));
        assert!(ais.own_search() && !ais.search_per_request(), "AIS.chat: the server's switch, not the request");
        let api = web(BackendKind::Anthropic, "https://api.anthropic.com", "claude-opus-5-5");
        assert_eq!(api, WebAccess::new(WebSearch::ServerTool, WebRead::ServerTool));
        let cli = web(BackendKind::ClaudeCli, "claude", "claude-opus-5-5");
        assert_eq!(cli, WebAccess::new(WebSearch::CliTool, WebRead::AppReader));
        assert!(cli.search_per_request() && cli.reaches_web(false), "the CLI searches itself even without tools");
        let local = web(BackendKind::OpenAi, "http://localhost:11434/v1", "llama");
        assert_eq!(local, WebAccess::new(WebSearch::Off, WebRead::AppReader));
        assert!(!local.own_search() && local.reaches_web(true) && !local.reaches_web(false));
        assert_eq!(web(BackendKind::Vertex, "global", "claude-opus-5-5"), WebAccess::new(WebSearch::ServerTool, WebRead::ServerTool));
        assert_eq!(web(BackendKind::Vertex, "global", "google/gemini-2.5-flash"), WebAccess::new(WebSearch::Off, WebRead::AppReader));
    }
}
