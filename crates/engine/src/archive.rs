//! Archive and trash (#77).
//!
//! Archived chats leave the sidebar and „Zuletzt bearbeitet“ but stay whole: they open, the
//! search over all chats finds them (marked „archiviert“), and recall takes them only with the
//! setting `recall_archived`. Archiving is always local.
//!
//! Deleting moves a chat into the trash for [`TRASH_DAYS`] days, from where it can be restored.
//! Purging („Endgültig löschen“, „Papierkorb leeren“, or the 30 days running out) removes
//! everything of it: messages on every branch, search entries, the copies of its attachments in
//! the data folder and the „Namen schützen“ mapping, and with that the excerpts recall could take.
//! Memory notes from the chat stay unless the owner asks to forget them too; documents,
//! whiteboards and worksheets from the chat stay (they are objects of their own).
//!
//! AIS.chat keeps its own history: a chat deleted here stays there, unless the owner says yes to
//! „Auch in AIS.chat löschen“, for exactly one chat (`ais_chat: true`), never in a batch.

use std::path::{Path, PathBuf};

use aiscraft_core::{BackendKind, Conversation, Error, Result, TOOL_RESULT_DAYS, TRASH_DAYS};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, opt_str};
use crate::{Ctx, NoticeAction, NoticeLevel, now_ms};

/// Chats one command handles at most.
const MAX_IDS: usize = 500;

pub(crate) static COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "chat.archive",
        label: "Chat archivieren",
        group: "Chat",
        shortcut: None,
        params: "id?: string, ids?: [string] (mehrere), project?: string (alle Chats des Projekts). Verschwindet aus der Seitenleiste und „Zuletzt bearbeitet“, bleibt ganz erhalten",
        palette: false,
        run: |c, p| Box::pin(async move { set_archived(&c, &p, true) }),
    },
    CommandSpec {
        id: "chat.unarchive",
        label: "Aus dem Archiv holen",
        group: "Chat",
        shortcut: None,
        params: "id?: string, ids?: [string], project?: string (alle archivierten Chats des Projekts)",
        palette: false,
        run: |c, p| Box::pin(async move { set_archived(&c, &p, false) }),
    },
    CommandSpec {
        id: "chat.delete",
        label: "Chat löschen",
        group: "Chat",
        shortcut: None,
        params: "id?: string, ids?: [string], ais_chat?: bool (auch im Verlauf von AIS.chat löschen; nur für einen Chat und nur auf ausdrückliches Ja). Legt den Chat 30 Tage in den Papierkorb",
        palette: false,
        run: |c, p| Box::pin(delete(c, p)),
    },
    CommandSpec {
        id: "chat.restore",
        label: "Aus dem Papierkorb wiederherstellen",
        group: "Chat",
        shortcut: None,
        params: "id?: string, ids?: [string]",
        palette: false,
        run: |c, p| Box::pin(async move { restore(&c, &p) }),
    },
    CommandSpec {
        id: "chat.purge",
        label: "Endgültig löschen",
        group: "Chat",
        shortcut: None,
        params: "id?: string, ids?: [string] (Chats im Papierkorb), forget_notes?: bool (auch Notizen aus diesen Chats vergessen). Lässt sich nicht rückgängig machen",
        palette: false,
        run: |c, p| Box::pin(async move { purge_command(&c, &p) }),
    },
    CommandSpec {
        id: "chat.empty_trash",
        label: "Papierkorb leeren",
        group: "Chat",
        shortcut: None,
        params: "forget_notes?: bool. Löscht alle Chats im Papierkorb endgültig",
        palette: false,
        run: |c, p| Box::pin(async move { empty_trash(&c, &p) }),
    },
    CommandSpec {
        id: "chat.duplicate",
        label: "Chat duplizieren",
        group: "Chat",
        shortcut: None,
        params: "id?: string (sonst der offene Chat). Legt eine Kopie mit den Nachrichten des gezeigten Zweigs an und öffnet sie (#123)",
        palette: true,
        run: |c, p| Box::pin(duplicate(c, p)),
    },
];

/// The chats a command is about: `id` or `ids` (at most [`MAX_IDS`], each once).
fn ids(p: &Value) -> Result<Vec<String>> {
    let mut out: Vec<String> = Vec::new();
    if let Some(id) = opt_str(p, "id") {
        out.push(id);
    }
    if let Some(list) = p.get("ids") {
        let Some(list) = list.as_array() else { return Err(Error::invalid("ids muss eine Liste von Chat-IDs sein")) };
        if list.len() > MAX_IDS {
            return Err(Error::invalid(format!("Höchstens {MAX_IDS} Chats auf einmal")));
        }
        for v in list {
            let Some(id) = v.as_str() else { return Err(Error::invalid("ids muss eine Liste von Chat-IDs sein")) };
            out.push(id.to_string());
        }
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|id| seen.insert(id.clone()));
    Ok(out)
}

fn forget_notes(p: &Value) -> bool {
    p.get("forget_notes").and_then(Value::as_bool).unwrap_or(false)
}

fn set_archived(c: &Ctx, p: &Value, on: bool) -> Result<Value> {
    let state = c.state();
    let targets: Vec<String> = match opt_str(p, "project") {
        Some(pid) => {
            if !state.projects.iter().any(|x| x.id == pid) {
                return Err(Error::not_found("Projekt nicht gefunden"));
            }
            state.conversations.iter().filter(|x| x.project_id.as_deref() == Some(&pid) && !x.temporary && x.archived != on).map(|x| x.id.clone()).collect()
        }
        None => {
            let ids = ids(p)?;
            if ids.is_empty() {
                return Err(Error::invalid("id, ids oder project fehlt"));
            }
            for id in &ids {
                let Some(conv) = state.conversation(id) else {
                    return Err(if state.trash.iter().any(|x| &x.id == id) {
                        Error::invalid("Der Chat liegt im Papierkorb. Stelle ihn zuerst wieder her.")
                    } else {
                        Error::not_found("Chat nicht gefunden")
                    });
                };
                if conv.temporary {
                    return Err(Error::invalid("Ein temporärer Chat lässt sich nicht archivieren: er verschwindet ohnehin beim Schließen."));
                }
            }
            ids
        }
    };
    for id in &targets {
        c.store(|st| st.set_archived(id, on))?;
    }
    c.update(|s| {
        for conv in s.conversations.iter_mut().filter(|x| targets.contains(&x.id)) {
            conv.archived = on;
        }
    });
    // Archived from a menu: the toast offers the way back (#123).
    if on && !targets.is_empty() {
        let text = match targets.as_slice() {
            [one] => {
                let title = state.conversation(one).map(|x| crate::privacy::reveal(c, &x.id, &x.title)).unwrap_or_default();
                format!("Archiviert: „{title}“")
            }
            many => format!("{} Chats archiviert", many.len()),
        };
        c.notice_with(
            NoticeLevel::Info,
            text,
            Some(NoticeAction { label: "Rückgängig".into(), command: "chat.unarchive".into(), params: json!({"ids": targets}) }),
        );
    }
    Ok(if on { json!({"archived": targets.len()}) } else { json!({"restored": targets.len()}) })
}

async fn delete(c: Ctx, p: Value) -> Result<Value> {
    let ids = ids(&p)?;
    if ids.is_empty() {
        return Err(Error::invalid("id oder ids fehlt"));
    }
    let state = c.state();
    let mut convs: Vec<Conversation> = Vec::new();
    for id in &ids {
        match state.conversation(id) {
            Some(conv) => convs.push(conv.clone()),
            // In the trash already: nothing to do.
            None if state.trash.iter().any(|x| &x.id == id) => {}
            None => return Err(Error::not_found("Chat nicht gefunden")),
        }
    }
    let ais_chat = p.get("ais_chat").and_then(Value::as_bool).unwrap_or(false);
    if ais_chat {
        // Only on the owner's explicit yes, for exactly this chat: never in a batch.
        let [conv] = convs.as_slice() else {
            return Err(Error::invalid("„Auch in AIS.chat löschen“ geht nur für einen Chat auf einmal."));
        };
        if state.backend(&conv.backend_id).is_none_or(|b| b.config.kind != BackendKind::AisChat) {
            return Err(Error::invalid("Dieser Chat stammt nicht aus AIS.chat."));
        }
        let remote = conv.remote_id.clone().unwrap_or_else(|| conv.id.clone());
        // When AIS.chat refuses, nothing is deleted here either: the owner can try again or
        // delete only here.
        c.backend(&conv.backend_id)?.delete_conversation(remote).await?;
    }
    let now = now_ms();
    let mut trashed: Vec<Conversation> = Vec::new();
    for conv in convs {
        if conv.temporary {
            crate::temporary::discard(&c, &conv.id);
            continue;
        }
        crate::chat::stop(&c, &conv.id);
        c.store(|st| st.set_deleted(&conv.id, Some(now)))?;
        trashed.push(Conversation { deleted_at: Some(now), ..conv });
    }
    let gone: Vec<String> = trashed.iter().map(|x| x.id.clone()).collect();
    c.update(|s| {
        s.conversations.retain(|x| !gone.contains(&x.id));
        if s.current.as_ref().is_some_and(|cur| gone.contains(cur)) {
            s.current = None;
            s.messages.clear();
            s.variants.clear();
            s.find = None;
        }
        for conv in trashed.iter().rev() {
            s.trash.insert(0, conv.clone());
        }
        if let Some(search) = s.search.as_mut() {
            search.hits.retain(|h| !gone.contains(&h.conversation_id));
        }
    });
    if !gone.is_empty() {
        let text = match trashed.as_slice() {
            [one] => format!("Gelöscht: „{}“", crate::privacy::reveal(&c, &one.id, &one.title)),
            many => format!("{} Chats gelöscht", many.len()),
        };
        c.notice_with(NoticeLevel::Info, text, Some(NoticeAction { label: "Rückgängig".into(), command: "chat.restore".into(), params: json!({"ids": gone}) }));
    }
    Ok(json!({"deleted": gone.len(), "ais_chat": ais_chat}))
}

fn restore(c: &Ctx, p: &Value) -> Result<Value> {
    let ids = ids(p)?;
    if ids.is_empty() {
        return Err(Error::invalid("id oder ids fehlt"));
    }
    let state = c.state();
    let mut back = Vec::new();
    for id in &ids {
        match state.trash.iter().find(|x| &x.id == id) {
            Some(conv) => back.push(Conversation { deleted_at: None, ..conv.clone() }),
            // Back already (a second „Rückgängig“).
            None if state.conversation(id).is_some() => {}
            None => return Err(Error::not_found("Chat nicht im Papierkorb")),
        }
    }
    for conv in &back {
        c.store(|st| st.set_deleted(&conv.id, None))?;
    }
    let restored: Vec<String> = back.iter().map(|x| x.id.clone()).collect();
    c.update(|s| {
        s.trash.retain(|x| !restored.contains(&x.id));
        s.conversations.extend(back);
        s.conversations.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.updated_at.cmp(&a.updated_at)));
    });
    Ok(json!({"restored": restored.len()}))
}

fn purge_command(c: &Ctx, p: &Value) -> Result<Value> {
    let ids = ids(p)?;
    if ids.is_empty() {
        return Err(Error::invalid("id oder ids fehlt"));
    }
    let state = c.state();
    if let Some(id) = ids.iter().find(|id| !state.trash.iter().any(|x| &x.id == *id)) {
        return Err(if state.conversation(id).is_some() {
            Error::invalid("Endgültig gelöscht wird nur aus dem Papierkorb. Lösche den Chat zuerst.")
        } else {
            Error::not_found("Chat nicht im Papierkorb")
        });
    }
    let forget = forget_notes(p);
    let mut notes = 0;
    for id in &ids {
        notes += purge(c, id, forget)?;
    }
    empty_log(c);
    Ok(json!({"purged": ids.len(), "notes_forgotten": notes}))
}

fn empty_trash(c: &Ctx, p: &Value) -> Result<Value> {
    let ids: Vec<String> = c.state().trash.iter().map(|x| x.id.clone()).collect();
    let forget = forget_notes(p);
    let mut notes = 0;
    for id in &ids {
        notes += purge(c, id, forget)?;
    }
    empty_log(c);
    Ok(json!({"purged": ids.len(), "notes_forgotten": notes}))
}

/// Chats longer than [`TRASH_DAYS`] days in the trash go for good (at start and hourly).
pub(crate) fn purge_expired(c: &Ctx) {
    let before = now_ms() - TRASH_DAYS * 24 * 3_600_000;
    let due: Vec<String> = c.state().trash.iter().filter(|x| x.deleted_at.is_some_and(|at| at < before)).map(|x| x.id.clone()).collect();
    for id in due {
        if let Err(e) = purge(c, &id, false) {
            log::warn!("Papierkorb leeren: {e}");
        }
    }
}

/// Deleted text also leaves the database's log (#310). If that has to wait, the hourly tidying
/// does it; the deletion itself is done either way.
fn empty_log(c: &Ctx) {
    if let Err(e) = c.store(|st| st.empty_log()) {
        log::warn!("Protokoll der Datenbank leeren: {e}");
    }
}

/// Once per database from before #310, in the background: rewrite the file without the text that
/// earlier versions deleted but did not overwrite. Saving waits for it meanwhile, nothing fails;
/// `delay` keeps it from holding up the start.
pub(crate) fn sweep(c: &Ctx, delay: std::time::Duration) {
    if !matches!(c.store(|st| st.needs_sweep()), Ok(true)) {
        return;
    }
    let ctx = c.clone();
    c.spawn(async move {
        tokio::time::sleep(delay).await;
        let done = tokio::task::spawn_blocking(move || ctx.store(|st| st.sweep())).await;
        if let Ok(Err(e)) = done {
            log::warn!("Reste gelöschter Inhalte entfernen (nächster Versuch beim nächsten Start): {e}");
        }
    });
}

/// What tools returned more than [`TOOL_RESULT_DAYS`] days ago goes for good (#287, at start and
/// hourly), in every chat, also in the archive and the trash: the text, the connector's pictures
/// and what a view showed. Messages, answers, documents and notes stay.
pub(crate) fn expire_tool_results(c: &Ctx) {
    let before = now_ms() - TOOL_RESULT_DAYS * 24 * 3_600_000;
    let expired = match c.store(|st| st.expire_tool_results(before)) {
        Ok(e) => e,
        Err(e) => {
            log::warn!("Alte Werkzeugergebnisse löschen: {e}");
            return;
        }
    };
    // Also for what was deleted elsewhere since the last time (documents, project files, notes).
    empty_log(c);
    if expired.is_empty() {
        return;
    }
    let dirs = [c.0.attachments_dir.clone(), crate::temporary::attachments_dir(c)];
    for path in expired.iter().flat_map(|(_, lost)| lost).filter_map(|a| a.local_path.as_deref()).map(PathBuf::from) {
        if in_one_of(&path, &dirs) {
            let _ = std::fs::remove_file(&path);
        }
    }
    // The open chat shows it at once.
    let now: std::collections::HashMap<String, aiscraft_core::Message> = expired.into_iter().map(|(m, _)| (m.id.clone(), m)).collect();
    if c.state().messages.iter().any(|m| now.contains_key(&m.id)) {
        c.update(|s| {
            for m in s.messages.iter_mut() {
                if let Some(n) = now.get(&m.id) {
                    *m = n.clone();
                }
            }
        });
    }
}

/// Remove one chat entirely; returns how many memory notes were forgotten with it.
fn purge(c: &Ctx, id: &str, forget_notes: bool) -> Result<usize> {
    crate::chat::stop(c, id);
    let messages = c.store(|st| st.all_messages(id))?;
    // Copies of its files (attached and generated), only those in the attachments folder: a
    // path from the database is never trusted blindly.
    let dirs = [c.0.attachments_dir.clone(), crate::temporary::attachments_dir(c)];
    for path in messages.iter().flat_map(|m| &m.attachments).filter_map(|a| a.local_path.as_deref()).map(PathBuf::from) {
        if in_one_of(&path, &dirs) {
            let _ = std::fs::remove_file(&path);
        }
    }
    let mut forgotten = Vec::new();
    if forget_notes {
        let ids: std::collections::HashSet<&str> = messages.iter().map(|m| m.id.as_str()).collect();
        for note in c.state().memory.iter().filter(|n| !n.archived && n.source_message_id.as_deref().is_some_and(|s| ids.contains(s))) {
            let note = aiscraft_core::MemoryNote { archived: true, ..note.clone() };
            c.store(|st| st.save_memory(&note))?;
            forgotten.push(note.id);
        }
    }
    c.store(|st| st.delete_conversation(id))?;
    crate::privacy::forget(c, id);
    crate::sandbox::forget(c, id);
    crate::tasks::forget(c, id);
    let id = id.to_string();
    c.update(|s| {
        s.trash.retain(|x| x.id != id);
        s.conversations.retain(|x| x.id != id);
        for n in s.memory.iter_mut().filter(|n| forgotten.contains(&n.id)) {
            n.archived = true;
        }
        for a in s.artifacts.iter_mut().filter(|a| a.conversation_id.as_deref() == Some(id.as_str())) {
            a.conversation_id = None;
        }
    });
    Ok(forgotten.len())
}

/// A copy of a chat with the messages of its shown branch (#123): to try another direction
/// without losing the first. The copy is local only (no AIS.chat id), keeps project, service,
/// model, persona and sources, gets its own copies of attached files (so deleting one chat for
/// good never takes the other's files) and the „Namen schützen“ mapping, and opens.
async fn duplicate(c: Ctx, p: Value) -> Result<Value> {
    let state = c.state();
    let id = opt_str(&p, "id").or_else(|| state.current.clone()).ok_or_else(|| Error::invalid("Welcher Chat? Öffne einen Chat oder gib id an."))?;
    let Some(src) = state.conversation(&id).cloned() else {
        return Err(if state.trash.iter().any(|x| x.id == id) {
            Error::invalid("Der Chat liegt im Papierkorb. Stelle ihn zuerst wieder her.")
        } else {
            Error::not_found("Chat nicht gefunden")
        });
    };
    drop(state);
    if src.temporary {
        return Err(Error::invalid("Ein temporärer Chat lässt sich nicht duplizieren: er wird nicht gespeichert."));
    }
    let messages = c.store(|st| st.messages(&id))?;
    let new = crate::new_id();
    let now = now_ms();
    let title: String = format!("{} (Kopie)", src.title).chars().take(200).collect();
    let conv = Conversation {
        id: new.clone(),
        title,
        created_at: now,
        updated_at: now,
        pinned: false,
        remote_id: None,
        temporary: false,
        archived: false,
        deleted_at: None,
        ..src
    };
    // The mapping first: the copy's title and messages hold its placeholders.
    let mapping = crate::privacy::mapping(&c, &id);
    crate::privacy::save_mapping(&c, &new, &mapping)?;
    let dir = c.0.attachments_dir.clone();
    c.store(|st| st.save_conversation(&conv))?;
    for m in &messages {
        let mut copy = aiscraft_core::Message { id: crate::new_id(), conversation_id: new.clone(), ..m.clone() };
        for a in &mut copy.attachments {
            a.local_path = a.local_path.as_deref().and_then(|path| copy_attachment(&dir, Path::new(path)));
        }
        c.store(|st| st.save_message(&copy))?;
    }
    c.update(|s| {
        s.conversations.push(conv.clone());
        s.conversations.sort_by(|a, b| b.pinned.cmp(&a.pinned).then(b.updated_at.cmp(&a.updated_at)));
    });
    crate::commands::chat_open(c.clone(), json!({"id": new})).await?;
    c.notice(NoticeLevel::Success, format!("Kopie angelegt: „{}“", crate::privacy::reveal(&c, &new, &conv.title)));
    Ok(json!({"id": new, "messages": messages.len()}))
}

/// A copy of an attached file next to it, under a new name; `None` when the file is not in the
/// attachments folder (a path from the database is never trusted blindly) or cannot be read.
fn copy_attachment(dir: &Path, path: &Path) -> Option<String> {
    if !in_one_of(path, std::slice::from_ref(&dir.to_path_buf())) {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    let ext = path.extension().and_then(|e| e.to_str()).map(|e| format!(".{e}")).unwrap_or_default();
    let to = dir.join(format!("{}{ext}", crate::new_id()));
    crate::disk::write_new(&to, &bytes, "Anhang").ok()?;
    Some(to.display().to_string())
}

/// Whether `path` lies directly in one of `dirs`.
fn in_one_of(path: &Path, dirs: &[PathBuf]) -> bool {
    path.parent().is_some_and(|parent| dirs.iter().any(|d| d.as_path() == parent))
}
