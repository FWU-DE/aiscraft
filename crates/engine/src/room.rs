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
    let tools: usize = req.tools.iter().map(tool_chars).sum();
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

/// Characters an older tool result keeps (#229, as Nod v0.10.16): long chats resend every
/// earlier result with each request, and old web pages or files rarely matter again in full.
pub(crate) const OLD_RESULT_CHARS: usize = 2_000;
/// The latest turns of the person whose tool results go in full: the current one and the one
/// before (follow-up questions often refer to it).
pub(crate) const FULL_TURNS: usize = 2;

/// Shortens the tool results of a chat's older turns, for the request only (the chat keeps them
/// in full): those before the person's [`FULL_TURNS`]-last message keep [`OLD_RESULT_CHARS`]
/// characters and lose their pictures, with a note saying so. Messages of the person and answers
/// stay as they are. A result is cut the same way in every later request, so the start of the
/// request stays the same from turn to turn (prompt caching at the service). Returns the
/// characters left out.
pub(crate) fn trim_old_results(history: &mut [aiscraft_core::Message]) -> usize {
    use aiscraft_core::Role;
    let Some(from) = history.iter().enumerate().filter(|(_, m)| m.role == Role::User).map(|(i, _)| i).rev().nth(FULL_TURNS - 1) else { return 0 };
    let mut saved = 0;
    for m in history.iter_mut().take(from).filter(|m| m.role == Role::Tool) {
        let total = m.content.chars().count();
        let pictures = m.attachments.len();
        if total <= OLD_RESULT_CHARS && pictures == 0 {
            continue;
        }
        let mut kept: String = m.content.chars().take(OLD_RESULT_CHARS).collect();
        let left = total.saturating_sub(OLD_RESULT_CHARS);
        let mut note = Vec::new();
        if left > 0 {
            note.push(format!("{left} Zeichen"));
        }
        if pictures > 0 {
            note.push(if pictures == 1 { "1 Bild".to_string() } else { format!("{pictures} Bilder") });
        }
        kept.push_str(&format!("\n… (älteres Werkzeugergebnis gekürzt: {} weggelassen; bei Bedarf das Werkzeug erneut aufrufen)", note.join(" und ")));
        saved += left + m.attachments.iter().map(|a| a.text.as_ref().map_or(IMAGE_CHARS, |t| t.chars().count())).sum::<usize>();
        m.content = kept;
        m.attachments.clear();
    }
    saved
}

/// Characters each of `results` tool results may take, when the request so far has `used`
/// characters and the model takes `window` tokens.
pub(crate) fn per_result(window: u64, used: usize, results: usize) -> usize {
    let tokens = usize::try_from(window.saturating_sub(reserve(window))).unwrap_or(usize::MAX);
    let room = tokens.saturating_mul(CHARS_PER_TOKEN).saturating_sub(used);
    (room / results.max(1)).clamp(MIN_RESULT_CHARS, MAX_RESULT_CHARS)
}

/// Part of the context the tool list may take: a quarter, so a small model still has room for
/// the conversation, a tool result and the answer (#167).
const TOOLS_SHARE: u64 = 4;
/// How long a tool's description is at most when the list has to be short.
const SHORT_DESCRIPTION: usize = 160;
/// The note on tools that change something, kept in a short description.
const NEEDS_APPROVAL: &str = "(Braucht die Freigabe der Person.)";

/// Characters a tool takes in the request (see [`request_chars`]).
pub(crate) fn tool_chars(t: &aiscraft_core::ToolSpec) -> usize {
    t.name.chars().count() + t.description.chars().count() + t.input_schema.to_string().chars().count()
}

/// The tool list for a model with `window` tokens (#167). A large context gets it as it is. A
/// small one (4k–8k, as local models often run) would be full before the first tool result, so
/// the list shrinks step by step until it takes at most a quarter of the context:
/// 1. parameters lose their explanations (names, types, enums and required fields stay);
/// 2. tools that do not fit the person's request (`request`) get a one-sentence description;
///    the fitting ones keep theirs, with every instruction in it;
/// 3. the fitting tools come first, then the tools of the person's own connectors (`own`: they
///    set them up for a reason, and their names rarely repeat the request's words), then the
///    rest, each only as far as there is room (a tool too long goes with one sentence).
///
/// The order of the list stays.
pub(crate) fn fit_tools(tools: Vec<aiscraft_core::ToolSpec>, window: u64, request: &str, own: impl Fn(&str) -> bool) -> Vec<aiscraft_core::ToolSpec> {
    let budget = usize::try_from(window / TOOLS_SHARE).unwrap_or(usize::MAX).saturating_mul(CHARS_PER_TOKEN);
    let fits = |list: &[aiscraft_core::ToolSpec]| list.iter().map(tool_chars).sum::<usize>() <= budget;
    if fits(&tools) {
        return tools;
    }
    let bare: Vec<aiscraft_core::ToolSpec> = tools
        .into_iter()
        .map(|mut t| {
            strip_descriptions(&mut t.input_schema);
            t
        })
        .collect();
    if fits(&bare) {
        return bare;
    }
    let scores = relevance(&bare, &request_words(request));
    let scored: Vec<(aiscraft_core::ToolSpec, usize)> = bare.into_iter().zip(scores).collect();
    let mixed: Vec<aiscraft_core::ToolSpec> = scored.iter().map(|(t, r)| if *r > 0 { t.clone() } else { shorten(t.clone()) }).collect();
    if fits(&mixed) {
        return mixed;
    }
    let mut order: Vec<usize> = (0..scored.len()).collect();
    // Fitting tools first, then own connectors; among equals, the list's own order.
    order.sort_by_key(|i| {
        let (score, own) = scored.get(*i).map_or((0, false), |(t, r)| (*r, own(&t.name)));
        (std::cmp::Reverse(score), !own, *i)
    });
    let mut chosen: Vec<Option<aiscraft_core::ToolSpec>> = vec![None; scored.len()];
    let mut used = 0usize;
    for i in order {
        let (Some(full), Some(slot)) = (mixed.get(i), chosen.get_mut(i)) else { continue };
        for candidate in [full.clone(), shorten(full.clone())] {
            let n = tool_chars(&candidate);
            if used.saturating_add(n) <= budget {
                used += n;
                *slot = Some(candidate);
                break;
            }
        }
    }
    chosen.into_iter().flatten().collect()
}

/// A tool with its first sentence as description (and the approval note, when it had one) and
/// its parameters without their own descriptions.
fn shorten(mut t: aiscraft_core::ToolSpec) -> aiscraft_core::ToolSpec {
    let approval = t.description.contains(NEEDS_APPROVAL);
    let first = t.description.split_inclusive(". ").next().unwrap_or_default().trim();
    let mut d: String = first.chars().take(SHORT_DESCRIPTION).collect();
    if d.chars().count() < first.chars().count() {
        d.push('…');
    }
    if approval && !d.contains(NEEDS_APPROVAL) {
        d.push(' ');
        d.push_str(NEEDS_APPROVAL);
    }
    t.description = d;
    strip_descriptions(&mut t.input_schema);
    t
}

/// Removes the explanations („description“, „title“, „examples“) inside a parameter schema; the
/// names, types, enums and required fields stay, so calls stay valid.
fn strip_descriptions(v: &mut serde_json::Value) {
    match v {
        serde_json::Value::Object(o) => {
            // A property may itself be called „description“: only drop the key when its value is
            // an explanation (a string), never a property's schema.
            for key in ["description", "title", "examples"] {
                if o.get(key).is_some_and(|x| x.is_string() || (key == "examples" && x.is_array())) {
                    o.remove(key);
                }
            }
            o.values_mut().for_each(strip_descriptions);
        }
        serde_json::Value::Array(a) => a.iter_mut().for_each(strip_descriptions),
        _ => {}
    }
}

/// The words of a request worth matching: at least four letters, lower case, cut to five so
/// „Seiten“ finds „Webseite“ and „Arbeitsblätter“ finds „Arbeitsblatt“.
fn request_words(request: &str) -> Vec<String> {
    let mut words: Vec<String> =
        request.split(|ch: char| !ch.is_alphanumeric()).filter(|w| w.chars().count() >= 4).map(|w| w.to_lowercase().chars().take(5).collect()).collect();
    words.sort();
    words.dedup();
    words
}

/// How well each tool fits the request: every word of the request that a tool's name or
/// description has counts, a rare word more than a common one („Termine“ names one tool,
/// „zeig“ many), so the tool the request is about comes first.
fn relevance(tools: &[aiscraft_core::ToolSpec], words: &[String]) -> Vec<usize> {
    let texts: Vec<String> = tools.iter().map(|t| format!("{} {}", t.name.replace('_', " "), t.description).to_lowercase()).collect();
    let mut scores = vec![0usize; tools.len()];
    for w in words {
        let hits: Vec<usize> = texts.iter().enumerate().filter(|(_, t)| t.contains(w.as_str())).map(|(i, _)| i).collect();
        // A word half the tools have says nothing about which one is meant.
        if hits.len() * 2 > tools.len().max(2) {
            continue;
        }
        let weight = 1_000 / hits.len().max(1);
        for i in hits {
            if let Some(s) = scores.get_mut(i) {
                *s += weight;
            }
        }
    }
    scores
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(name: &str, description: &str, schema: serde_json::Value) -> aiscraft_core::ToolSpec {
        aiscraft_core::ToolSpec { name: name.into(), description: description.into(), input_schema: schema }
    }

    /// #167: a large context gets the list unchanged; a small one short descriptions and bare
    /// parameters; a tiny one the tools that fit the request, in the list's order.
    #[test]
    fn a_small_context_gets_a_short_tool_list() {
        let long = "Erklärung, wie man das Werkzeug richtig benutzt. ".repeat(20);
        let schema = serde_json::json!({"type": "object", "properties": {
            "url": {"type": "string", "description": "vollständige Adresse mit https://".repeat(5)},
            "description": {"type": "string", "description": "ein Feld, das so heißt"},
            "art": {"type": "string", "enum": ["a", "b"], "title": "Art"}
        }, "required": ["url"]});
        let tools: Vec<_> = (0..30)
            .map(|i| spec(&format!("werkzeug_{i}"), &format!("Werkzeug Nummer {i}. {long} (Braucht die Freigabe der Person.)"), schema.clone()))
            .chain([spec("web_fetch", &format!("Liest eine Webseite und liefert ihren Text. {long}"), schema.clone())])
            .collect();
        let total: usize = tools.iter().map(tool_chars).sum();

        assert_eq!(fit_tools(tools.clone(), 400_000, "Lies die Seite", |_| false), tools, "a large context: unchanged");

        let mid = fit_tools(tools.clone(), 32_768, "Lies die Seite", |_| false);
        assert_eq!(mid.len(), tools.len(), "a medium context: all tools, shorter");
        let mid_chars: usize = mid.iter().map(tool_chars).sum();
        assert!(mid_chars <= 32_768 / 4 * CHARS_PER_TOKEN && mid_chars < total / 2, "{mid_chars} of {total}");
        // The fitting tool keeps its whole description, the others one sentence and the note.
        let web = mid.iter().find(|t| t.name == "web_fetch").unwrap();
        assert_eq!(web.description, tools.last().unwrap().description);
        assert_eq!(mid[0].description, "Werkzeug Nummer 0. (Braucht die Freigabe der Person.)");
        let props = &web.input_schema["properties"];
        assert_eq!(web.input_schema["required"], serde_json::json!(["url"]), "required fields stay");
        assert_eq!(props["url"], serde_json::json!({"type": "string"}), "explanations go");
        assert_eq!(props["description"], serde_json::json!({"type": "string"}), "a property called description stays");
        assert_eq!(props["art"]["enum"], serde_json::json!(["a", "b"]), "allowed values stay");

        // Only the parameters too long: the descriptions stay whole.
        let few: Vec<_> = tools.iter().take(3).cloned().collect();
        let few_window = (few.iter().map(|t| t.name.len() + t.description.chars().count() + 200).sum::<usize>() * 4 / CHARS_PER_TOKEN) as u64;
        let bare = fit_tools(few.clone(), few_window, "", |_| false);
        assert_eq!(bare.iter().map(|t| &t.description).collect::<Vec<_>>(), few.iter().map(|t| &t.description).collect::<Vec<_>>());
        assert_ne!(bare, few, "the explanations went");

        let small = fit_tools(tools.clone(), 4_096, "Lies beide Seiten", |n| n == "werkzeug_29");
        let small_chars: usize = small.iter().map(tool_chars).sum();
        assert!(small_chars <= 4_096 / 4 * CHARS_PER_TOKEN, "{small_chars}");
        assert!(small.iter().any(|t| t.name == "web_fetch"), "the fitting tool is in: {:?}", small.iter().map(|t| &t.name).collect::<Vec<_>>());
        assert!(small.iter().any(|t| t.name == "werkzeug_29"), "an own connector's tool comes before built-in ones");
        assert!(!small.iter().any(|t| t.name == "werkzeug_28"), "the list is cut at the end");
        assert!(small.len() < tools.len() && small.len() > 1);
        let names: Vec<&str> = small.iter().map(|t| t.name.as_str()).collect();
        let mut in_order = names.clone();
        in_order.sort_by_key(|n| tools.iter().position(|t| t.name == *n));
        assert_eq!(names, in_order, "the list keeps its order");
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
