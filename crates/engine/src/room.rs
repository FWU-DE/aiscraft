//! Room left in the model's context for tool results (#143).
//!
//! A web page or a file can be far larger than a small local model takes (Ollama and LM Studio
//! often run with 4–8k tokens). A tool result therefore gets at most what is left of the selected
//! model's context window after the request so far and a reserve for the answer, never less than
//! a floor (the model has to see something) and never more than the old fixed cap.

use aiscraft_core::{BackendKind, ChatRequest};

use crate::Ctx;

/// Characters per token, counted conservatively: German text, code and JSON take more tokens per
/// character than English prose.
pub(crate) const CHARS_PER_TOKEN: usize = 3;
/// The most one tool result may take, however large the context.
pub(crate) const MAX_RESULT_CHARS: usize = 100_000;
/// The least one tool result gets, even when the context is already full.
pub(crate) const MIN_RESULT_CHARS: usize = 1_000;
/// Context window assumed for a local server (Ollama, LM Studio, …) that does not report one:
/// they run with a small window unless set up otherwise.
pub(crate) const LOCAL_WINDOW: u64 = 8_192;
/// What an image in the request is counted as, in characters.
const IMAGE_CHARS: usize = 1_500 * CHARS_PER_TOKEN;

/// The context window of a model, in tokens: as the service reports it; for a local server that
/// does not, [`LOCAL_WINDOW`]; else the usual size of the model family; else an assumption.
pub(crate) fn window(c: &Ctx, backend_id: &str, model_id: &str) -> u64 {
    let s = c.state();
    let backend = s.backend(backend_id);
    let reported = backend.and_then(|b| b.models.iter().find(|m| m.id == model_id)).and_then(|m| m.context_window).filter(|w| *w > 0);
    if let Some(w) = reported {
        return w;
    }
    if backend.is_some_and(|b| b.config.kind == BackendKind::OpenAi && is_local(&b.config.base_url)) {
        return LOCAL_WINDOW;
    }
    aiscraft_core::known_context_window(model_id).unwrap_or(aiscraft_core::ASSUMED_CONTEXT_WINDOW)
}

/// A server on this computer or in the local network.
pub(crate) fn is_local(base_url: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(base_url) else { return false };
    let Some(host) = u.host_str() else { return false };
    let host = host.trim_start_matches('[').trim_end_matches(']').to_ascii_lowercase();
    match host.parse::<std::net::IpAddr>() {
        Ok(std::net::IpAddr::V4(ip)) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        Ok(std::net::IpAddr::V6(ip)) => ip.is_loopback() || ip.segments().first().is_some_and(|s| (s & 0xfe00) == 0xfc00 || (s & 0xffc0) == 0xfe80),
        Err(_) => {
            aiscraft_core::is_loopback_host(&host) || host.ends_with(".local") || host.ends_with(".lan") || host.ends_with(".internal") || !host.contains('.')
        }
    }
}

/// Tokens kept free for the answer.
pub(crate) fn reserve(window: u64) -> u64 {
    (window / 4).clamp(512, 8_192)
}

/// Characters of a request as the model counts them: system prompt, tools, messages, attached
/// text and tool calls (images at a fixed size, their bytes are not text).
pub(crate) fn request_chars(req: &ChatRequest) -> usize {
    let tools: usize = req.tools.iter().map(|t| t.name.chars().count() + t.description.chars().count() + t.input_schema.to_string().chars().count()).sum();
    let messages: usize = req.messages.iter().map(message_chars).sum();
    req.system.as_deref().map_or(0, |s| s.chars().count()) + tools + messages
}

/// Characters of one message (see [`request_chars`]).
pub(crate) fn message_chars(m: &aiscraft_core::Message) -> usize {
    let attached: usize = m
        .attachments
        .iter()
        .map(|a| match (&a.text, &a.data_base64) {
            (Some(t), _) => t.chars().count(),
            (None, Some(_)) => IMAGE_CHARS,
            (None, None) => a.name.chars().count(),
        })
        .sum();
    let calls: usize = m.tool_calls.iter().map(|t| t.name.chars().count() + t.arguments.to_string().chars().count()).sum();
    m.content.chars().count() + attached + calls
}

/// Characters each of `results` tool results may take, when the request so far has `used`
/// characters and the model takes `window` tokens.
pub(crate) fn per_result(window: u64, used: usize, results: usize) -> usize {
    let tokens = usize::try_from(window.saturating_sub(reserve(window))).unwrap_or(usize::MAX);
    let room = tokens.saturating_mul(CHARS_PER_TOKEN).saturating_sub(used);
    (room / results.max(1)).clamp(MIN_RESULT_CHARS, MAX_RESULT_CHARS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_has_a_floor_and_a_ceiling() {
        // A large model: the old cap.
        assert_eq!(per_result(200_000, 10_000, 1), MAX_RESULT_CHARS);
        // 8k tokens minus 2k reserve, at 3 characters per token, minus what is already used.
        assert_eq!(per_result(8_192, 0, 1), (8_192 - 2_048) * 3);
        assert_eq!(per_result(8_192, 6_000, 2), ((8_192 - 2_048) * 3 - 6_000) / 2);
        // A full context: the floor.
        assert_eq!(per_result(4_096, 1_000_000, 1), MIN_RESULT_CHARS);
        assert_eq!(per_result(0, 0, 0), MIN_RESULT_CHARS);
    }

    #[test]
    fn local_servers_are_recognised() {
        for u in [
            "http://localhost:11434/v1",
            "http://127.0.0.1:1234/v1",
            "http://192.168.1.20:11434/v1",
            "http://[::1]:8080/v1",
            "http://ollama:11434/v1",
            "http://pc.local/v1",
        ] {
            assert!(is_local(u), "{u}");
        }
        for u in ["https://api.openai.com/v1", "https://openrouter.ai/api/v1", "kein url", ""] {
            assert!(!is_local(u), "{u}");
        }
    }
}
