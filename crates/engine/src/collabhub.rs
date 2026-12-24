//! Teilen über KI-CollabHub (#269, Jan: „zum Teilen am liebsten Funktionen vom CollabHub
//! mitnutzen“). Instead of the own relay (`collab`), „Teilen“ hands a document or whiteboard to
//! the connected KI-CollabHub: its MCP tool `create` makes a copy there (a text from the
//! document's Markdown, a whiteboard from the board's notes, shapes and arrows), `share` gives it
//! to the team or a person, and the CollabHub view (`open`, an MCP App) shows it as a tab of the
//! side panel, where everyone edits it live. The local document stays as it was (a copy); which
//! CollabHub document belongs to it is kept in the settings (`collabhub.links`).
//!
//! Only on the person's own click: the share dialog says that the content then lies on the
//! CollabHub server. Everything that comes back from the server is untrusted: its id and link are
//! checked for shape, and what goes into the chat is marked as data, never the person's words.

use std::collections::BTreeMap;

use aiscraft_core::{ArtifactKind, Error, Result, Role, ToolView};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::{opt_str, req_str};
use crate::{ConnectorView, Ctx, NoticeLevel};

/// Settings key of the links between local documents and their CollabHub copies.
const LINKS_KEY: &str = "collabhub.links";
/// Most elements a whiteboard hands over at once (CollabHub's limit per call).
pub(crate) const MAX_BOARD_ELEMENTS: usize = 300;
/// Longest text handed over (CollabHub caps texts and element texts on its side, too).
const MAX_MARKDOWN: usize = 200_000;
const MAX_ELEMENT_TEXT: usize = 4000;

/// The CollabHub copy of a local document.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HubLink {
    /// The document's id at CollabHub.
    pub id: String,
    /// Where people open it in the browser.
    pub link: String,
    /// The connector it was shared through.
    pub connector: String,
    /// Shared with everyone in the team.
    #[serde(default)]
    pub team: bool,
    /// People it was shared with (their e-mail addresses, as typed).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub people: Vec<String>,
}

/// The links from the settings, into the state.
pub(crate) fn load(c: &Ctx) {
    let links = saved(c);
    c.update(|s| s.hub_links = links);
}

fn saved(c: &Ctx) -> BTreeMap<String, HubLink> {
    c.store(|st| st.setting(LINKS_KEY)).ok().flatten().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

fn save(c: &Ctx, links: &BTreeMap<String, HubLink>) -> Result<()> {
    let v = serde_json::to_value(links).map_err(|e| Error::invalid(e.to_string()))?;
    c.store(|st| st.set_setting(LINKS_KEY, &v))?;
    let links = links.clone();
    c.update(|s| s.hub_links = links);
    Ok(())
}

/// The tools a connector needs to be a KI-CollabHub.
const HUB_TOOLS: [&str; 3] = ["create", "share", "open"];

/// Whether a connector is a KI-CollabHub: its tools, and a name or address that says so.
pub(crate) fn is_hub(k: &ConnectorView) -> bool {
    HUB_TOOLS.iter().all(|n| k.tools.iter().any(|t| t.name == *n))
        && (k.name.to_lowercase().contains("collabhub") || k.target.to_lowercase().contains("collabhub") || k.tools.iter().any(|t| t.name == "board_edit"))
}

/// The KI-CollabHub among the connectors, for the share dialog (switched on or not).
pub fn hub_in(s: &crate::State) -> Option<&ConnectorView> {
    s.connectors.iter().filter(|k| is_hub(k)).max_by_key(|k| (k.enabled, k.status == "connected"))
}

/// Whether a kind of content can be shared through KI-CollabHub.
pub fn shareable(kind: ArtifactKind) -> bool {
    matches!(kind, ArtifactKind::Document | ArtifactKind::Board)
}

/// The connected KI-CollabHub: the one named, or the one [`hub_in`] picks, as everywhere else.
pub(crate) fn hub(c: &Ctx, id: Option<&str>) -> Result<ConnectorView> {
    let s = c.state();
    let found = match id {
        Some(i) => s.connectors.iter().filter(|k| is_hub(k)).find(|k| k.id == i),
        None => hub_in(&s),
    }
    .cloned();
    match found {
        Some(k) if k.enabled => Ok(k),
        Some(k) => Err(Error::invalid(format!("{} ist ausgeschaltet. Schalte den Konnektor unter Einstellungen › Konnektoren ein.", k.name))),
        None => Err(Error::not_found(
            "Kein KI-CollabHub verbunden. Verbinde ihn unter Einstellungen › Konnektoren › Zusammenarbeit › KI-CollabHub, dann geht Teilen.",
        )),
    }
}

/// `collabhub.status`: whether a CollabHub is connected and which documents are shared there.
pub(crate) async fn status(c: Ctx, _p: Value) -> Result<Value> {
    let hub = hub(&c, None).ok();
    Ok(json!({
        "connected": hub.as_ref().is_some_and(|k| k.status == "connected"),
        "connector": hub.as_ref().map(|k| k.id.clone()),
        "name": hub.as_ref().map(|k| k.name.clone()),
        "address": hub.as_ref().map(|k| k.target.clone()),
        "links": c.state().hub_links,
    }))
}

/// An id CollabHub gave: short, letters, digits, `-` and `_` only.
pub(crate) fn id_ok(id: &str) -> bool {
    !id.is_empty() && id.len() <= 64 && id.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_')
}

/// A link CollabHub gave: https, no spaces or quotes, not too long.
pub(crate) fn link_ok(link: &str) -> bool {
    link.starts_with("https://") && link.len() <= 500 && !link.chars().any(|ch| ch.is_whitespace() || ch.is_control() || "\"'<>`".contains(ch))
}

/// An e-mail address as typed, roughly checked (CollabHub checks it against its people).
fn email_ok(e: &str) -> bool {
    let e = e.trim();
    e.len() <= 200 && e.contains('@') && !e.starts_with('@') && !e.ends_with('@') && !e.chars().any(|ch| ch.is_whitespace() || ch.is_control())
}

/// Call a CollabHub tool; a failed call becomes an error with CollabHub's words (cut short).
pub(crate) async fn call(c: &Ctx, hub: &ConnectorView, tool: &str, args: Value, detail: String) -> Result<aiscraft_mcp::ToolResult> {
    // Matching skills and projects only reads, on its own and for no chat: nobody approved it.
    let (conv, why) = match tool {
        "skill_list" | "skill_get" | "project_list" => (String::new(), crate::action_log::Why::ReadOnly),
        _ => (c.state().current.clone().unwrap_or_default(), crate::action_log::Why::Approved),
    };
    let label = format!("{} · {tool}", hub.name);
    let client = match crate::tools::client(c, &hub.id).await {
        Ok(cl) => cl,
        Err(e) => {
            crate::action_log::tool(c, &conv, &label, detail, &why, "error");
            return Err(Error::network(format!("{} nicht erreichbar: {}", hub.name, e.message)));
        }
    };
    let res = client.call_tool(tool, args).await;
    let outcome = match &res {
        Ok(r) if !r.is_error => "ok",
        _ => "error",
    };
    crate::action_log::tool(c, &conv, &label, detail, &why, outcome);
    let res = res?;
    if res.is_error {
        let why: String = res.text().chars().filter(|ch| !ch.is_control()).take(300).collect();
        return Err(Error::invalid(format!("{}: {why}", hub.name)));
    }
    Ok(res)
}

/// The id and link in a result of `create` or `open` (`structuredContent`, else the JSON text).
fn id_and_link(res: &aiscraft_mcp::ToolResult) -> Result<(String, String)> {
    let from_text = serde_json::from_str::<Value>(res.text().trim()).ok();
    let pick = |k: &str| {
        res.structured_content
            .as_ref()
            .and_then(|v| v.get(k))
            .and_then(Value::as_str)
            .or_else(|| from_text.as_ref().and_then(|v| v.get(k)).and_then(Value::as_str))
            .map(str::to_string)
    };
    let id = pick("id").filter(|i| id_ok(i)).ok_or_else(|| Error::invalid("KI-CollabHub hat keine gültige Kennung zurückgegeben"))?;
    let link = pick("link").filter(|l| link_ok(l)).ok_or_else(|| Error::invalid("KI-CollabHub hat keinen gültigen Link zurückgegeben"))?;
    Ok((id, link))
}

/// What a local document becomes at CollabHub: the arguments of `create`, and what did not fit.
pub(crate) fn create_args(kind: ArtifactKind, title: &str, state: &[u8], team: bool) -> Result<(Value, Vec<String>)> {
    let title: String = title.chars().filter(|ch| !ch.is_control()).take(200).collect();
    let title = if title.trim().is_empty() { "Ohne Titel".to_string() } else { title };
    match kind {
        ArtifactKind::Document => {
            let text = crate::artifacts::artifact_text(kind, state)?;
            let mut left_out = Vec::new();
            let markdown: String = text.chars().take(MAX_MARKDOWN).collect();
            if text.chars().count() > MAX_MARKDOWN {
                left_out.push(format!("Text nach {MAX_MARKDOWN} Zeichen"));
            }
            Ok((json!({"kind": "text", "title": title, "markdown": markdown, "fuer_alle": team}), left_out))
        }
        ArtifactKind::Board => {
            let board = aiscraft_board::Board::from_state(state).map_err(|e| Error::invalid(format!("Whiteboard nicht lesbar: {e}")))?;
            let (elements, left_out) = board_elements(&board.elements());
            Ok((json!({"kind": "board", "title": title, "elements": elements, "fuer_alle": team}), left_out))
        }
        ArtifactKind::Worksheet | ArtifactKind::H5p | ArtifactKind::App => Err(Error::invalid(
            "Arbeitsblätter, H5P-Inhalte und Lern-Apps lassen sich noch nicht über KI-CollabHub teilen. Über „Bereitstellen“ gibst du eine Kopie als Datei weiter.",
        )),
    }
}

/// CollabHub's colour names for the board's palette.
fn hub_color(c: &str) -> &'static str {
    match c {
        "yellow" => "gelb",
        "orange" => "orange",
        "red" | "pink" => "rot",
        "violet" => "lila",
        "blue" => "blau",
        "green" => "gruen",
        "gray" => "grau",
        _ => "schwarz",
    }
}

/// A ref for an element in one `create` call: CollabHub accepts letters, digits, `-` and `_`.
fn element_ref(id: &str) -> String {
    let r: String = id.chars().filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_').take(60).collect();
    format!("e{r}")
}

/// The board's elements as CollabHub's whiteboard elements (`board_edit` add): notes become
/// sticky notes, rectangles, ellipses and frames shapes, texts texts, arrows and lines connect
/// what they connected (else they keep their points). Drawings do not fit and are named.
pub(crate) fn board_elements(els: &[aiscraft_board::Element]) -> (Vec<Value>, Vec<String>) {
    use aiscraft_board::Kind;
    let mut out = Vec::new();
    let mut drawings = 0usize;
    let mut over = 0usize;
    let num = |v: f64| if v.is_finite() { (v * 10.0).round() / 10.0 } else { 0.0 };
    let text = |t: &str| t.chars().filter(|ch| *ch == '\n' || !ch.is_control()).take(MAX_ELEMENT_TEXT).collect::<String>();
    // Shapes first, so arrows find what they point to.
    let mut sorted: Vec<&aiscraft_board::Element> = els.iter().collect();
    sorted.sort_by_key(|e| e.kind.is_path());
    let mut placed = std::collections::HashSet::new();
    for e in sorted {
        if out.len() >= MAX_BOARD_ELEMENTS {
            over += 1;
            continue;
        }
        let color = hub_color(&e.color);
        let el = match e.kind {
            Kind::Note => {
                json!({"type": "sticky", "x": num(e.x), "y": num(e.y), "width": num(e.w), "height": num(e.h), "text": text(&e.text), "backgroundColor": color})
            }
            Kind::Rect | Kind::Frame => {
                json!({"type": "rectangle", "x": num(e.x), "y": num(e.y), "width": num(e.w), "height": num(e.h), "text": text(&e.text), "strokeColor": color})
            }
            Kind::Ellipse => {
                json!({"type": "ellipse", "x": num(e.x), "y": num(e.y), "width": num(e.w), "height": num(e.h), "text": text(&e.text), "strokeColor": color})
            }
            Kind::Text if !e.text.trim().is_empty() => json!({"type": "text", "x": num(e.x), "y": num(e.y), "text": text(&e.text), "strokeColor": color}),
            Kind::Text => continue,
            Kind::Arrow | Kind::Line => {
                let kind = if e.kind == Kind::Arrow { "arrow" } else { "line" };
                let bound = |end: &Option<String>| end.as_ref().filter(|id| placed.contains(id.as_str())).map(|id| element_ref(id));
                let mut a = json!({"type": kind, "x": num(e.x), "y": num(e.y), "strokeColor": color});
                let (start, end) = (bound(&e.from), bound(&e.to));
                if let Some(o) = a.as_object_mut() {
                    if !e.text.trim().is_empty() {
                        o.insert("text".into(), json!(text(&e.text)));
                    }
                    match (start, end) {
                        (None, None) => {
                            let pts: Vec<Value> = e.points.as_chunks::<2>().0.iter().take(200).map(|[x, y]| json!([num(*x), num(*y)])).collect();
                            if pts.len() < 2 {
                                continue;
                            }
                            o.insert("points".into(), Value::Array(pts));
                        }
                        (s, t) => {
                            if let Some(s) = s {
                                o.insert("start".into(), json!(s));
                            }
                            if let Some(t) = t {
                                o.insert("end".into(), json!(t));
                            }
                        }
                    }
                }
                a
            }
            Kind::Freehand => {
                drawings += 1;
                continue;
            }
        };
        let mut el = el;
        if let Some(o) = el.as_object_mut() {
            if o.get("text").and_then(Value::as_str).is_some_and(str::is_empty) {
                o.remove("text");
            }
            if !e.kind.is_path() {
                o.insert("ref".into(), json!(element_ref(&e.id)));
                placed.insert(e.id.as_str());
            }
        }
        out.push(el);
    }
    let mut left_out = Vec::new();
    if drawings > 0 {
        left_out.push(format!("{drawings} Freihand-Zeichnung{}", if drawings == 1 { "" } else { "en" }));
    }
    if over > 0 {
        left_out.push(format!("{over} weitere Element{} (höchstens {MAX_BOARD_ELEMENTS})", if over == 1 { "" } else { "e" }));
    }
    (out, left_out)
}

/// Put the view of a CollabHub result into the open chat as an entry with a view card, so it can
/// open as a side panel tab (`view.open`). `None` without an open chat.
fn post_view(c: &Ctx, hub: &ConnectorView, tool: &str, res: &aiscraft_mcp::ToolResult, text: &str) -> Option<String> {
    let s = c.state();
    let conv = s.current.clone().filter(|id| s.conversation(id).is_some())?;
    let resource = hub.tools.iter().find(|t| t.name == tool).and_then(|t| t.ui_resource.clone())?;
    drop(s);
    let extra = crate::tools::ForView::of_result(res);
    let mut m = crate::chat::plain_message(&conv, Role::Tool, text);
    m.tool_result = Some(aiscraft_core::ToolResultInfo {
        call_id: format!("collabhub-{}", m.id),
        name: format!("{} · Geteilt", hub.name),
        view: Some(ToolView { connector: hub.id.clone(), tool: tool.to_string(), resource, structured: extra.structured, meta: extra.meta, cancelled: None }),
        from_view: Some("share".into()),
        ..Default::default()
    });
    let id = m.id.clone();
    crate::chat::put_message(c, &conv, &m);
    Some(id)
}

/// Open the view in the side panel (`place` from the window: `panel` or `docked`), if it can.
async fn open_view(c: &Ctx, message: Option<String>, p: &Value) -> Value {
    let Some(message) = message else { return json!("none") };
    let place = match opt_str(p, "place").as_deref() {
        Some("panel") => "panel",
        Some("docked") => "docked",
        _ => return json!({"message": message}),
    };
    let mut params = json!({"message": message, "place": place});
    for k in ["theme", "styles"] {
        if let (Some(v), Some(o)) = (p.get(k), params.as_object_mut()) {
            o.insert(k.into(), v.clone());
        }
    }
    match crate::apps::open(c.clone(), params).await {
        Ok(v) => json!({"message": message, "shown_in": v.get("shown_in").cloned().unwrap_or(Value::Null)}),
        Err(e) => json!({"message": message, "error": e.message}),
    }
}

/// `collabhub.share`: hand the document to KI-CollabHub (once; later calls only share it further)
/// and show it there as a side panel tab.
pub(crate) async fn share(c: Ctx, p: Value) -> Result<Value> {
    let id = req_str(&p, "id")?;
    let a = crate::artifacts::get_artifact(&c, &id)?;
    let team = p.get("team").and_then(Value::as_bool);
    let email = opt_str(&p, "email").map(|e| e.trim().to_string()).filter(|e| !e.is_empty());
    if let Some(e) = &email
        && !email_ok(e)
    {
        return Err(Error::invalid("Das ist keine E-Mail-Adresse"));
    }
    let existing = c.state().hub_links.get(&id).cloned();
    let hub = hub(&c, existing.as_ref().map(|l| l.connector.as_str()))?;
    let mut left_out = Vec::new();
    // From a project linked with a project in KI-CollabHub: the copy goes straight in there (#283).
    let in_project = {
        let s = c.state();
        let project = crate::hub_projects::project_of(&s, a.project_id.as_deref(), a.conversation_id.as_deref());
        crate::hub_projects::linked(&s, project.as_deref(), &hub.id).cloned()
    };
    let mut put_into = None;
    let (mut link, res, tool) = match existing {
        Some(l) => {
            let res = call(&c, &hub, "open", json!({"id": l.id}), format!("„{}“ öffnen", a.title)).await?;
            (l, res, "open")
        }
        None => {
            let state = crate::artifacts::state_of(&c, &id)?;
            let (mut args, missing) = create_args(a.kind, &a.title, &state, team.unwrap_or(false))?;
            left_out = missing;
            if let (Some(pr), Some(o)) = (&in_project, args.as_object_mut()) {
                o.insert("projekt".into(), json!(pr.id));
                put_into = Some(pr.title.clone());
            }
            let res = call(&c, &hub, "create", args, format!("„{}“ anlegen", a.title)).await?;
            let (hub_id, hub_link) = id_and_link(&res)?;
            let l = HubLink { id: hub_id, link: hub_link, connector: hub.id.clone(), team: team.unwrap_or(false), people: Vec::new() };
            let mut all = saved(&c);
            all.insert(id.clone(), l.clone());
            save(&c, &all)?;
            (l, res, "create")
        }
    };
    // Further sharing: the team, a person.
    let team_change = team.filter(|t| *t != link.team);
    if team_change.is_some() || email.is_some() {
        let mut args = json!({"id": link.id});
        if let Some(o) = args.as_object_mut() {
            if let Some(t) = team_change {
                o.insert("fuer_alle".into(), json!(t));
            }
            if let Some(e) = &email {
                o.insert("email".into(), json!(e));
            }
        }
        let what = match (&email, team_change) {
            (Some(e), _) => format!("„{}“ mit {e} teilen", a.title),
            (None, Some(true)) => format!("„{}“ fürs Team freigeben", a.title),
            (None, _) => format!("„{}“ nicht mehr fürs Team", a.title),
        };
        call(&c, &hub, "share", args, what).await?;
        if let Some(t) = team_change {
            link.team = t;
        }
        if let Some(e) = email
            && !link.people.contains(&e)
        {
            link.people.push(e);
        }
        let mut all = saved(&c);
        all.insert(id.clone(), link.clone());
        save(&c, &all)?;
    }
    let who = match (link.team, link.people.len()) {
        (true, 0) => "für alle im Team".to_string(),
        (true, n) => format!("für alle im Team und {n} Person{}", if n == 1 { "" } else { "en" }),
        (false, 0) if put_into.is_some() => "für alle im Projekt".to_string(),
        (false, 0) => "nur für dich".to_string(),
        (false, n) => format!("mit {n} Person{}", if n == 1 { "" } else { "en" }),
    };
    let place = match &put_into {
        Some(t) => format!("{}, Projekt „{t}“", hub.name),
        None => hub.name.clone(),
    };
    let text = format!("„{}“ liegt in {place} ({who}): {} (Kennung {}). Die Fassung in AIS.ChatCraft bleibt als Kopie.", a.title, link.link, link.id);
    let message = if p.get("open").and_then(Value::as_bool) == Some(false) { None } else { post_view(&c, &hub, tool, &res, &text) };
    let shown = open_view(&c, message, &p).await;
    if !left_out.is_empty() {
        c.notice(NoticeLevel::Warning, format!("Nicht übernommen: {}.", left_out.join(", ")));
    }
    Ok(json!({"id": link.id, "link": link.link, "team": link.team, "people": link.people, "left_out": left_out, "view": shown, "hub_project": put_into}))
}

/// `collabhub.open`: the CollabHub copy of a document as a side panel tab.
pub(crate) async fn open(c: Ctx, p: Value) -> Result<Value> {
    let id = req_str(&p, "id")?;
    let link = c.state().hub_links.get(&id).cloned().ok_or_else(|| Error::not_found("Dieses Dokument ist nicht in KI-CollabHub geteilt"))?;
    let title = crate::artifacts::get_artifact(&c, &id).map(|a| a.title).unwrap_or_default();
    let hub = hub(&c, Some(&link.connector))?;
    let res = call(&c, &hub, "open", json!({"id": link.id}), format!("„{title}“ öffnen")).await?;
    let text = format!("„{title}“ in {}: {} (Kennung {}).", hub.name, link.link, link.id);
    let message = post_view(&c, &hub, "open", &res, &text);
    let shown = open_view(&c, message, &p).await;
    Ok(json!({"id": link.id, "link": link.link, "view": shown}))
}

/// `collabhub.unlink`: forget the CollabHub copy here; it stays at CollabHub.
pub(crate) async fn unlink(c: Ctx, p: Value) -> Result<Value> {
    let id = req_str(&p, "id")?;
    let mut all = saved(&c);
    let gone = all.remove(&id).is_some();
    if gone {
        save(&c, &all)?;
    }
    Ok(json!({"unlinked": gone}))
}

pub(crate) static COMMANDS: &[crate::CommandSpec] = &[
    crate::CommandSpec {
        id: "collabhub.status",
        label: "KI-CollabHub: Stand",
        group: "Zusammenarbeit",
        shortcut: None,
        params: "",
        palette: false,
        run: |c, p| Box::pin(status(c, p)),
    },
    crate::CommandSpec {
        id: "collabhub.share",
        label: "In KI-CollabHub teilen",
        group: "Zusammenarbeit",
        shortcut: None,
        params: "id: string (Dokument oder Whiteboard), team?: bool (für alle im Team), email?: string (mit einer Person teilen), open?: bool (Ansicht in den Chat, Standard ja), place?: panel|docked (gleich als Tab der Seitenleiste öffnen), theme?, styles?. Legt beim ersten Mal eine Kopie in KI-CollabHub an; die Fassung hier bleibt",
        palette: false,
        run: |c, p| Box::pin(share(c, p)),
    },
    crate::CommandSpec {
        id: "collabhub.open",
        label: "In KI-CollabHub öffnen",
        group: "Zusammenarbeit",
        shortcut: None,
        params: "id: string (geteiltes Dokument), place?: panel|docked, theme?, styles?",
        palette: false,
        run: |c, p| Box::pin(open(c, p)),
    },
    crate::CommandSpec {
        id: "collabhub.unlink",
        label: "Verknüpfung mit KI-CollabHub lösen",
        group: "Zusammenarbeit",
        shortcut: None,
        params: "id: string. Vergisst hier, welches CollabHub-Dokument dazugehört; dort bleibt es",
        palette: false,
        run: |c, p| Box::pin(unlink(c, p)),
    },
];
