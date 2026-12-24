//! Bots for separate jobs (#199, as in n8n Nod v0.10.12–v0.10.15), next to the AIS.chat
//! assistants: the owner's decision is to have both, to find out which feels better.
//!
//! A bot („Elternbriefe“, „Klassenfahrt planen“) has a name, a colour, a model (service and
//! model) and instructions, and **one chat of its own**, created with the bot. Its instructions
//! go into that chat's system prompt (`chat.rs`, `system_prompt_for`); services without a
//! system prompt (AIS.chat) get them at the top of the first message only where the person
//! agreed in „Quellen“, as project instructions (#146). Everything else is the chat's: its
//! questions and approvals (they belong to the conversation), tasks started in it (their result
//! goes back to it), schedules planned in it (`schedules::create` answers into it), skills (read
//! and learned from every chat), „Namen schützen“ and the trust check as in any chat.
//!
//! „Senden an“ (`bot.send_to`): text from one chat goes to a bot's chat as the **owner's own
//! words** (Nod: „it counts as your own words“), only on the owner's click; names in it go
//! through „Namen schützen“ of both chats (placeholders of the chat it comes from become names
//! first, then the bot's chat protects them again). The bot answers in its chat, the owner stays
//! where they are.
//!
//! Removing a bot (Nod v0.11.1, `bot.delete`) stops what runs in its chat and the tasks started
//! there, deletes the schedules that answer into it and keeps its chat and files (the person's
//! work) as a normal chat; [`removal_text`] says so before the owner confirms.
//!
//! A scheduled run that ends with a question (Nod v0.10.16) leaves it on the bot
//! ([`Bot::question`]): the sidebar says „wartet auf dich“ and the notice shows the question, until
//! the next answer starts in the bot's chat.

use aiscraft_core::{Conversation, Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, opt_str, req_str};
use crate::{Ctx, new_id, now_ms};

const KEY: &str = "bots";
/// Bots at most.
pub const MAX_BOTS: usize = 50;
/// Characters of a bot's name.
const MAX_NAME: usize = 60;
/// Characters of a bot's instructions.
const MAX_INSTRUCTIONS: usize = 20_000;
/// Characters of a text sent to a bot.
const MAX_SEND: usize = 60_000;
/// Starting points a new bot suggests at most.
pub const MAX_IDEAS: usize = 3;

/// The colours a bot can have; its chat, avatar and „Senden an“ button use it.
pub const COLORS: [&str; 8] = ["#2f6fde", "#d9480f", "#2b8a3e", "#ae3ec9", "#c2255c", "#0b7285", "#e67700", "#5f3dc4"];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Bot {
    pub id: String,
    pub name: String,
    /// One of [`COLORS`].
    pub color: String,
    pub backend_id: String,
    pub model_id: String,
    #[serde(default)]
    pub instructions: String,
    /// The bot's own chat.
    pub conversation_id: String,
    pub created_at: i64,
    /// Up to three starting points from the owner's recent work (memory on), shown in the empty
    /// chat; gone once the chat has a message.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ideas: Vec<String>,
    /// The question a scheduled run ended with, waiting for the owner; gone once the next answer
    /// starts in the bot's chat.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question: Option<String>,
}

pub(crate) static COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "bot.create",
        label: "Neuer Bot",
        group: "Bots",
        shortcut: None,
        params: "name: string, instructions?: string, backend?: string, model?: string (sonst das Modell des Chats), color?: string (eine der Bot-Farben). Legt den Bot mit eigenem Chat an; Antwort: {id, conversation}",
        palette: true,
        run: |c, p| Box::pin(async move { create(&c, &p) }),
    },
    CommandSpec {
        id: "bot.update",
        label: "Bot bearbeiten",
        group: "Bots",
        shortcut: None,
        params: "id: string, name?: string, instructions?: string, backend?: string, model?: string, color?: string",
        palette: false,
        run: |c, p| Box::pin(async move { update(&c, &p) }),
    },
    CommandSpec {
        id: "bot.list",
        label: "Bots anzeigen",
        group: "Bots",
        shortcut: None,
        params: "Antwort: [{id, name, color, backend, model, account, instructions, conversation, status: bereit|arbeitet|wartet}]",
        palette: false,
        run: |c, _| Box::pin(async move { Ok(list(&c)) }),
    },
    CommandSpec {
        id: "bot.open",
        label: "Bot öffnen",
        group: "Bots",
        shortcut: None,
        params: "id: string. Öffnet den Chat des Bots",
        palette: false,
        run: |c, p| Box::pin(open(c, p)),
    },
    CommandSpec {
        id: "bot.delete",
        label: "Bot entfernen",
        group: "Bots",
        shortcut: None,
        params: "id: string. Stoppt, was in seinem Chat läuft (auch Aufgaben von dort), löscht seine Zeitpläne; sein Chat und seine Dateien bleiben als normaler Chat",
        palette: false,
        run: |c, p| Box::pin(async move { delete(&c, &p) }),
    },
    CommandSpec {
        id: "bot.removal",
        label: "Was beim Entfernen passiert",
        group: "Bots",
        shortcut: None,
        params: "id: string. Antwort: {text, schedules: [Titel], running: Anzahl}",
        palette: false,
        run: |c, p| Box::pin(async move { removal(&c, &p) }),
    },
    CommandSpec {
        id: "bot.send_to",
        label: "An Bot senden",
        group: "Bots",
        shortcut: None,
        params: "bot: string, text: string, from?: string (Chat, aus dem der Text kommt). Der Text geht als deine eigenen Worte in den Chat des Bots, der Bot antwortet dort",
        palette: false,
        run: |c, p| Box::pin(send_to(c, p)),
    },
    CommandSpec {
        id: "bot.ideas",
        label: "Einstiege vorschlagen",
        group: "Bots",
        shortcut: None,
        params: "id: string. Bis zu drei Einstiege aus deiner letzten Arbeit (nur mit eingeschaltetem Gedächtnis)",
        palette: false,
        run: |c, p| Box::pin(ideas(c, p)),
    },
];

pub(crate) fn load(c: &Ctx) -> Vec<Bot> {
    c.store(|st| Ok(st.setting(KEY)?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default())).unwrap_or_default()
}

fn save(c: &Ctx, mut all: Vec<Bot>) -> Result<()> {
    all.sort_by_key(|b| b.name.to_lowercase());
    c.store(|st| st.set_setting(KEY, &serde_json::to_value(&all)?))?;
    c.update(|s| s.bots = all);
    Ok(())
}

/// The bot whose chat this is.
pub fn for_conversation<'a>(all: &'a [Bot], conv: &str) -> Option<&'a Bot> {
    all.iter().find(|b| b.conversation_id == conv)
}

fn clean_name(name: &str) -> Result<String> {
    let name: String = name.trim().chars().filter(|c| !c.is_control()).take(MAX_NAME).collect();
    if name.is_empty() {
        return Err(Error::invalid("Name darf nicht leer sein"));
    }
    Ok(name)
}

fn clean_instructions(text: &str) -> Result<String> {
    if text.chars().count() > MAX_INSTRUCTIONS {
        return Err(Error::invalid(format!("Die Anweisungen sind zu lang (höchstens {MAX_INSTRUCTIONS} Zeichen)")));
    }
    Ok(text.to_string())
}

fn clean_color(color: Option<String>, taken: usize) -> Result<String> {
    match color {
        Some(c) if COLORS.contains(&c.as_str()) => Ok(c),
        Some(_) => Err(Error::invalid(format!("Farbe muss eine der Bot-Farben sein: {}", COLORS.join(", ")))),
        // The next colour in turn, so bots differ at a glance.
        None => Ok(COLORS.get(taken % COLORS.len()).copied().unwrap_or("#2f6fde").to_string()),
    }
}

/// Service and model: both given, only the model (the open chat's service), or neither (the
/// open chat's); the model must be one the service offers when the list is known.
fn model_for(c: &Ctx, p: &Value, current: Option<(&str, &str)>) -> Result<(String, String)> {
    let s = c.state();
    let (backend_id, model_id) = match (opt_str(p, "backend"), opt_str(p, "model"), current) {
        (Some(b), Some(m), _) => (b, m),
        (Some(b), None, _) => {
            let view = s.backend(&b).ok_or_else(|| Error::not_found(format!("Kein Dienst {b}")))?;
            let m = view.config.default_model.clone().or_else(|| view.models.first().map(|m| m.id.clone())).unwrap_or_default();
            (b, m)
        }
        (None, Some(m), Some((b, _))) => (b.to_string(), m),
        (None, Some(m), None) => (s.selection.backend_id.clone(), m),
        (None, None, Some((b, m))) => (b.to_string(), m.to_string()),
        (None, None, None) => (s.selection.backend_id.clone(), s.selection.model_id.clone()),
    };
    let view = s.backend(&backend_id).ok_or_else(|| Error::not_found(format!("Kein Dienst {backend_id}")))?;
    if model_id.is_empty() {
        return Err(Error::invalid(format!("Kein Modell gewählt. {} ist vielleicht nicht angemeldet.", view.config.name)));
    }
    if !view.models.is_empty() && !view.models.iter().any(|m| m.id == model_id) {
        return Err(Error::not_found(format!("{} bietet das Modell {model_id} nicht an", view.config.name)));
    }
    Ok((backend_id, model_id))
}

fn create(c: &Ctx, p: &Value) -> Result<Value> {
    let name = clean_name(&req_str(p, "name")?)?;
    let instructions = clean_instructions(&opt_str(p, "instructions").unwrap_or_default())?;
    let taken = c.state().bots.len();
    if taken >= MAX_BOTS {
        return Err(Error::invalid(format!("Höchstens {MAX_BOTS} Bots")));
    }
    let color = clean_color(opt_str(p, "color"), taken)?;
    let (backend_id, model_id) = model_for(c, p, None)?;
    let now = now_ms();
    let conversation = new_chat(c, &name, &backend_id, &model_id)?;
    let bot = Bot {
        id: new_id(),
        name,
        color,
        backend_id,
        model_id,
        instructions,
        conversation_id: conversation.clone(),
        created_at: now,
        ideas: Vec::new(),
        question: None,
    };
    let id = bot.id.clone();
    let mut all = c.state().bots.clone();
    all.push(bot);
    save(c, all)?;
    // A new bot suggests where to start (memory on), in the background.
    if c.state().settings.memory {
        let (ctx, bid) = (c.clone(), id.clone());
        c.spawn(async move {
            let _ = ideas(ctx, json!({"id": bid})).await;
        });
    }
    Ok(json!({"id": id, "conversation": conversation}))
}

/// A chat for a bot, saved and in the list.
fn new_chat(c: &Ctx, name: &str, backend_id: &str, model_id: &str) -> Result<String> {
    let now = now_ms();
    let conv = Conversation {
        id: new_id(),
        title: name.to_string(),
        backend_id: backend_id.to_string(),
        model_id: model_id.to_string(),
        project_id: None,
        created_at: now,
        updated_at: now,
        pinned: false,
        sources: Default::default(),
        persona: None,
        kind: Default::default(),
        remote_id: None,
        temporary: false,
        archived: false,
        deleted_at: None,
    };
    c.store(|st| st.save_conversation(&conv))?;
    let id = conv.id.clone();
    c.update(|s| {
        let pos = s.conversations.iter().position(|x| !x.pinned).unwrap_or(s.conversations.len());
        s.conversations.insert(pos, conv);
    });
    Ok(id)
}

/// The bot's chat; a new one when the old one was deleted for good. One in the trash stays
/// there: restoring it is the person's choice.
pub(crate) fn chat_of(c: &Ctx, bot: &Bot) -> Result<String> {
    let s = c.state();
    if s.conversation(&bot.conversation_id).is_some() {
        return Ok(bot.conversation_id.clone());
    }
    if s.trash.iter().any(|x| x.id == bot.conversation_id) {
        return Err(Error::invalid(format!("Der Chat von {} liegt im Papierkorb. Stelle ihn zuerst wieder her.", bot.name)));
    }
    drop(s);
    let id = new_chat(c, &bot.name, &bot.backend_id, &bot.model_id)?;
    let mut all = c.state().bots.clone();
    if let Some(b) = all.iter_mut().find(|b| b.id == bot.id) {
        b.conversation_id = id.clone();
    }
    save(c, all)?;
    Ok(id)
}

fn update(c: &Ctx, p: &Value) -> Result<Value> {
    let id = req_str(p, "id")?;
    let mut all = c.state().bots.clone();
    let bot = all.iter_mut().find(|b| b.id == id).ok_or_else(|| Error::not_found("Bot nicht gefunden"))?;
    if let Some(n) = opt_str(p, "name").filter(|n| !n.trim().is_empty()) {
        bot.name = clean_name(&n)?;
    }
    if let Some(i) = opt_str(p, "instructions") {
        bot.instructions = clean_instructions(&i)?;
    }
    if let Some(color) = opt_str(p, "color") {
        bot.color = clean_color(Some(color), 0)?;
    }
    if p.get("backend").is_some() || p.get("model").is_some() {
        let (b, m) = model_for(c, p, Some((&bot.backend_id, &bot.model_id)))?;
        bot.backend_id = b;
        bot.model_id = m;
    }
    let bot = bot.clone();
    // The chat follows the bot: its name and its model.
    if let Some(mut conv) = c.state().conversation(&bot.conversation_id).cloned() {
        conv.title = bot.name.clone();
        conv.backend_id = bot.backend_id.clone();
        conv.model_id = bot.model_id.clone();
        c.store(|st| st.save_conversation(&conv))?;
        c.update(|s| {
            if let Some(x) = s.conversations.iter_mut().find(|x| x.id == conv.id) {
                *x = conv.clone();
            }
            if s.current.as_deref() == Some(conv.id.as_str()) {
                s.selection.backend_id = conv.backend_id.clone();
                s.selection.model_id = conv.model_id.clone();
            }
        });
    }
    save(c, all)?;
    Ok(json!({}))
}

/// What a bot is doing: working (an answer runs in its chat), waiting for the owner (an
/// approval or a question in its chat) or ready.
pub fn status(s: &crate::State, bot: &Bot) -> &'static str {
    if bot.question.is_some() || s.approvals.iter().any(|a| a.conversation_id == bot.conversation_id) {
        "wartet"
    } else if s.is_generating(&bot.conversation_id) {
        "arbeitet"
    } else {
        "bereit"
    }
}

fn list(c: &Ctx) -> Value {
    let s = c.state();
    let out: Vec<Value> = s
        .bots
        .iter()
        .map(|b| {
            json!({
                "id": b.id,
                "name": b.name,
                "color": b.color,
                "backend": b.backend_id,
                "model": b.model_id,
                // Two connections to the same provider must not look alike (Nod v0.10.14).
                "account": s.backend(&b.backend_id).map(|v| v.config.name.clone()).unwrap_or_default(),
                "instructions": b.instructions,
                "conversation": b.conversation_id,
                "status": status(&s, b),
                "ideas": b.ideas,
                "question": b.question,
            })
        })
        .collect();
    json!(out)
}

fn find(c: &Ctx, id: &str) -> Result<Bot> {
    c.state().bots.iter().find(|b| b.id == id).cloned().ok_or_else(|| Error::not_found("Bot nicht gefunden"))
}

async fn open(c: Ctx, p: Value) -> Result<Value> {
    let bot = find(&c, &req_str(&p, "id")?)?;
    let conv = chat_of(&c, &bot)?;
    crate::commands::chat_open(c, json!({"id": conv})).await
}

/// What removing `bot` does, before the owner confirms: what runs in its chat, the tasks started
/// there and its schedules.
pub struct Removal {
    pub schedules: Vec<String>,
    pub running: usize,
}

fn removal_of(s: &crate::State, bot: &Bot) -> Removal {
    let conv = bot.conversation_id.as_str();
    let schedules = s.schedules.iter().filter(|x| x.conversation_id.as_deref() == Some(conv)).map(|x| x.title.clone()).collect();
    let answering = usize::from(s.is_generating(conv));
    let tasks = s.tasks.iter().filter(|t| t.finished_at.is_none() && t.origin.as_deref() == Some(conv)).count();
    Removal { schedules, running: answering + tasks }
}

/// The confirmation's words: what stops, what goes, what stays.
pub fn removal_text(s: &crate::State, bot: &Bot) -> String {
    let r = removal_of(s, bot);
    let mut out = format!("Bot „{}“ entfernen?\n", bot.name);
    out.push_str(&match r.running {
        0 => "• Gerade läuft nichts in seinem Chat.\n".to_string(),
        1 => "• Was gerade in seinem Chat läuft, wird gestoppt (1 Lauf).\n".to_string(),
        n => format!("• Was gerade in seinem Chat läuft, wird gestoppt ({n} Läufe).\n"),
    });
    out.push_str(&match r.schedules.as_slice() {
        [] => "• Er hat keine Zeitpläne.\n".to_string(),
        [one] => format!("• Sein Zeitplan „{one}“ wird gelöscht.\n"),
        many => format!("• Seine {} Zeitpläne werden gelöscht: {}.\n", many.len(), many.iter().map(|t| format!("„{t}“")).collect::<Vec<_>>().join(", ")),
    });
    out.push_str("• Sein Chat und seine Dateien bleiben als normaler Chat erhalten.");
    out
}

fn removal(c: &Ctx, p: &Value) -> Result<Value> {
    let bot = find(c, &req_str(p, "id")?)?;
    let s = c.state();
    let r = removal_of(&s, &bot);
    Ok(json!({"text": removal_text(&s, &bot), "schedules": r.schedules, "running": r.running}))
}

fn delete(c: &Ctx, p: &Value) -> Result<Value> {
    let bot = find(c, &req_str(p, "id")?)?;
    let conv = bot.conversation_id.clone();
    // Stop first: its answer and the tasks started from its chat.
    let tasks: Vec<String> =
        c.state().tasks.iter().filter(|t| t.finished_at.is_none() && t.origin.as_deref() == Some(conv.as_str())).map(|t| t.id.clone()).collect();
    let mut stopped = usize::from(crate::chat::stop(c, &conv));
    for t in &tasks {
        stopped += usize::from(crate::chat::stop(c, t));
    }
    let schedules = crate::schedules::remove_for(c, &conv)?;
    let mut all = c.state().bots.clone();
    all.retain(|b| b.id != bot.id);
    save(c, all)?;
    Ok(json!({"stopped": stopped, "schedules": schedules}))
}

/// The question an answer ends with: an open choice card's question, else its last line outside
/// code when that asks. At most 200 characters.
pub(crate) fn question_in(text: &str) -> Option<String> {
    let short = |q: &str| -> String { q.trim().chars().take(200).collect() };
    if let Some(card) = aiscraft_core::cards::choices(text).into_iter().next_back().filter(|c| !c.title.trim().is_empty()) {
        return Some(short(&card.title));
    }
    let mut code = false;
    let mut last = None;
    for line in text.lines() {
        if line.trim_start().starts_with("```") {
            code = !code;
            continue;
        }
        if !code && !line.trim().is_empty() {
            last = Some(line);
        }
    }
    let line = last?.trim().trim_end_matches(['*', '_']).trim_end();
    line.ends_with('?').then(|| short(line.trim_start_matches(['*', '_', '#', ' '])))
}

/// After a scheduled run in a bot's chat: the question it ended with stays on the bot.
pub(crate) fn after_run(c: &Ctx, conv: &str, answer: &str) -> Option<String> {
    let question = question_in(answer)?;
    let mut all = c.state().bots.clone();
    let bot = all.iter_mut().find(|b| b.conversation_id == conv)?;
    bot.question = Some(question.clone());
    if let Err(e) = save(c, all) {
        log::warn!("Bot-Rückfrage speichern: {e}");
    }
    Some(question)
}

/// An answer starts in a chat: a bot's open question there is answered (or the chat moved on).
pub(crate) fn answer_started(c: &Ctx, conv: &str) {
    if !c.state().bots.iter().any(|b| b.conversation_id == conv && b.question.is_some()) {
        return;
    }
    let mut all = c.state().bots.clone();
    for b in all.iter_mut().filter(|b| b.conversation_id == conv) {
        b.question = None;
    }
    if let Err(e) = save(c, all) {
        log::warn!("Bot-Rückfrage löschen: {e}");
    }
}

async fn send_to(c: Ctx, p: Value) -> Result<Value> {
    let bot = find(&c, &req_str(&p, "bot")?)?;
    let text = req_str(&p, "text")?;
    let text = text.trim();
    if text.is_empty() {
        return Err(Error::invalid("Nichts zum Senden"));
    }
    if text.chars().count() > MAX_SEND {
        return Err(Error::invalid(format!("Der Text ist zu lang (höchstens {MAX_SEND} Zeichen)")));
    }
    let conv = chat_of(&c, &bot)?;
    let from = opt_str(&p, "from").filter(|f| f != &conv).unwrap_or_default();
    // Placeholders of the chat it comes from become names, the bot's chat protects them again; where
    // only the chat it comes from is protected, they stay placeholders.
    let text = crate::delegate::into_bot(&c, &from, &conv, text);
    let message = crate::chat::send_as_owner(&c, &conv, &text)?;
    c.update(|s| {
        if let Some(b) = s.bots.iter_mut().find(|b| b.id == bot.id) {
            b.ideas.clear();
        }
    });
    Ok(json!({"conversation": conv, "message_id": message}))
}

/// The owner's recent work, for a new bot's starting points: titles of the latest chats (they
/// say what was asked), never a bot's chat or a temporary one.
fn recent_work(s: &crate::State) -> Vec<String> {
    s.conversations.iter().filter(|x| !x.temporary && !x.archived && for_conversation(&s.bots, &x.id).is_none()).take(15).map(|x| x.title.clone()).collect()
}

/// A line without its list marker: „- “, „* “, „• “, „1. “ or „1) “.
fn without_marker(line: &str) -> &str {
    let line = line.trim_start_matches(['-', '*', '•']).trim_start();
    let digits = line.len() - line.trim_start_matches(|ch: char| ch.is_ascii_digit()).len();
    match line.get(digits..).and_then(|rest| rest.strip_prefix(['.', ')'])) {
        Some(rest) if digits > 0 => rest.trim(),
        _ => line.trim(),
    }
}

/// Up to [`MAX_IDEAS`] lines of a model's answer, without list markers.
pub(crate) fn idea_lines(answer: &str) -> Vec<String> {
    answer.lines().map(|l| without_marker(l.trim())).filter(|l| !l.is_empty() && l.chars().count() <= 160).take(MAX_IDEAS).map(str::to_string).collect()
}

async fn ideas(c: Ctx, p: Value) -> Result<Value> {
    let bot = find(&c, &req_str(&p, "id")?)?;
    let s = c.state();
    if !s.settings.memory {
        return Err(Error::invalid("Einstiege gibt es nur mit eingeschaltetem Gedächtnis (Einstellungen › Gedächtnis)."));
    }
    let work = recent_work(&s);
    drop(s);
    if work.is_empty() {
        return Ok(json!({"ideas": []}));
    }
    let system = "Du schlägst einer Lehrkraft vor, womit ein neuer Helfer anfangen könnte. Antworte nur mit höchstens drei kurzen Aufträgen, je einer pro Zeile, in der Ich-Form der Lehrkraft, ohne Einleitung.";
    let prompt = format!(
        "Der Helfer heißt „{}“.{}\n\nDie letzten Themen der Lehrkraft:\n{}\n\nWelche bis zu drei Aufträge passen zu diesem Helfer?",
        bot.name,
        if bot.instructions.trim().is_empty() { String::new() } else { format!(" Seine Anweisungen: {}", bot.instructions.trim()) },
        work.iter().map(|w| format!("- {w}")).collect::<Vec<_>>().join("\n")
    );
    let answer = crate::chat::complete(&c, Some(system), &prompt).await?;
    let found = idea_lines(&answer);
    // Only while the chat is still empty: once the owner started, the ideas have done their job.
    let empty = c.store(|st| st.messages(&bot.conversation_id))?.is_empty();
    let shown = if empty { found.clone() } else { Vec::new() };
    c.update(|s| {
        if let Some(b) = s.bots.iter_mut().find(|b| b.id == bot.id) {
            b.ideas = shown;
        }
    });
    let all = c.state().bots.clone();
    c.store(|st| st.set_setting(KEY, &serde_json::to_value(&all)?))?;
    Ok(json!({"ideas": found}))
}
