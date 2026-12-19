//! #229 (as Nod v0.10.16): long chats send older tool results shortened; nothing the person
//! wrote is lost, and what was cut once is cut the same way later (a stable start).

use aiscraft_core::{Message, Role, ToolCall};

use crate::room::{FULL_TURNS, OLD_RESULT_CHARS, message_chars, trim_old_results};

fn msg(role: Role, text: &str) -> Message {
    crate::chat::plain_message("chat", role, text)
}

/// A long chat as it often goes: each turn a question, a web page read (20,000 characters) and
/// an answer.
fn long_chat(turns: usize) -> Vec<Message> {
    let mut out = Vec::new();
    for t in 0..turns {
        out.push(msg(Role::User, &format!("Frage {t}: {}", "Was steht auf der Seite zur Klassenfahrt? ".repeat(4))));
        let mut call = msg(Role::Assistant, "");
        call.tool_calls = vec![ToolCall {
            id: format!("c{t}"),
            name: "web_fetch".into(),
            arguments: serde_json::json!({"url": format!("https://example.org/{t}")}),
            outcome: None,
        }];
        out.push(call);
        out.push(msg(Role::Tool, &format!("Seite {t}: {}", "Inhalt der Seite mit vielen Einzelheiten. ".repeat(480))));
        out.push(msg(Role::Assistant, &format!("Antwort {t}: {}", "Zusammenfassung der Seite. ".repeat(30))));
    }
    out
}

fn chars(h: &[Message]) -> usize {
    h.iter().map(message_chars).sum()
}

/// Measured on a chat of 12 turns: the request of the last turn before and after.
#[test]
fn older_tool_results_go_shortened_and_nothing_the_person_wrote_is_lost() {
    let full = long_chat(12);
    let mut trimmed = full.clone();
    let saved = trim_old_results(&mut trimmed);
    let (before, after) = (chars(&full), chars(&trimmed));
    eprintln!(
        "#229 Messung, 12 Runden mit je einer Webseite: vorher {before} Zeichen (~{} Tokens), nachher {after} Zeichen (~{} Tokens), {saved} gespart ({}%)",
        before / crate::room::CHARS_PER_TOKEN,
        after / crate::room::CHARS_PER_TOKEN,
        saved * 100 / before
    );
    assert!(saved >= before - after, "the notes are short: {saved} vs {}", before - after);
    assert!(after * 3 < before, "less than a third is left: {before} → {after}");

    // Nothing the person wrote is lost; answers stay; the last turns keep their results.
    assert_eq!(trimmed.len(), full.len());
    for (a, b) in full.iter().zip(&trimmed) {
        if a.role != Role::Tool {
            assert_eq!(a.content, b.content);
            assert_eq!(a.tool_calls, b.tool_calls);
        }
    }
    let results: Vec<&Message> = trimmed.iter().filter(|m| m.role == Role::Tool).collect();
    let (old, recent) = results.split_at(results.len() - FULL_TURNS);
    assert!(recent.iter().all(|m| !m.content.contains("gekürzt")), "the current and the last turn go in full");
    for m in old {
        assert!(m.content.chars().count() < OLD_RESULT_CHARS + 200 && m.content.contains("älteres Werkzeugergebnis gekürzt"), "{}", m.content.len());
    }

    // The next turn cuts the same way: the start up to the turn that just became old is the same.
    let mut next = long_chat(13);
    trim_old_results(&mut next);
    let aged = 4 * (13 - FULL_TURNS - 1);
    assert_eq!(seen(&next[..aged]), seen(&trimmed[..aged]), "a stable start for the prompt cache");

    // Short chats stay as they are.
    let mut short = long_chat(FULL_TURNS);
    let original = seen(&short);
    assert_eq!(trim_old_results(&mut short), 0);
    assert_eq!(seen(&short), original);
}

/// What the model sees of messages: role, text and tool calls.
fn seen(h: &[Message]) -> Vec<(Role, String, Vec<ToolCall>)> {
    h.iter().map(|m| (m.role, m.content.clone(), m.tool_calls.clone())).collect()
}
