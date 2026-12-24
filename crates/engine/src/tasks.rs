//! Longer tasks in the background (as in Nod): a task gets its own chat and runs while the
//! person keeps talking; the result comes back to the chat it was started from as a compact card
//! (#69). While tasks, schedules and page watches run, a status line above the composer names
//! them instead of filling the chat with progress.

use aiscraft_core::{Conversation, Error, Message, Result, Role};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::{opt_str, req_str};
use crate::{Ctx, JobKind, NoticeAction, NoticeLevel, RunningJob, State, new_id, now_ms};

/// Where the task list is kept (settings key).
const KEY: &str = "tasks";
/// At most this many tasks are remembered; the oldest finished ones go first.
pub const MAX_TASKS: usize = 100;
/// Why a task that was running when AIS.ChatCraft ended is no longer running.
pub const ENDED_WITH_APP: &str = "Abgebrochen, weil AIS.ChatCraft beendet wurde.";

/// Where a task or a schedule's run stands (#196, Nod 0.10.8).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskStatus {
    /// AIS.ChatCraft works on it.
    Working,
    /// It waits for the person's yes or no.
    Waiting,
    Failed,
    Done,
}

impl TaskStatus {
    /// For people: „arbeitet“, „wartet auf dich“, „gescheitert“, „fertig“.
    pub fn label(self) -> &'static str {
        match self {
            TaskStatus::Working => "arbeitet",
            TaskStatus::Waiting => "wartet auf dich",
            TaskStatus::Failed => "gescheitert",
            TaskStatus::Done => "fertig",
        }
    }

    /// Finished one way or the other.
    pub fn finished(self) -> bool {
        matches!(self, TaskStatus::Failed | TaskStatus::Done)
    }
}

/// A task started with `task.start`, kept on disk so the list survives a restart (#196).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TaskRecord {
    /// The task's chat.
    pub id: String,
    pub title: String,
    /// The chat the result goes to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<String>,
    pub started_at: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<i64>,
    #[serde(default)]
    pub failed: bool,
    /// Why it failed, in one sentence.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// The result message in `origin`, which „Ergebnis“ jumps to.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub result: Option<String>,
}

/// Where a task stands: unfinished ones wait when an approval in their chat is open.
pub fn task_status(state: &State, t: &TaskRecord) -> TaskStatus {
    match (t.finished_at, t.failed) {
        (None, _) if state.approvals.iter().any(|a| a.conversation_id == t.id) => TaskStatus::Waiting,
        (None, _) => TaskStatus::Working,
        (Some(_), true) => TaskStatus::Failed,
        (Some(_), false) => TaskStatus::Done,
    }
}

/// Where a schedule stands: running (or waiting) while a run lives, failed when the last run
/// left an issue (#194), done after a run that went well; `None` before its first run.
pub fn schedule_status(state: &State, s: &crate::schedules::Schedule) -> Option<TaskStatus> {
    let chat = s.conversation_id.as_deref();
    let running = chat.is_some_and(|c| state.running.iter().any(|j| j.id == c && j.kind != JobKind::Task));
    if running {
        let waiting = chat.is_some_and(|c| state.approvals.iter().any(|a| a.conversation_id == c));
        return Some(if waiting { TaskStatus::Waiting } else { TaskStatus::Working });
    }
    if s.issue.is_some() {
        return Some(TaskStatus::Failed);
    }
    s.last_run.map(|_| TaskStatus::Done)
}

/// The tasks from disk. Tasks that were running when the app ended are failed now: their work
/// stopped with the app.
pub(crate) fn load(c: &Ctx) -> Vec<TaskRecord> {
    let mut all: Vec<TaskRecord> = c.store(|st| Ok(st.setting(KEY)?.and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default())).unwrap_or_default();
    let mut changed = false;
    for t in all.iter_mut().filter(|t| t.finished_at.is_none()) {
        t.finished_at = Some(now_ms());
        t.failed = true;
        t.error = Some(ENDED_WITH_APP.into());
        changed = true;
    }
    if changed && let Err(e) = c.store(|st| st.set_setting(KEY, &serde_json::to_value(&all)?)) {
        log::warn!("Aufgaben speichern: {e}");
    }
    all
}

/// Change the task list in state and on disk; keeps the newest, the oldest finished go first.
fn change(c: &Ctx, f: impl FnOnce(&mut Vec<TaskRecord>)) {
    let mut all = c.state().tasks.clone();
    f(&mut all);
    all.sort_by_key(|t| std::cmp::Reverse(t.started_at));
    while all.len() > MAX_TASKS {
        match all.iter().rposition(|t| t.finished_at.is_some()) {
            Some(i) => {
                all.remove(i);
            }
            None => break,
        }
    }
    if let Err(e) = c.store(|st| st.set_setting(KEY, &serde_json::to_value(&all)?)) {
        log::warn!("Aufgaben speichern: {e}");
    }
    c.update(|s| s.tasks = all);
}

/// A purged chat (#77) leaves no task behind, neither as the task's chat nor as the chat its
/// result went to.
pub(crate) fn forget(c: &Ctx, chat: &str) {
    if !c.state().tasks.iter().any(|t| t.id == chat || t.origin.as_deref() == Some(chat)) {
        return;
    }
    change(c, |all| {
        all.retain(|t| t.id != chat);
        for t in all.iter_mut().filter(|t| t.origin.as_deref() == Some(chat)) {
            t.origin = None;
            t.result = None;
        }
    });
}

/// One entry of `task.list`.
#[derive(Debug, Clone, Serialize)]
struct Entry {
    kind: &'static str,
    id: String,
    title: String,
    status: Option<TaskStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    detail: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    chat: Option<String>,
}

/// `task.list`: schedules first (by their next run), then tasks: unfinished ones, then the
/// finished ones, newest first.
pub(crate) fn list(c: &Ctx, _p: &Value) -> Result<Value> {
    let s = c.state();
    let now = now_ms();
    let mut schedules: Vec<_> = s.schedules.iter().map(|x| (x, crate::schedules::next_run(x, now))).collect();
    schedules.sort_by_key(|(x, next)| (!x.enabled || next.is_none(), next.unwrap_or(i64::MAX)));
    let mut out: Vec<Entry> = schedules
        .into_iter()
        .map(|(x, _)| Entry {
            kind: "schedule",
            id: x.id.clone(),
            title: x.title.clone(),
            status: schedule_status(&s, x),
            detail: x.issue.as_ref().map(|i| i.text.clone()),
            chat: x.conversation_id.clone(),
        })
        .collect();
    let mut tasks: Vec<&TaskRecord> = s.tasks.iter().collect();
    tasks.sort_by_key(|t| (task_status(&s, t).finished(), -t.started_at));
    out.extend(tasks.into_iter().map(|t| Entry {
        kind: "task",
        id: t.id.clone(),
        title: t.title.clone(),
        status: Some(task_status(&s, t)),
        detail: t.error.clone(),
        chat: Some(t.id.clone()),
    }));
    Ok(json!({ "entries": out }))
}

/// `task.open`: a finished task opens the chat its result went to, at the result; otherwise
/// (still running, waiting, or no result chat left) the task's own chat.
pub(crate) async fn open(c: Ctx, p: Value) -> Result<Value> {
    let id = req_str(&p, "id")?;
    let t = c.state().tasks.iter().find(|t| t.id == id).cloned().ok_or_else(|| Error::not_found("Aufgabe nicht gefunden"))?;
    let finished = task_status(&c.state(), &t).finished();
    if finished && let (Some(origin), Some(result)) = (t.origin.clone(), t.result.clone()) {
        let alive = c.state().conversations.iter().any(|x| x.id == origin);
        if alive {
            crate::commands::chat_open(c.clone(), json!({"id": origin})).await?;
            c.update(|s| s.focus_message = Some(result.clone()));
            return Ok(json!({"conversation": origin, "message": result}));
        }
    }
    crate::commands::chat_open(c.clone(), json!({"id": t.id})).await?;
    Ok(json!({"conversation": t.id}))
}

/// The last thing the person wrote in `chat`, for the language of a task's answer.
fn last_words(c: &Ctx, chat: &str) -> Option<String> {
    let s = c.state();
    let shown = (s.current.as_deref() == Some(chat)).then(|| s.messages.clone());
    let messages = match shown {
        Some(m) => m,
        None => c.store(|st| st.messages(chat)).ok()?,
    };
    let text = messages.iter().rev().find(|m| m.role == Role::User)?.content.trim().to_string();
    (!text.is_empty()).then(|| text.chars().take(200).collect())
}

/// The prompt a task starts with: it answers in the language the person wrote last (Nod 0.10.9),
/// even though this frame is German.
fn task_prompt(title: &str, instructions: &str, last: Option<&str>) -> String {
    let language = match last {
        Some(w) => format!(
            "\n\nAntworte in der Sprache, in der die Person zuletzt geschrieben hat, auch wenn dieser Rahmen deutsch ist. Ihre letzte Nachricht beginnt so: „{w}“"
        ),
        None => "\n\nAntworte in der Sprache des Auftrags.".to_string(),
    };
    format!("Aufgabe „{title}“:\n\n{instructions}\n\nArbeite die Aufgabe vollständig ab und schließe mit einem kurzen Ergebnis.{language}")
}

/// Label of the step that marks a task's result in the chat it came from; its detail is the
/// task's chat.
pub const TASK_RESULT: &str = "Aufgabe";

/// Shows a job in the status line while it lives.
pub(crate) struct Running {
    c: Ctx,
    id: String,
}

impl Running {
    pub(crate) fn start(c: &Ctx, id: &str, kind: JobKind, title: &str) -> Running {
        Self::start_for(c, id, kind, title, None)
    }

    /// `origin`: the chat a bot was asked from (#293).
    pub(crate) fn start_for(c: &Ctx, id: &str, kind: JobKind, title: &str, origin: Option<&str>) -> Running {
        let origin = origin.map(str::to_string);
        let job = RunningJob { id: id.to_string(), kind, title: title.chars().take(100).collect(), started_at: now_ms(), step: None, origin };
        c.update(|s| s.running.push(job));
        Running { c: c.clone(), id: id.to_string() }
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        let id = self.id.clone();
        self.c.update(|s| {
            if let Some(i) = s.running.iter().position(|j| j.id == id) {
                s.running.remove(i);
            }
        });
    }
}

/// A background job's answer changed: its open step becomes the job's step (#224). Only the
/// job's own chat counts; nothing changes when the step stays the same.
pub(crate) fn note_step(c: &Ctx, conv_id: &str, m: &Message) {
    if m.role != Role::Assistant || !c.state().running.iter().any(|j| j.id == conv_id) {
        return;
    }
    let step =
        m.activity.iter().rev().find(|s| !s.done).or_else(|| m.activity.last()).map(|s| s.label.chars().take(80).collect::<String>()).filter(|l| !l.is_empty());
    let id = conv_id.to_string();
    if c.state().running.iter().any(|j| j.id == id && j.step == step) {
        return;
    }
    c.update(move |s| {
        if let Some(j) = s.running.iter_mut().find(|j| j.id == id) {
            j.step = step;
        }
    });
}

/// A job that is still open, for the line below the chat (#224, Nod 0.10.17).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpenJob {
    /// The chat it works in, which a click opens.
    pub id: String,
    pub kind: JobKind,
    pub title: String,
    /// What it does right now, if known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// It waits for the person's yes or no.
    pub waiting: bool,
}

impl OpenJob {
    /// „Elternbrief prüfen · Webseite lesen“, or „… · wartet auf dich“.
    pub fn line(&self) -> String {
        match (&self.step, self.waiting) {
            (_, true) => format!("{} · wartet auf dich", self.title),
            (Some(step), false) => format!("{} · {step}", self.title),
            (None, false) => format!("{} · arbeitet …", self.title),
        }
    }
}

/// The open jobs: those that wait for the person first, then the others, newest first.
pub fn open_jobs(state: &State) -> Vec<OpenJob> {
    let mut jobs: Vec<(&RunningJob, bool)> = state.running.iter().map(|j| (j, state.approvals.iter().any(|a| a.conversation_id == j.id))).collect();
    jobs.sort_by_key(|(j, waiting)| (!*waiting, std::cmp::Reverse(j.started_at)));
    jobs.into_iter().map(|(j, waiting)| OpenJob { id: j.id.clone(), kind: j.kind, title: j.title.clone(), step: j.step.clone(), waiting }).collect()
}

/// `task.open_jobs`: what runs in the background right now, sorted as the line shows it.
pub(crate) fn open_jobs_cmd(c: &Ctx, _p: &Value) -> Result<Value> {
    Ok(json!({ "jobs": open_jobs(&c.state()) }))
}

/// The status line: „2 Aufgaben laufen · Elternbrief prüfen …“; `None` when nothing runs.
pub fn running_summary(jobs: &[RunningJob]) -> Option<String> {
    let first = jobs.first()?;
    let count = |k: JobKind| jobs.iter().filter(|j| j.kind == k).count();
    let mut parts = Vec::new();
    for (k, one, many) in [
        (JobKind::Task, "1 Aufgabe läuft", "Aufgaben laufen"),
        (JobKind::Schedule, "1 Zeitplan läuft", "Zeitpläne laufen"),
        (JobKind::Watch, "1 Beobachtung läuft", "Beobachtungen laufen"),
    ] {
        match count(k) {
            0 => {}
            1 => parts.push(one.to_string()),
            n => parts.push(format!("{n} {many}")),
        }
    }
    Some(format!("{} · {} …", parts.join(" · "), first.title))
}

/// A task's result as a compact card (#69).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TaskCard {
    /// The task's chat, which „Details“ opens.
    pub task_id: String,
    pub title: String,
    /// One line of the result.
    pub line: String,
    pub ok: bool,
}

/// The card for a message that is a task's result.
pub fn task_card(state: &State, m: &Message) -> Option<TaskCard> {
    let step = m.activity.iter().find(|s| s.label == TASK_RESULT)?;
    let task_id = step.detail.clone()?;
    let title = state.conversation(&task_id).map(|c| c.title.trim_start_matches("▶").trim().to_string()).unwrap_or_else(|| "Aufgabe".into());
    // The first line of the result that is not a heading.
    let heading = |l: &str| l.starts_with('#') || (l.starts_with("**") && l.ends_with("**"));
    let body = m
        .content
        .lines()
        .skip(1)
        .map(str::trim)
        .filter(|l| !l.is_empty() && !heading(l))
        .map(|l| l.trim_start_matches(['*', '-', '>', ' ']).trim())
        .find(|l| !l.is_empty());
    let mut line: String = body.unwrap_or("").chars().take(140).collect();
    if body.is_some_and(|b| b.chars().count() > 140) {
        line.push_str(" …");
    }
    Some(TaskCard { task_id, title, line, ok: !step.failed })
}

/// Text from a task's chat for the chat it came from (#55): the task chat's placeholders are its
/// own (`[S1]` there may be another pupil than `[S1]` here), so they become names first and are
/// protected again with the origin chat's mapping when protection is on there.
pub(crate) fn into_origin(c: &Ctx, task: &str, origin: &str, text: &str) -> String {
    let named = crate::privacy::reveal(c, task, text);
    let Some(conv) = c.state().conversation(origin).cloned() else { return named };
    match crate::privacy::Guard::for_conversation(c, &conv) {
        Some(mut g) => {
            let out = g.text(&named);
            g.finish(c);
            out
        }
        None => named,
    }
}

/// Start a task. Returns at once; the task reports back when it is done.
pub(crate) async fn start(c: Ctx, p: Value) -> Result<Value> {
    let title = req_str(&p, "title")?.trim().chars().take(100).collect::<String>();
    let instructions = req_str(&p, "instructions")?;
    if title.is_empty() || instructions.trim().is_empty() {
        return Err(Error::invalid("Titel und Auftrag dürfen nicht leer sein"));
    }
    let origin = opt_str(&p, "conversation").or_else(|| c.state().current.clone());
    let base = origin.as_deref().and_then(|id| c.state().conversation(id).cloned());
    let sel = c.state().selection.clone();
    let now = now_ms();
    let mut sources = base.as_ref().map(|b| b.sources.clone()).unwrap_or_else(|| sel.sources.clone());
    // No task inside a task: the history search stays, starting tasks does not apply here.
    sources.history = sources.history && sources.tools;
    // The model for background work (#198), else the model of the chat it comes from.
    let (backend_id, model_id) = c.state().background_model().unwrap_or_else(|| match &base {
        Some(b) => (b.backend_id.clone(), b.model_id.clone()),
        None => (sel.backend_id.clone(), sel.model_id.clone()),
    });
    let conv = Conversation {
        id: new_id(),
        title: format!("▶ {title}"),
        backend_id,
        model_id,
        project_id: base.as_ref().and_then(|b| b.project_id.clone()),
        created_at: now,
        updated_at: now,
        pinned: false,
        sources,
        persona: None,
        kind: Default::default(),
        remote_id: None,
        temporary: false,
        archived: false,
        deleted_at: None,
    };
    c.store(|st| st.save_conversation(&conv))?;
    let task_id = conv.id.clone();
    c.update(|s| {
        let pos = s.conversations.iter().position(|x| !x.pinned).unwrap_or(s.conversations.len());
        s.conversations.insert(pos, conv);
    });
    let ctx = c.clone();
    let tid = task_id.clone();
    let last = origin.as_deref().and_then(|o| last_words(&c, o));
    let record = TaskRecord {
        id: task_id.clone(),
        title: title.clone(),
        origin: origin.clone(),
        started_at: now,
        finished_at: None,
        failed: false,
        error: None,
        result: None,
    };
    change(&c, |all| all.push(record));
    // In the status line from now until the result is back.
    let running = Running::start(&c, &task_id, JobKind::Task, &title);
    c.spawn(async move {
        let _running = running;
        let prompt = task_prompt(&title, &instructions, last.as_deref());
        let out = crate::chat::send_background_boxed(ctx.clone(), tid.clone(), prompt).await;
        let (ok, text) = match out {
            // An answer without text failed (#196): the service's error stands on the message.
            Ok(v) if v.get("text").and_then(Value::as_str).is_none_or(|t| t.trim().is_empty()) => {
                let id = v.get("message_id").and_then(Value::as_str).unwrap_or("").to_string();
                let error = ctx
                    .store(|st| st.messages(&tid))
                    .ok()
                    .and_then(|all| all.into_iter().find(|m| m.id == id))
                    .and_then(|m| m.error)
                    .filter(|e| !e.trim().is_empty());
                (false, error.unwrap_or_else(|| "Die Antwort war leer.".to_string()))
            }
            Ok(v) => (true, v.get("text").and_then(Value::as_str).unwrap_or("").to_string()),
            Err(e) => (false, e.message),
        };
        let summary: String = text.chars().take(3000).collect();
        let mut result = None;
        if let Some(origin) = origin.clone() {
            let content = if ok {
                format!("**Aufgabe „{title}“ ist fertig.**\n\n{summary}")
            } else {
                format!("**Aufgabe „{title}“ ist gescheitert:** {summary}")
            };
            let (content, summary) = (into_origin(&ctx, &tid, &origin, &content), into_origin(&ctx, &tid, &origin, &summary));
            let mut m = aiscraft_core::Message {
                id: new_id(),
                conversation_id: origin.clone(),
                role: Role::Assistant,
                content,
                created_at: now_ms(),
                model: Some("Aufgabe".into()),
                attachments: vec![],
                activity: vec![],
                error: None,
                usage: None,
                tool_calls: vec![],
                tool_result: None,
                thinking: String::new(),
                citations: Vec::new(),
                retry: false,
                error_info: None,
            };
            // Shown as a compact card with „Details“ (#69).
            m.activity.push(aiscraft_core::ActivityStep {
                label: TASK_RESULT.into(),
                detail: Some(tid.clone()),
                done: true,
                failed: !ok,
                ..Default::default()
            });
            if !ok {
                m.error = Some(summary.clone());
            }
            let _ = ctx.store(|st| st.save_message(&m));
            result = Some(m.id.clone());
            ctx.update(|s| {
                if s.current.as_deref() == Some(&origin) {
                    s.messages.push(m);
                }
            });
        }
        let error = (!ok).then(|| text.lines().next().unwrap_or("").chars().take(300).collect::<String>());
        change(&ctx, |all| {
            if let Some(t) = all.iter_mut().find(|t| t.id == tid) {
                t.finished_at = Some(now_ms());
                t.failed = !ok;
                t.error = error;
                t.result = result;
            }
        });
        crate::inbox::notify(
            &ctx,
            if ok { NoticeLevel::Success } else { NoticeLevel::Error },
            "Aufgabe",
            &format!("„{title}“ {}", if ok { "ist fertig" } else { "ist gescheitert" }),
            Some(NoticeAction { label: "Öffnen".into(), command: "chat.open".into(), params: json!({"id": tid}) }),
        );
    });
    Ok(json!({"id": task_id}))
}
