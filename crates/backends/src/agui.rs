//! Agents speaking the AG-UI protocol (#277, <https://ag-ui.com>): LangGraph, CrewAI, Mastra,
//! Pydantic AI, Google ADK, the Claude Agent SDK and others.
//!
//! One answer is one run: a `POST` of `RunAgentInput` (thread, messages, our tools) to the
//! agent's address, answered by server-sent events (`RUN_*`, `TEXT_MESSAGE_*`, `TOOL_CALL_*`,
//! `REASONING_*`, `STEP_*`, …). Tools we send are *frontend tools*: the agent asks for them with
//! `TOOL_CALL_*` and ends the run; the engine runs them (with its usual questions) and starts the
//! next run with the results as `tool` messages. Tool calls the agent runs itself come with a
//! `TOOL_CALL_RESULT` and are shown as activity only.
//!
//! Own serde-free mapping on `serde_json::Value` instead of the community Rust SDK (0.1.0,
//! unchanged since 2025-08): every field is optional to us, unknown events are skipped, sizes are
//! capped, nothing here can panic.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU64, Ordering};

use aiscraft_core::{
    AccountInfo, ActivityStep, BackendConfig, Capabilities, ChatRequest, Error, ModelInfo, Result, Role, StreamEvent, Usage, WebAccess, WebRead, WebSearch,
};
use futures::future::BoxFuture;
use serde_json::{Value, json};

use crate::http::{attributed, client, net_err, status_error};
use crate::sse::event_stream;
use crate::{Backend, EventStream};

/// The one "model" of an agent: the agent decides itself which model it uses.
pub const AGENT_MODEL: &str = "agent";
/// Most activity steps kept for one answer.
const MAX_STEPS: usize = 50;
/// Longest name of a step or tool shown, in characters.
const MAX_LABEL: usize = 120;

pub struct AgUi {
    config: BackendConfig,
    base: String,
    key: Option<String>,
    http: reqwest::Client,
}

impl AgUi {
    pub fn new(config: BackendConfig, base: String, key: Option<String>) -> Result<Self> {
        Ok(Self { config, base, key: key.filter(|k| !k.trim().is_empty()), http: client(true)? })
    }

    fn req(&self, method: reqwest::Method) -> reqwest::RequestBuilder {
        let r = attributed(self.http.request(method, &self.base), &self.base);
        match &self.key {
            Some(k) => r.bearer_auth(k.trim()),
            None => r,
        }
    }
}

/// A run id unique within this process and across restarts (time + counter).
fn run_id() -> String {
    static N: AtomicU64 = AtomicU64::new(0);
    let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    format!("run-{ms}-{}", N.fetch_add(1, Ordering::Relaxed))
}

/// The user's content: plain text, or text and image parts when pictures are attached.
fn user_content(m: &aiscraft_core::Message) -> Value {
    let text = crate::anthropic::text_with_files(m);
    let images: Vec<Value> = m
        .attachments
        .iter()
        .filter_map(|a| a.data_base64.as_ref().map(|d| json!({"type": "image", "source": {"type": "data", "value": d, "mimeType": a.mime}})))
        .collect();
    if images.is_empty() {
        return json!(text);
    }
    let mut parts = vec![json!({"type": "text", "text": text})];
    parts.extend(images);
    Value::Array(parts)
}

/// The `RunAgentInput` of one run.
pub fn body(req: &ChatRequest, run_id: &str) -> Value {
    let mut messages = Vec::new();
    if let Some(s) = req.system.as_deref().filter(|s| !s.trim().is_empty()) {
        messages.push(json!({"id": format!("{}-system", req.conversation_id), "role": "system", "content": s}));
    }
    for m in &req.messages {
        match m.role {
            Role::Tool => {
                let call_id = m.tool_result.as_ref().map(|r| r.call_id.clone()).unwrap_or_default();
                messages.push(json!({"id": m.id, "role": "tool", "toolCallId": call_id, "content": m.content}));
            }
            Role::Assistant if !m.tool_calls.is_empty() => {
                let calls: Vec<Value> = m
                    .tool_calls
                    .iter()
                    .map(|c| json!({"id": c.id, "type": "function", "function": {"name": c.name, "arguments": c.arguments.to_string()}}))
                    .collect();
                let mut msg = json!({"id": m.id, "role": "assistant", "toolCalls": calls});
                if !m.content.is_empty()
                    && let Some(o) = msg.as_object_mut()
                {
                    o.insert("content".into(), json!(m.content));
                }
                messages.push(msg);
            }
            // The empty placeholder of the answer being written.
            Role::Assistant if m.content.is_empty() => {}
            Role::Assistant => messages.push(json!({"id": m.id, "role": "assistant", "content": m.content})),
            Role::User => messages.push(json!({"id": m.id, "role": "user", "content": user_content(m)})),
            Role::System => messages.push(json!({"id": m.id, "role": "system", "content": m.content})),
        }
    }
    let tools: Vec<Value> = req.tools.iter().map(|t| json!({"name": t.name, "description": t.description, "parameters": t.input_schema})).collect();
    json!({
        "threadId": req.conversation_id,
        "runId": run_id,
        "protocolVersion": "1.0",
        "state": {},
        "messages": messages,
        "tools": tools,
        "context": [],
        "forwardedProps": {},
    })
}

/// One tool call being streamed: name and arguments so far.
#[derive(Default)]
struct PendingCall {
    name: String,
    args: String,
    /// The agent ran it itself (a `TOOL_CALL_RESULT` came).
    answered: bool,
}

/// What one run has streamed so far.
#[derive(Default)]
pub struct RunState {
    /// The names of our (frontend) tools; only these are handed to the engine.
    ours: BTreeSet<String>,
    /// Tool calls by id, in the order they started.
    calls: BTreeMap<String, PendingCall>,
    order: Vec<String>,
    /// The call the last `TOOL_CALL_CHUNK` without id belongs to.
    last_call: Option<String>,
    /// Steps and the agent's own tool calls, shown as activity.
    steps: Vec<ActivityStep>,
    /// Text was streamed already (a later text message starts on a new paragraph).
    wrote: bool,
    /// The message the last text belonged to.
    message: Option<String>,
    finished: bool,
}

impl RunState {
    pub fn new(req: &ChatRequest) -> Self {
        Self { ours: req.tools.iter().map(|t| t.name.clone()).collect(), ..Default::default() }
    }

    fn text(&mut self, message_id: Option<&str>, delta: &str) -> Vec<StreamEvent> {
        if delta.is_empty() {
            return Vec::new();
        }
        let mut text = String::new();
        if let Some(id) = message_id
            && self.message.as_deref() != Some(id)
        {
            if self.wrote {
                text.push_str("\n\n");
            }
            self.message = Some(id.to_string());
        }
        text.push_str(delta);
        self.wrote = true;
        vec![StreamEvent::Delta { text }]
    }

    fn start_call(&mut self, id: &str, name: &str) -> Result<()> {
        if id.is_empty() {
            return Err(Error::protocol("Der Agent hat einen Werkzeugaufruf ohne Kennung gesendet"));
        }
        if !self.calls.contains_key(id) {
            if self.calls.len() >= MAX_STEPS {
                return Err(Error::protocol("Der Agent hat zu viele Werkzeuge auf einmal aufgerufen"));
            }
            self.order.push(id.to_string());
        }
        let call = self.calls.entry(id.to_string()).or_default();
        if !name.is_empty() {
            call.name = name.chars().take(MAX_LABEL).collect();
        }
        self.last_call = Some(id.to_string());
        Ok(())
    }

    fn call_args(&mut self, id: Option<&str>, delta: &str) -> Result<()> {
        let Some(id) = id.map(str::to_string).or_else(|| self.last_call.clone()) else {
            return Err(Error::protocol("Der Agent hat Werkzeug-Argumente ohne Aufruf gesendet"));
        };
        let Some(call) = self.calls.get_mut(&id) else {
            return Err(Error::protocol("Der Agent hat Argumente für einen unbekannten Werkzeugaufruf gesendet"));
        };
        if call.args.len() + delta.len() > crate::MAX_TOOL_ARGS {
            return Err(Error::protocol("Werkzeugaufruf zu groß"));
        }
        call.args.push_str(delta);
        Ok(())
    }

    /// A step of the agent's own work, shown as activity; the full list replaces the shown one.
    fn step(&mut self, label: &str, done: bool, failed: bool) -> Vec<StreamEvent> {
        let label: String = label.chars().take(MAX_LABEL).collect();
        if label.trim().is_empty() {
            return Vec::new();
        }
        if let Some(s) = self.steps.iter_mut().rev().find(|s| s.label == label && !s.done) {
            s.done = done;
            s.failed = failed;
        } else if self.steps.len() < MAX_STEPS {
            self.steps.push(ActivityStep { label, done, failed, ..Default::default() });
        } else {
            return Vec::new();
        }
        vec![StreamEvent::Activity { steps: self.steps.clone() }]
    }

    /// The end of the run: our tool calls the agent waits for, then the end.
    fn finish(&mut self, pending: Option<&[Value]>) -> Vec<StreamEvent> {
        self.finished = true;
        let wanted: Option<BTreeSet<&str>> = pending.map(|p| p.iter().filter_map(Value::as_str).collect());
        let mut out = Vec::new();
        for id in &self.order {
            let Some(call) = self.calls.get(id) else { continue };
            let asked = match &wanted {
                Some(w) => w.contains(id.as_str()),
                None => !call.answered,
            };
            if asked && self.ours.contains(&call.name) {
                out.push(StreamEvent::ToolCall { call: crate::tool_call(id.clone(), call.name.clone(), &call.args) });
            } else if asked {
                log::warn!("AG-UI: Agent wartet auf unbekanntes Werkzeug {}", call.name);
            }
        }
        out.push(StreamEvent::Done);
        out
    }

    /// Map one event of the stream to stream events.
    pub fn event(&mut self, data: &str) -> Result<Vec<StreamEvent>> {
        if self.finished {
            return Ok(Vec::new());
        }
        let v: Value = serde_json::from_str(data).map_err(|e| Error::protocol(format!("Antwort des Agenten nicht lesbar: {e}")))?;
        let s = |k: &str| v.get(k).and_then(Value::as_str);
        let delta = s("delta").unwrap_or("");
        // Work of a sub-agent is the agent's thinking, not its answer.
        let sub = s("subagentRunId").is_some();
        Ok(match s("type").unwrap_or("") {
            "TEXT_MESSAGE_START" => Vec::new(),
            "TEXT_MESSAGE_CONTENT" | "TEXT_MESSAGE_CHUNK" if sub => thinking(delta),
            "TEXT_MESSAGE_CONTENT" | "TEXT_MESSAGE_CHUNK" => self.text(s("messageId"), delta),
            "REASONING_MESSAGE_CONTENT" | "REASONING_MESSAGE_CHUNK" | "THINKING_TEXT_MESSAGE_CONTENT" => thinking(delta),
            "TOOL_CALL_START" if !sub => {
                self.start_call(s("toolCallId").unwrap_or(""), s("toolCallName").unwrap_or(""))?;
                Vec::new()
            }
            "TOOL_CALL_ARGS" if !sub => {
                self.call_args(s("toolCallId"), delta)?;
                Vec::new()
            }
            "TOOL_CALL_CHUNK" if !sub => {
                if let Some(id) = s("toolCallId").filter(|id| !self.calls.contains_key(*id) || s("toolCallName").is_some()) {
                    self.start_call(id, s("toolCallName").unwrap_or(""))?;
                }
                if !delta.is_empty() {
                    self.call_args(s("toolCallId"), delta)?;
                }
                Vec::new()
            }
            "TOOL_CALL_RESULT" if !sub => {
                let id = s("toolCallId").unwrap_or("");
                let name = match self.calls.get_mut(id) {
                    Some(call) => {
                        call.answered = true;
                        call.name.clone()
                    }
                    None => String::new(),
                };
                if name.is_empty() { Vec::new() } else { self.step(&format!("Werkzeug des Agenten: {name}"), true, false) }
            }
            "STEP_STARTED" => self.step(s("stepName").unwrap_or(""), false, false),
            "STEP_FINISHED" => self.step(s("stepName").unwrap_or(""), true, false),
            "RUN_ERROR" => {
                let msg: String = s("message").unwrap_or("unbekannter Fehler").chars().take(500).collect();
                return Err(Error::refused(format!("Der Agent meldet einen Fehler: {msg}")));
            }
            "RUN_FINISHED" => {
                let mut out = usage(v.get("usage"));
                let outcome = v.get("outcome");
                match outcome.and_then(|o| o.get("type")).and_then(Value::as_str) {
                    Some("interrupt") => {
                        let what: Vec<String> = outcome
                            .and_then(|o| o.get("interrupts"))
                            .and_then(Value::as_array)
                            .into_iter()
                            .flatten()
                            .filter_map(|i| i.get("message").or_else(|| i.get("reason")).and_then(Value::as_str))
                            .map(|m| m.chars().take(500).collect())
                            .take(5)
                            .collect();
                        let what = if what.is_empty() { String::new() } else { format!(": {}", what.join("; ")) };
                        out.push(StreamEvent::Delta {
                            text: format!("\n\n_(Der Agent wartet auf eine Rückfrage{what}. Solche Rückfragen kann AIS.ChatCraft noch nicht beantworten.)_"),
                        });
                        self.finished = true;
                        out.push(StreamEvent::Done);
                    }
                    Some("cancelled") => {
                        out.push(StreamEvent::Delta { text: "\n\n_(Der Agent hat den Lauf abgebrochen.)_".into() });
                        self.finished = true;
                        out.push(StreamEvent::Done);
                    }
                    _ => {
                        let pending = outcome.and_then(|o| o.get("pendingToolCallIds")).and_then(Value::as_array);
                        out.extend(self.finish(pending.map(Vec::as_slice)));
                    }
                }
                out
            }
            // RUN_STARTED, STATE_*, MESSAGES_SNAPSHOT, ACTIVITY_*, CUSTOM, RAW, sub-agent and
            // events of newer versions: nothing to show yet.
            _ => Vec::new(),
        })
    }
}

fn thinking(delta: &str) -> Vec<StreamEvent> {
    if delta.is_empty() { Vec::new() } else { vec![StreamEvent::Thinking { text: delta.to_string() }] }
}

/// Token use of a run (summed over the models the agent used).
fn usage(list: Option<&Value>) -> Vec<StreamEvent> {
    let Some(list) = list.and_then(Value::as_array).filter(|l| !l.is_empty()) else { return Vec::new() };
    let sum = |k: &str| list.iter().filter_map(|u| u.get(k).and_then(Value::as_u64)).fold(0u64, u64::saturating_add);
    vec![StreamEvent::Usage { usage: Usage { input_tokens: sum("inputTokens"), output_tokens: sum("outputTokens") } }]
}

impl Backend for AgUi {
    fn config(&self) -> &BackendConfig {
        &self.config
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            remote_history: false,
            uploads: false,
            system_prompt: true,
            vision: true,
            tools: true,
            tools_via_mcp: false,
            web: WebAccess::new(WebSearch::Off, WebRead::AppReader),
        }
    }

    /// AG-UI has no endpoint to ask who is signed in: the address must answer at all, and not
    /// with "not signed in". Agents take only `POST`, so 404/405 on `GET` count as reachable.
    fn check(&self) -> BoxFuture<'_, Result<AccountInfo>> {
        Box::pin(async move {
            let resp = self.req(reqwest::Method::GET).send().await.map_err(net_err)?;
            let code = resp.status().as_u16();
            if code == 401 || code == 403 {
                return Err(Error::auth("Der Agent lehnt die Anmeldung ab. Bitte den Schlüssel (Bearer-Token) prüfen."));
            }
            if resp.status().is_server_error() {
                return Err(status_error(resp, "Agent").await);
            }
            Ok(AccountInfo { display_name: None, detail: Some("AG-UI-Agent erreichbar".into()), expires: None, server_tools: vec![] })
        })
    }

    fn models(&self) -> BoxFuture<'_, Result<Vec<ModelInfo>>> {
        let name = self.config.name.clone();
        Box::pin(async move {
            Ok(vec![ModelInfo {
                id: AGENT_MODEL.into(),
                name,
                description: Some("Der Agent wählt sein Modell selbst".into()),
                vision: true,
                context_window: None,
            }])
        })
    }

    fn chat(&self, req: ChatRequest) -> BoxFuture<'_, Result<EventStream>> {
        Box::pin(async move {
            let resp = self
                .req(reqwest::Method::POST)
                .header(reqwest::header::ACCEPT, "text/event-stream")
                .json(&body(&req, &run_id()))
                .send()
                .await
                .map_err(net_err)?;
            if !resp.status().is_success() {
                return Err(status_error(resp, "Agent").await);
            }
            let mut state = RunState::new(&req);
            Ok(event_stream(resp, move |ev| state.event(&ev.data)))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use aiscraft_core::{Attachment, Message, ToolSpec};
    use futures::StreamExt;

    fn msg(id: &str, role: Role, content: &str) -> Message {
        Message {
            id: id.into(),
            conversation_id: "c".into(),
            role,
            content: content.into(),
            created_at: 0,
            model: None,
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
        }
    }

    fn request(messages: Vec<Message>, tools: &[&str]) -> ChatRequest {
        ChatRequest {
            conversation_id: "c1".into(),
            model: AGENT_MODEL.into(),
            system: Some("Sei kurz".into()),
            messages,
            tools: tools.iter().map(|n| ToolSpec { name: (*n).into(), description: "d".into(), input_schema: json!({"type": "object"}) }).collect(),
            tool_bridge: None,
            persona: None,
            web: false,
            effort: None,
        }
    }

    fn run(state: &mut RunState, events: &[Value]) -> Result<Vec<StreamEvent>> {
        let mut out = Vec::new();
        for e in events {
            out.extend(state.event(&e.to_string())?);
        }
        Ok(out)
    }

    /// The request: thread, run, system prompt, pictures as image parts, our tools, and a tool
    /// round (assistant `toolCalls` + `tool` message) the way AG-UI expects it.
    #[test]
    fn body_is_run_agent_input() {
        let mut u = msg("u1", Role::User, "Was ist das?");
        u.attachments.push(Attachment { name: "a.png".into(), mime: "image/png".into(), data_base64: Some("QUJD".into()), ..Default::default() });
        let mut call = msg("a1", Role::Assistant, "");
        call.tool_calls = vec![aiscraft_core::ToolCall { id: "t1".into(), name: "board_add".into(), arguments: json!({"x": 1}), outcome: None }];
        let mut tool = msg("r1", Role::Tool, "ok");
        tool.tool_result = Some(aiscraft_core::ToolResultInfo { call_id: "t1".into(), name: "board_add".into(), ..Default::default() });
        let b = body(&request(vec![u, call, tool, msg("a2", Role::Assistant, "")], &["board_add"]), "r-1");
        assert_eq!((b["threadId"].as_str(), b["runId"].as_str()), (Some("c1"), Some("r-1")));
        let m = b["messages"].as_array().unwrap();
        assert_eq!(m.len(), 4, "the empty placeholder is dropped: {m:?}");
        assert_eq!((m[0]["role"].as_str(), m[0]["content"].as_str()), (Some("system"), Some("Sei kurz")));
        assert_eq!(m[1]["content"][1], json!({"type": "image", "source": {"type": "data", "value": "QUJD", "mimeType": "image/png"}}));
        assert_eq!(m[2]["toolCalls"][0]["function"], json!({"name": "board_add", "arguments": "{\"x\":1}"}));
        assert!(m[2].get("content").is_none());
        assert_eq!((m[3]["role"].as_str(), m[3]["toolCallId"].as_str(), m[3]["id"].as_str()), (Some("tool"), Some("t1"), Some("r1")));
        assert_eq!(b["tools"][0], json!({"name": "board_add", "description": "d", "parameters": {"type": "object"}}));
        assert!(b["context"].is_array() && b["state"].is_object());
    }

    /// Text in two messages, thinking, steps, token use and the end.
    #[test]
    fn text_thinking_steps_and_usage() {
        let mut st = RunState::new(&request(vec![], &[]));
        let out = run(
            &mut st,
            &[
                json!({"type": "RUN_STARTED", "threadId": "c1", "runId": "r"}),
                json!({"type": "STEP_STARTED", "stepName": "planen"}),
                json!({"type": "REASONING_MESSAGE_CONTENT", "messageId": "x", "delta": "Hm"}),
                json!({"type": "TEXT_MESSAGE_START", "messageId": "m1", "role": "assistant"}),
                json!({"type": "TEXT_MESSAGE_CONTENT", "messageId": "m1", "delta": "Hallo"}),
                json!({"type": "TEXT_MESSAGE_END", "messageId": "m1"}),
                json!({"type": "STEP_FINISHED", "stepName": "planen"}),
                json!({"type": "TEXT_MESSAGE_CHUNK", "messageId": "m2", "delta": "Welt"}),
                json!({"type": "TEXT_MESSAGE_CONTENT", "messageId": "s", "delta": "intern", "subagentRunId": "sub"}),
                json!({"type": "STATE_DELTA", "delta": []}),
                json!({"type": "SOMETHING_NEW"}),
                json!({"type": "RUN_FINISHED", "threadId": "c1", "runId": "r", "usage": [{"inputTokens": 3, "outputTokens": 4}, {"inputTokens": 1}]}),
                json!({"type": "TEXT_MESSAGE_CONTENT", "messageId": "m3", "delta": "nach dem Ende"}),
            ],
        )
        .unwrap();
        let open = ActivityStep { label: "planen".into(), ..Default::default() };
        let done = ActivityStep { label: "planen".into(), done: true, ..Default::default() };
        assert_eq!(
            out,
            vec![
                StreamEvent::Activity { steps: vec![open] },
                StreamEvent::Thinking { text: "Hm".into() },
                StreamEvent::Delta { text: "Hallo".into() },
                StreamEvent::Activity { steps: vec![done] },
                StreamEvent::Delta { text: "\n\nWelt".into() },
                StreamEvent::Thinking { text: "intern".into() },
                StreamEvent::Usage { usage: Usage { input_tokens: 4, output_tokens: 4 } },
                StreamEvent::Done,
            ]
        );
    }

    /// Our tools go to the engine at the end of the run; tools the agent ran itself (with a
    /// result) are activity, unknown tools nothing. Bad arguments are marked, not run.
    #[test]
    fn frontend_tool_calls_reach_the_engine() {
        let mut st = RunState::new(&request(vec![], &["board_add", "doc_write"]));
        let out = run(
            &mut st,
            &[
                json!({"type": "TOOL_CALL_START", "toolCallId": "s1", "toolCallName": "web_search"}),
                json!({"type": "TOOL_CALL_ARGS", "toolCallId": "s1", "delta": "{}"}),
                json!({"type": "TOOL_CALL_END", "toolCallId": "s1"}),
                json!({"type": "TOOL_CALL_RESULT", "messageId": "m", "toolCallId": "s1", "content": "…"}),
                json!({"type": "TOOL_CALL_START", "toolCallId": "t1", "toolCallName": "board_add"}),
                json!({"type": "TOOL_CALL_ARGS", "toolCallId": "t1", "delta": "{\"text\":"}),
                json!({"type": "TOOL_CALL_ARGS", "toolCallId": "t1", "delta": "\"Igel\"}"}),
                json!({"type": "TOOL_CALL_END", "toolCallId": "t1"}),
                json!({"type": "TOOL_CALL_CHUNK", "toolCallId": "t2", "toolCallName": "doc_write", "delta": "{kaputt"}),
                json!({"type": "TOOL_CALL_START", "toolCallId": "t3", "toolCallName": "rm_rf"}),
                json!({"type": "RUN_FINISHED", "threadId": "c1", "runId": "r"}),
            ],
        )
        .unwrap();
        let StreamEvent::Activity { steps } = &out[0] else { panic!("{out:?}") };
        assert_eq!((steps[0].label.as_str(), steps[0].done), ("Werkzeug des Agenten: web_search", true));
        let calls: Vec<_> = out.iter().filter_map(|e| if let StreamEvent::ToolCall { call } = e { Some(call) } else { None }).collect();
        assert_eq!(calls.len(), 2, "{out:?}");
        assert_eq!((calls[0].id.as_str(), calls[0].name.as_str(), &calls[0].arguments), ("t1", "board_add", &json!({"text": "Igel"})));
        assert_eq!(calls[1].name, "doc_write");
        assert!(calls[1].arguments.get("_invalid_json").is_some());
        assert_eq!(out.last(), Some(&StreamEvent::Done));

        // `pendingToolCallIds` names exactly the calls the agent waits for.
        let mut st = RunState::new(&request(vec![], &["board_add"]));
        let out = run(
            &mut st,
            &[
                json!({"type": "TOOL_CALL_START", "toolCallId": "a", "toolCallName": "board_add"}),
                json!({"type": "TOOL_CALL_START", "toolCallId": "b", "toolCallName": "board_add"}),
                json!({"type": "RUN_FINISHED", "threadId": "c1", "runId": "r", "outcome": {"type": "success", "pendingToolCallIds": ["b"]}}),
            ],
        )
        .unwrap();
        let ids: Vec<_> = out.iter().filter_map(|e| if let StreamEvent::ToolCall { call } = e { Some(call.id.as_str()) } else { None }).collect();
        assert_eq!(ids, ["b"]);
    }

    /// Errors, interrupts and hostile input: a German message, never a panic.
    #[test]
    fn errors_interrupts_and_hostile_input() {
        let mut st = RunState::new(&request(vec![], &[]));
        let e = st.event(&json!({"type": "RUN_ERROR", "message": "Kein Kontingent"}).to_string()).unwrap_err();
        assert_eq!(e.message, "Der Agent meldet einen Fehler: Kein Kontingent");

        let mut st = RunState::new(&request(vec![], &[]));
        let out = st
            .event(
                &json!({"type": "RUN_FINISHED", "threadId": "c", "runId": "r", "outcome": {"type": "interrupt", "interrupts": [{"id": "i", "reason": "approval", "message": "Mail senden?"}]}})
                    .to_string(),
            )
            .unwrap();
        let StreamEvent::Delta { text } = &out[0] else { panic!("{out:?}") };
        assert!(text.contains("Rückfrage: Mail senden?"), "{text}");
        assert_eq!(out.last(), Some(&StreamEvent::Done));

        let mut st = RunState::new(&request(vec![], &["x"]));
        assert!(st.event("nicht json").is_err());
        assert!(st.event(&json!({"type": "TOOL_CALL_ARGS", "toolCallId": "nie", "delta": "{}"}).to_string()).is_err());
        assert!(st.event(&json!({"type": "TOOL_CALL_ARGS", "delta": "{}"}).to_string()).is_err());
        assert!(st.event(&json!({"type": "TOOL_CALL_START", "toolCallId": "", "toolCallName": "x"}).to_string()).is_err());
        for hostile in [json!(null), json!([]), json!({"type": 5}), json!({"type": "TOOL_CALL_RESULT"}), json!({"type": "STEP_STARTED", "stepName": 3})] {
            assert!(st.event(&hostile.to_string()).unwrap_or_default().is_empty(), "{hostile}");
        }
        st.event(&json!({"type": "TOOL_CALL_START", "toolCallId": "big", "toolCallName": "x"}).to_string()).unwrap();
        let huge = "a".repeat(crate::MAX_TOOL_ARGS + 1);
        assert!(st.event(&json!({"type": "TOOL_CALL_ARGS", "toolCallId": "big", "delta": huge}).to_string()).is_err());
        let mut st = RunState::new(&request(vec![], &[]));
        for i in 0..MAX_STEPS {
            st.event(&json!({"type": "TOOL_CALL_START", "toolCallId": format!("c{i}"), "toolCallName": "x"}).to_string()).unwrap();
        }
        assert!(st.event(&json!({"type": "TOOL_CALL_START", "toolCallId": "zu-viel", "toolCallName": "x"}).to_string()).is_err());
    }

    /// A whole run over HTTP against a scripted AG-UI server: the request carries the bearer
    /// token and asks for SSE, the answer streams; 401 on the check is a sign-in error.
    #[tokio::test]
    async fn a_run_against_a_scripted_agent() {
        use std::sync::{Arc, Mutex};
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let seen = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen2 = seen.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let mut buf = Vec::new();
                let mut chunk = [0u8; 8192];
                loop {
                    let text = String::from_utf8_lossy(&buf).to_string();
                    if let Some((head, body)) = text.split_once("\r\n\r\n") {
                        let len = head
                            .lines()
                            .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                            .unwrap_or(0);
                        if body.len() >= len {
                            break;
                        }
                    }
                    let n = sock.read(&mut chunk).await.unwrap_or(0);
                    if n == 0 {
                        break;
                    }
                    buf.extend_from_slice(&chunk[..n]);
                }
                let req = String::from_utf8_lossy(&buf).to_string();
                seen2.lock().unwrap().push(req.clone());
                let (status, ctype, body) = if req.starts_with("POST") {
                    let events = [
                        json!({"type": "RUN_STARTED", "threadId": "c1", "runId": "r"}),
                        json!({"type": "TEXT_MESSAGE_START", "messageId": "m1", "role": "assistant"}),
                        json!({"type": "TEXT_MESSAGE_CONTENT", "messageId": "m1", "delta": "Guten "}),
                        json!({"type": "TEXT_MESSAGE_CONTENT", "messageId": "m1", "delta": "Tag"}),
                        json!({"type": "TEXT_MESSAGE_END", "messageId": "m1"}),
                        json!({"type": "RUN_FINISHED", "threadId": "c1", "runId": "r"}),
                    ];
                    ("200 OK", "text/event-stream", events.iter().map(|e| format!("data: {e}\n\n")).collect::<String>())
                } else if req.contains("authorization: Bearer falsch") || req.contains("authorization: bearer falsch") {
                    ("401 Unauthorized", "text/plain", "nein".to_string())
                } else {
                    ("405 Method Not Allowed", "text/plain", String::new())
                };
                let head = format!("HTTP/1.1 {status}\r\ncontent-type: {ctype}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                let _ = sock.write_all(head.as_bytes()).await;
                let _ = sock.write_all(body.as_bytes()).await;
            }
        });
        let base = format!("http://{addr}/agent");
        let config = |n: &str| BackendConfig {
            id: "g".into(),
            name: n.into(),
            kind: aiscraft_core::BackendKind::AgUi,
            base_url: base.clone(),
            default_model: None,
            send_context: true,
        };
        let agent = AgUi::new(config("Mein Agent"), base.clone(), Some("geheim".into())).unwrap();
        assert_eq!(agent.check().await.unwrap().detail.as_deref(), Some("AG-UI-Agent erreichbar"));
        assert_eq!(agent.models().await.unwrap()[0].name, "Mein Agent");
        let mut stream = agent.chat(request(vec![msg("u", Role::User, "Hallo")], &[])).await.unwrap();
        let mut text = String::new();
        let mut done = false;
        while let Some(ev) = stream.next().await {
            match ev.unwrap() {
                StreamEvent::Delta { text: t } => text.push_str(&t),
                StreamEvent::Done => done = true,
                _ => {}
            }
        }
        assert_eq!((text.as_str(), done), ("Guten Tag", true));
        let post = seen.lock().unwrap().iter().find(|r| r.starts_with("POST")).cloned().unwrap();
        let lower = post.to_ascii_lowercase();
        assert!(post.starts_with("POST /agent "), "{post}");
        assert!(lower.contains("authorization: bearer geheim") && lower.contains("accept: text/event-stream"), "{post}");
        assert!(post.contains("\"threadId\":\"c1\"") && post.contains("\"content\":\"Hallo\""), "{post}");

        let wrong = AgUi::new(config("X"), base.clone(), Some("falsch".into())).unwrap();
        assert_eq!(wrong.check().await.unwrap_err().kind, aiscraft_core::ErrorKind::Auth);
    }
}
