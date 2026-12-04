//! Room left in the model's context for tool results (#143).
//!
//! A web page or a file can be far larger than a small local model takes (Ollama and LM Studio
//! often run with 4–8k tokens). A tool result therefore gets at most what is left of the selected
//! model's context window after the request so far and a reserve for the answer, never less than
//! a floor (the model has to see something) and never more than the old fixed cap.

use aiscraft_core::{BackendKind, ChatRequest, ToolSpec};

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

/// Characters of a tool list as the model counts them.
pub(crate) fn tools_chars(tools: &[ToolSpec]) -> usize {
    tools.iter().map(|t| t.name.chars().count() + t.description.chars().count() + t.input_schema.to_string().chars().count()).sum()
}

/// The share of the context a cut tool list may take: half of what is left after the
/// reserve for the answer, so the request and tool results keep their room (#167).
pub(crate) fn tools_budget(window: u64) -> usize {
    room_chars(window) / 2
}

/// Characters the request may take before the reserve for the reply.
fn room_chars(window: u64) -> usize {
    let tokens = usize::try_from(window.saturating_sub(reserve(window))).unwrap_or(usize::MAX);
    tokens.saturating_mul(CHARS_PER_TOKEN)
}

/// Most characters of a tool's description in a short list.
const SHORT_DESCRIPTION: usize = 120;

/// A smaller tool list for a small context (#167; LobeHub and LibreChat load tools only when
/// needed). The built-in list alone is about 15 000 characters, more than a 4k model takes.
/// The tools whose words the request uses most are kept whole as long as they fit, then with
/// the description cut to its first sentence and without the descriptions inside the
/// parameters; the tools the request does not use only that short, in the list's order, as long
/// as the budget lasts. A large context keeps the whole list unchanged.
pub(crate) fn fit_tools(tools: &mut Vec<ToolSpec>, window: u64, request: &str) {
    // A list that leaves a sixth of the room for the conversation goes as it is (the built-in
    // list does so from 8k tokens on); a longer one is cut to half the room.
    let chars = tools_chars(tools);
    if chars.saturating_mul(6) <= room_chars(window).saturating_mul(5) {
        return;
    }
    let budget = tools_budget(window);
    // Words of the request, cut to their first five letters so „Seiten“ finds „Webseite“.
    let words: Vec<String> =
        request.split(|c: char| !c.is_alphanumeric()).filter(|w| w.chars().count() >= 4).map(|w| w.to_lowercase().chars().take(5).collect()).collect();
    let score = |t: &ToolSpec| {
        let hay = format!("{} {}", t.name.replace('_', " "), t.description).to_lowercase();
        words.iter().filter(|w| hay.contains(w.as_str())).count()
    };
    let scores: Vec<usize> = tools.iter().map(score).collect();
    // The tools the request needs most come first and stay whole while they fit, then short;
    // the ones it does not need are short from the start. In the list's order otherwise.
    let mut order: Vec<(usize, usize)> = scores.iter().copied().enumerate().collect();
    order.sort_by_key(|b| std::cmp::Reverse(b.1));
    let mut chosen: Vec<Option<ToolSpec>> = vec![None; tools.len()];
    let mut used = 0usize;
    for (i, score) in order {
        let Some(t) = tools.get(i) else { continue };
        let mut short = t.clone();
        shorten(&mut short);
        let candidates = if score > 0 { vec![t.clone(), short] } else { vec![short] };
        for cand in candidates {
            let size = tools_chars(std::slice::from_ref(&cand));
            if used + size <= budget {
                used += size;
                if let Some(slot) = chosen.get_mut(i) {
                    *slot = Some(cand);
                }
                break;
            }
        }
    }
    *tools = chosen.into_iter().flatten().collect();
}

fn shorten(t: &mut ToolSpec) {
    t.description = short_description(&t.description);
    strip_descriptions(&mut t.input_schema, 0);
}

fn short_description(d: &str) -> String {
    let first = d.split_inclusive(['.', '!', '?']).next().unwrap_or(d).trim();
    let mut out: String = first.chars().take(SHORT_DESCRIPTION).collect();
    if first.chars().count() > SHORT_DESCRIPTION {
        out.push('…');
    }
    out
}

fn strip_descriptions(v: &mut serde_json::Value, depth: usize) {
    if depth > 16 {
        return;
    }
    match v {
        serde_json::Value::Object(o) => {
            if depth > 0 {
                o.remove("description");
            }
            o.remove("examples");
            for x in o.values_mut() {
                strip_descriptions(x, depth + 1);
            }
        }
        serde_json::Value::Array(a) => {
            for x in a.iter_mut() {
                strip_descriptions(x, depth + 1);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #167: a 4k model gets a list that leaves room; the tools the request names come first;
    /// a large model keeps the whole list.
    #[test]
    fn small_contexts_get_a_short_tool_list() {
        let tool = |name: &str, desc: &str| ToolSpec {
            name: name.into(),
            description: format!("{desc}. {}", "Weitere Erklärung. ".repeat(40)),
            input_schema: serde_json::json!({"type": "object", "properties": {"x": {"type": "string", "description": "lang ".repeat(60)}}}),
        };
        let all: Vec<ToolSpec> = (0..60)
            .map(|i| tool(&format!("werkzeug_{i}"), "Macht etwas"))
            .chain([tool("kalender_eintragen", "Trägt einen Termin in den Kalender ein")])
            .collect();
        let mut big = all.clone();
        fit_tools(&mut big, 200_000, "Trag den Termin in den Kalender ein");
        assert_eq!(big, all, "a large context keeps everything");
        let mut small = all.clone();
        fit_tools(&mut small, 4_096, "Trag den Termin in den Kalender ein");
        assert!(tools_chars(&small) <= tools_budget(4_096), "{} > {}", tools_chars(&small), tools_budget(4_096));
        assert!(small.iter().any(|t| t.name == "kalender_eintragen"), "the tool the request needs is kept");
        assert!(small.len() < all.len());
        let others: Vec<&ToolSpec> = small.iter().filter(|t| t.name != "kalender_eintragen").collect();
        assert!(!others.is_empty());
        assert!(others.iter().all(|t| t.description.chars().count() <= SHORT_DESCRIPTION + 1));
        assert!(others.iter().all(|t| !t.input_schema.to_string().contains("lang lang")));
        // When the needed tools alone are too much, they get short too.
        let mut tiny = all.clone();
        fit_tools(&mut tiny, 1_024, "Trag den Termin in den Kalender ein");
        assert!(tools_chars(&tiny) <= tools_budget(1_024));
        assert!(tiny.iter().all(|t| t.description.chars().count() <= SHORT_DESCRIPTION + 1));
        // Shortening alone can be enough: then every tool stays.
        let few: Vec<ToolSpec> = all.iter().take(3).cloned().collect();
        let mut short = few.clone();
        fit_tools(&mut short, 4_096, "");
        assert_eq!(short.len(), 3);
        // The tool the request needs keeps its whole description while the others make room.
        let mut some: Vec<ToolSpec> = all.iter().take(4).cloned().collect();
        some.push(all.last().cloned().unwrap());
        fit_tools(&mut some, 4_096, "Trag den Termin in den Kalender ein");
        assert_eq!(some.len(), 5);
        assert!(some.last().unwrap().description.contains("Weitere Erklärung. Weitere"), "{:?}", some.last());
    }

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
