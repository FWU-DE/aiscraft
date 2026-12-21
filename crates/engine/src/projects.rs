//! Projects (#146): a project („Mathe 7b“, „Projektwoche Klima“) groups chats that share
//!
//! - **instructions** (Klassenstufe, Lehrplan, Ton): the system prompt of every chat in the
//!   project (`chat.rs`, `system_prompt_for`). Services without a system prompt (AIS.chat, also
//!   with an assistant, character or learning scenario, whose own prompt stays on the server)
//!   get them at the top of the first message, once and again after a change, only when the
//!   person agreed to that in „Quellen“ (`Sources::inline`); otherwise the chat says that they
//!   do not go along (`conversation.rs`, `context_notice`).
//! - **files** (the project's knowledge, #32, `knowledge.rs`): copied into
//!   `<data>/attachments/projekte` through `disk.rs`, their text extracted on the device and read
//!   back from the store for every request; never the file's bytes in the database.
//! - **class lists** for „Namen schützen“ (#55): the lists the project names (owner's decision on
//!   #146, `privacy.project_lists`) and the lists imported only for it; every chat in the project
//!   protects their names automatically (`privacy::active`), unless the person switched protection
//!   off for that chat. Choosing the lists is a `privacy.*` command, so outside programs (the MCP
//!   server) cannot weaken the protection through `project.*`.
//!
//! Deleting a project keeps its chats (they are the person's work; they leave the project, as in
//! LibreChat and Open WebUI) and removes the project's files from the store and the data folder.
//! Class lists imported only for it become lists for all chats: their names may sit in memory
//! notes and older answers, so dropping them would let those names out (privacy first).

use aiscraft_core::{Error, Project, Result};
use serde_json::{Value, json};

use crate::commands::{CommandSpec, opt_str, req_str};
use crate::{Ctx, NoticeLevel, new_id, now_ms};

/// Projects at most.
const MAX_PROJECTS: usize = 500;
/// Characters of a project's name.
const MAX_NAME: usize = 120;
/// Characters of a project's instructions.
const MAX_INSTRUCTIONS: usize = 20_000;

pub(crate) static COMMANDS: &[CommandSpec] = &[
    CommandSpec {
        id: "project.create",
        label: "Neues Projekt",
        group: "Projekte",
        shortcut: None,
        params: "name: string, instructions?: string (Klassenstufe, Lehrplan, Ton; gehen in jedem Chat des Projekts mit). Klassenlisten: privacy.project_lists",
        palette: true,
        run: |c, p| Box::pin(create(c, p)),
    },
    CommandSpec {
        id: "project.update",
        label: "Projekt bearbeiten",
        group: "Projekte",
        shortcut: None,
        params: "id: string, name?: string, instructions?: string",
        palette: false,
        run: |c, p| Box::pin(update(c, p)),
    },
    CommandSpec {
        id: "project.list",
        label: "Projekte anzeigen",
        group: "Projekte",
        shortcut: None,
        params: "Antwort: [{id, name, instructions, chats, files, class_lists: [{id, name, count}]}] (ohne Namen der Schülerinnen und Schüler)",
        palette: false,
        run: |c, _| Box::pin(async move { list(&c) }),
    },
    CommandSpec {
        id: "project.delete",
        label: "Projekt löschen",
        group: "Projekte",
        shortcut: None,
        params: "id: string. Die Chats bleiben und verlassen das Projekt; die Dateien des Projekts werden gelöscht",
        palette: false,
        run: |c, p| Box::pin(async move { delete(&c, &p) }),
    },
];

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

/// Save a project and show it.
pub(crate) fn put(c: &Ctx, project: Project) -> Result<()> {
    c.store(|st| st.save_project(&project))?;
    c.update(|s| {
        match s.projects.iter_mut().find(|x| x.id == project.id) {
            Some(x) => *x = project,
            None => s.projects.push(project),
        }
        s.projects.sort_by_key(|p| p.name.to_lowercase());
    });
    Ok(())
}

async fn create(c: Ctx, p: Value) -> Result<Value> {
    let name = clean_name(&req_str(&p, "name")?)?;
    if c.state().projects.len() >= MAX_PROJECTS {
        return Err(Error::invalid(format!("Höchstens {MAX_PROJECTS} Projekte")));
    }
    let project = Project {
        id: new_id(),
        name,
        instructions: clean_instructions(&opt_str(&p, "instructions").unwrap_or_default())?,
        created_at: now_ms(),
        class_lists: Vec::new(),
    };
    let id = project.id.clone();
    put(&c, project)?;
    Ok(json!({"id": id}))
}

async fn update(c: Ctx, p: Value) -> Result<Value> {
    let id = req_str(&p, "id")?;
    let mut project = c.state().projects.iter().find(|x| x.id == id).cloned().ok_or_else(|| Error::not_found("Projekt nicht gefunden"))?;
    if let Some(n) = opt_str(&p, "name").filter(|n| !n.trim().is_empty()) {
        project.name = clean_name(&n)?;
    }
    if let Some(i) = opt_str(&p, "instructions") {
        project.instructions = clean_instructions(&i)?;
    }
    put(&c, project)?;
    Ok(json!({}))
}

/// `project.list`: what the sidebar and agents need; class lists with name and size, never the
/// pupils' names.
fn list(c: &Ctx) -> Result<Value> {
    let s = c.state();
    let out: Vec<Value> = s
        .projects
        .iter()
        .map(|p| {
            let lists: Vec<Value> = s
                .privacy
                .lists
                .iter()
                .filter(|l| l.project_id.as_deref() == Some(p.id.as_str()) || p.class_lists.contains(&l.id))
                .map(|l| json!({"id": l.id, "name": l.name, "count": l.count, "only_here": l.project_id.is_some()}))
                .collect();
            json!({
                "id": p.id,
                "name": p.name,
                "instructions": p.instructions,
                "created_at": p.created_at,
                "chats": s.conversations.iter().filter(|x| x.project_id.as_deref() == Some(p.id.as_str()) && !x.temporary).count(),
                "files": s.project_files.iter().filter(|f| f.project_id == p.id).count(),
                "class_lists": lists,
            })
        })
        .collect();
    Ok(json!(out))
}

fn delete(c: &Ctx, p: &Value) -> Result<Value> {
    let id = req_str(p, "id")?;
    let s = c.state();
    if !s.projects.iter().any(|x| x.id == id) {
        return Err(Error::not_found("Projekt nicht gefunden"));
    }
    let files: Vec<String> = s.project_files.iter().filter(|f| f.project_id == id).map(|f| f.path.clone()).collect();
    drop(s);
    c.store(|st| st.delete_project(&id))?;
    // The copies in the data folder go with the project; only files in its own folder.
    let own = c.0.attachments_dir.join("projekte");
    let mut removed = 0;
    for f in &files {
        let path = std::path::Path::new(f);
        if path.starts_with(&own) && std::fs::remove_file(path).is_ok() {
            removed += 1;
        }
    }
    let widened = crate::privacy::project_deleted(c, &id)?;
    // Its link with KI-CollabHub goes, too (the project there stays).
    crate::hub_projects::forget(c, &id)?;
    c.update(|s| {
        s.projects.retain(|x| x.id != id);
        s.project_files.retain(|f| f.project_id != id);
        for conv in s.conversations.iter_mut().chain(s.trash.iter_mut()).filter(|x| x.project_id.as_deref() == Some(&id)) {
            conv.project_id = None;
        }
        if s.selection.project_id.as_deref() == Some(&id) {
            s.selection.project_id = None;
        }
    });
    if !widened.is_empty() {
        c.notice(
            NoticeLevel::Info,
            format!(
                "Klassenliste {} galt nur für das gelöschte Projekt und gilt jetzt für alle Chats, damit die Namen geschützt bleiben. In den Einstellungen unter „Namen schützen“ kannst du sie entfernen.",
                widened.iter().map(|n| format!("„{n}“")).collect::<Vec<_>>().join(", ")
            ),
        );
    }
    Ok(json!({"files_removed": removed, "class_lists_for_all": widened}))
}
