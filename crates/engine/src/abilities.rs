//! „Was kannst du?“ (#198, Nod 0.10.12 „Ask ‚What can you do?' to get a short list that matches
//! the apps you've connected“). AIS.ChatCraft answers the question itself, from what is set up
//! here: the chat's service and model, tools, connectors with their tools, local files, the own
//! computer, image generation, voice, memory, class lists. No model call: the answer is the same
//! with every service (AIS.chat too, which gets no system prompt), costs nothing and never lists
//! a tool that is not there.

use aiscraft_core::Result;
use serde_json::{Value, json};

use crate::{Ctx, State};

/// The author shown on the answer (no model wrote it).
pub const AUTHOR: &str = "AIS.ChatCraft";
/// At most this many connectors by name; the rest are counted.
const MAX_CONNECTORS: usize = 4;
/// At most this many tools named per connector.
const MAX_TOOLS: usize = 3;

/// The questions answered here, normalised (lower case, letters, digits and single spaces).
const QUESTIONS: &[&str] = &[
    "was kannst du",
    "was kannst du alles",
    "was kannst du so",
    "was kannst du denn",
    "was kannst du denn alles",
    "was kannst du für mich tun",
    "was kannst du alles für mich tun",
    "wobei kannst du mir helfen",
    "wobei kannst du helfen",
    "wie kannst du mir helfen",
    "was kann ich mit dir machen",
    "was kann ich mit dir alles machen",
    "was kann ich dich fragen",
    "hilfe",
    "what can you do",
    "what can you do for me",
];

fn normalise(text: &str) -> String {
    let cleaned: String = text.chars().take(200).map(|c| if c.is_alphanumeric() { c.to_lowercase().next().unwrap_or(c) } else { ' ' }).collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether the message is just the question „Was kannst du?“ (in one of its usual forms).
pub(crate) fn asks(text: &str) -> bool {
    if text.chars().count() > 80 {
        return false;
    }
    let n = normalise(text);
    let n = n.strip_prefix("hallo ").or_else(|| n.strip_prefix("hi ")).unwrap_or(&n);
    QUESTIONS.contains(&n)
}

/// The lines of the answer, each one thing that works here.
pub fn items(s: &State) -> Vec<String> {
    let mut out = vec![
        "Fragen beantworten, Texte schreiben und überarbeiten, Unterricht planen".to_string(),
        "Arbeitsblätter, Lern-Apps, H5P-Inhalte und Whiteboards erstellen".to_string(),
    ];
    let backend = s.backend(&s.selection.backend_id);
    let caps = backend.map(|b| b.capabilities).unwrap_or_default();
    out.push(if caps.vision { "Dateien und Bilder lesen, die du anhängst".into() } else { "Dateien lesen, die du anhängst (Text und PDF)".into() });
    if caps.web.search != aiscraft_core::WebSearch::Off {
        out.push("Im Web suchen".into());
    } else if caps.web.read != aiscraft_core::WebRead::Off {
        out.push("Webseiten lesen, deren Adresse du schickst".into());
    }
    if s.backends.iter().any(|b| !b.image_models.is_empty()) {
        out.push("Bilder erzeugen (im Bild-Chat)".into());
    }
    if s.backends.iter().any(|b| b.personas.as_ref().is_some_and(|p| !p.is_empty())) {
        out.push("Mit Assistenten, Figuren und Lernszenarien aus AIS.chat arbeiten".into());
    }
    let tools = s.settings.tools && (caps.tools || caps.tools_via_mcp);
    if tools {
        out.push("Erinnerungen und Zeitpläne anlegen, Aufgaben im Hintergrund erledigen".into());
        out.push("In deinen früheren Chats und Dokumenten nachsehen".into());
        let connected: Vec<_> = s.connectors.iter().filter(|c| c.enabled && c.status == "connected" && !c.tools.is_empty()).collect();
        for c in connected.iter().take(MAX_CONNECTORS) {
            let names: Vec<String> = c
                .tools
                .iter()
                .take(MAX_TOOLS)
                .map(|t| if t.title.trim().is_empty() { t.name.clone() } else { t.title.clone() })
                .map(|n| n.chars().take(40).collect())
                .collect();
            let more = c.tools.len().saturating_sub(MAX_TOOLS);
            let tail = if more > 0 { format!(" und {more} weitere") } else { String::new() };
            out.push(format!("Mit {}: {}{tail}", c.name.chars().take(40).collect::<String>(), names.join(", ")));
        }
        if connected.len() > MAX_CONNECTORS {
            out.push(format!("Dazu {} weitere verbundene Konnektoren", connected.len() - MAX_CONNECTORS));
        }
        if s.local_files.enabled {
            out.push("Dateien in deinen freigegebenen Ordnern lesen und, nach deinem Ja, schreiben".into());
        }
        if s.sandbox.enabled && s.sandbox.installed {
            out.push("Befehle auf einem eigenen, abgeschotteten Rechner ausführen".into());
        }
        if s.computer.enabled && s.computer.supported {
            out.push("Programme auf diesem Rechner bedienen, nach deinem Ja".into());
        }
    }
    if s.settings.memory {
        out.push("Mir merken, was du mir sagst („Merke dir: …“)".into());
    }
    if s.speech_available() {
        out.push("Antworten vorlesen".into());
    }
    if !s.privacy.lists.is_empty() {
        out.push("Namen aus deinen Klassenlisten schützen, bevor etwas den Rechner verlässt".into());
    }
    out
}

/// The answer in Markdown: a short intro, the list, and what is off.
pub fn answer(s: &State) -> String {
    let model = s.model_name(&s.selection.backend_id, &s.selection.model_id);
    let service = s.backend(&s.selection.backend_id).map(|b| b.config.name.clone()).unwrap_or_default();
    let mut out = if model.is_empty() || service.is_empty() {
        "Das kann ich hier für dich:\n\n".to_string()
    } else {
        format!("Das kann ich hier für dich, mit {model} bei {service}:\n\n")
    };
    for i in items(s) {
        out.push_str(&format!("- {i}\n"));
    }
    let caps = s.backend(&s.selection.backend_id).map(|b| b.capabilities).unwrap_or_default();
    if !s.settings.tools {
        out.push_str("\nWerkzeuge sind ausgeschaltet (Einstellungen › Konnektoren). Mit ihnen kann ich auch Zeitpläne anlegen und Konnektoren nutzen.");
    } else if !(caps.tools || caps.tools_via_mcp) {
        out.push_str("\nDieses Modell kann keine Werkzeuge aufrufen. Mit einem anderen Dienst, etwa einem OpenAI-kompatiblen oder Claude, kann ich auch Zeitpläne anlegen und Konnektoren nutzen.");
    } else {
        out.push_str("\nSag einfach, was du brauchst.");
    }
    out
}

/// `app.abilities`: the answer and its lines, for the chat and for outside programs.
pub(crate) async fn list(c: Ctx) -> Result<Value> {
    let s = c.state();
    Ok(json!({"text": answer(&s), "items": items(&s)}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_question_itself_is_answered_here() {
        for q in ["Was kannst du?", "was kannst du alles", "Hallo, was kannst du denn alles?", "Wobei kannst du mir helfen?", "What can you do?", "Hilfe!"] {
            assert!(asks(q), "{q}");
        }
        for q in [
            "Was kannst du über Photosynthese sagen?",
            "Was kannst du mir zu Brüchen erklären",
            "Hilfe bei Bruchrechnung",
            "",
            "?",
            &"was kannst du ".repeat(20),
        ] {
            assert!(!asks(q), "{q}");
        }
    }
}
