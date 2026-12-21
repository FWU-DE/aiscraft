//! Projects linked with KI-CollabHub (#283). A project here („Mathe 7b“) can be linked with
//! exactly one project in KI-CollabHub, which the person is a member of there. Then:
//!
//! - the skills of the hub project apply in the project's chats (`hub_skills.rs` asks
//!   `skill_list` with `projekt`; skills reachable only through a project are recalled only in the
//!   chats of a project linked with it, `skills::relevant`);
//! - „Teilen“ from the project (a document of the project or of one of its chats) puts the copy
//!   straight into the hub project (`create` with `projekt`, `collabhub::share`).
//!
//! Only the hub project's id, title and link are kept (settings key `collabhub.projects`, like
//! `collabhub.links`); name, instructions and assets are not matched. Linking needs the person's
//! own click in the project dialog (the `collabhub` commands stay inside the app). Everything the
//! server returns is untrusted: ids and links are checked for shape, titles are cut short. A hub
//! project that is gone or no longer accessible shows as a broken link, and its skills drop out.

use std::collections::BTreeMap;

use aiscraft_core::{Error, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::commands::req_str;
use crate::{ConnectorView, Ctx};

/// Settings key of the links between projects here and projects in KI-CollabHub.
const PROJECTS_KEY: &str = "collabhub.projects";
/// Hub projects taken from one `project_list` at most.
const MAX_HUB_PROJECTS: usize = 200;
/// Characters of a hub project's title and description.
const MAX_TITLE: usize = 200;
const MAX_DESCRIPTION: usize = 300;

/// The KI-CollabHub project a project here is linked with.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HubProject {
    /// The connector it was linked through.
    pub connector: String,
    /// The project's id at KI-CollabHub.
    pub id: String,
    /// Its title there (when linked; only for showing).
    pub title: String,
    /// Where people open it in the browser.
    #[serde(default)]
    pub link: String,
    /// Gone there, or no longer accessible: its skills drop out, sharing goes outside it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub broken: bool,
}

/// The links from the settings, into the state.
pub(crate) fn load(c: &Ctx) {
    let links = saved(c);
    c.update(|s| s.hub_projects = links);
}

fn saved(c: &Ctx) -> BTreeMap<String, HubProject> {
    c.store(|st| st.setting(PROJECTS_KEY)).ok().flatten().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

fn save(c: &Ctx, links: &BTreeMap<String, HubProject>) -> Result<()> {
    let v = serde_json::to_value(links).map_err(|e| Error::invalid(e.to_string()))?;
    c.store(|st| st.set_setting(PROJECTS_KEY, &v))?;
    let links = links.clone();
    c.update(|s| s.hub_projects = links);
    Ok(())
}

/// The working link of a project here on a connector (none, broken or through another one: none).
pub fn linked<'a>(s: &'a crate::State, project: Option<&str>, connector: &str) -> Option<&'a HubProject> {
    project.and_then(|p| s.hub_projects.get(p)).filter(|l| !l.broken && l.connector == connector)
}

/// The project a document belongs to: its own, else the one of the chat it was made in.
pub fn project_of(s: &crate::State, artifact_project: Option<&str>, conversation: Option<&str>) -> Option<String> {
    artifact_project.map(str::to_string).or_else(|| conversation.and_then(|id| s.conversations.iter().find(|x| x.id == id)).and_then(|x| x.project_id.clone()))
}

/// Text from the server, made safe for showing: no control characters, cut short.
fn clean(text: &str, max: usize) -> String {
    text.chars().filter(|ch| !ch.is_control()).take(max).collect::<String>().trim().to_string()
}

/// One entry of `project_list`, checked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Listed {
    pub id: String,
    pub title: String,
    pub description: String,
    pub link: String,
}

/// The projects to choose from in the project dialog (the last `collabhub.projects`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Choices {
    /// Being fetched.
    #[serde(default)]
    pub loading: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<Listed>,
    /// Why fetching failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

/// The entries of a `project_list` answer; malformed ones are left out.
fn listed(v: &Value) -> Vec<Listed> {
    let mut out: Vec<Listed> = Vec::new();
    for e in v.get("projekte").and_then(Value::as_array).into_iter().flatten() {
        let Some(id) = e.get("id").and_then(Value::as_str).filter(|i| crate::collabhub::id_ok(i)) else { continue };
        if out.iter().any(|x| x.id == id) {
            continue;
        }
        let title = clean(e.get("titel").and_then(Value::as_str).unwrap_or_default(), MAX_TITLE);
        let link = e.get("link").and_then(Value::as_str).filter(|l| crate::collabhub::link_ok(l)).unwrap_or_default().to_string();
        out.push(Listed {
            id: id.to_string(),
            title: if title.is_empty() { "Ohne Titel".into() } else { title },
            description: clean(e.get("beschreibung").and_then(Value::as_str).unwrap_or_default(), MAX_DESCRIPTION),
            link,
        });
        if out.len() == MAX_HUB_PROJECTS {
            break;
        }
    }
    out
}

/// The connected KI-CollabHub, if it knows projects.
fn hub_with_projects(c: &Ctx) -> Result<ConnectorView> {
    let hub = crate::collabhub::hub(c, None)?;
    if !hub.tools.iter().any(|t| t.name == "project_list") {
        return Err(Error::invalid(format!("{} kennt noch keine Projekte. Ein neuerer KI-CollabHub kann das.", hub.name)));
    }
    Ok(hub)
}

/// The hub projects the person is a member of.
async fn fetch(c: &Ctx, hub: &ConnectorView) -> Result<Vec<Listed>> {
    let res = crate::collabhub::call(c, hub, "project_list", json!({}), "Projekte anzeigen".into()).await?;
    Ok(listed(&crate::hub_skills::json_of(&res)))
}

/// `collabhub.projects`: the projects in KI-CollabHub the person is a member of, and which project
/// here is linked with which.
pub(crate) async fn projects(c: Ctx, _p: Value) -> Result<Value> {
    c.update(|s| s.hub_project_choices = Choices { loading: true, ..Default::default() });
    let got = match hub_with_projects(&c) {
        Ok(hub) => fetch(&c, &hub).await.map(|list| (hub, list)),
        Err(e) => Err(e),
    };
    // The dialog shows what came back, or why not.
    c.update(|s| {
        s.hub_project_choices = match &got {
            Ok((_, list)) => Choices { loading: false, projects: list.clone(), error: None },
            Err(e) => Choices { loading: false, projects: Vec::new(), error: Some(e.message.clone()) },
        }
    });
    let (hub, list) = got?;
    Ok(json!({"connector": hub.id, "name": hub.name, "projects": list, "links": c.state().hub_projects}))
}

/// `collabhub.project_link`: link a project here with one in KI-CollabHub (replaces an earlier
/// link of that project).
pub(crate) async fn link(c: Ctx, p: Value) -> Result<Value> {
    let project = req_str(&p, "project")?;
    let hub_project = req_str(&p, "hub_project")?;
    if !c.state().projects.iter().any(|x| x.id == project) {
        return Err(Error::not_found("Projekt nicht gefunden"));
    }
    if !crate::collabhub::id_ok(&hub_project) {
        return Err(Error::invalid("Das ist keine Kennung eines KI-CollabHub-Projekts"));
    }
    let hub = hub_with_projects(&c)?;
    let list = fetch(&c, &hub).await?;
    let found = list
        .into_iter()
        .find(|x| x.id == hub_project)
        .ok_or_else(|| Error::not_found(format!("Projekt {hub_project} gibt es in {} nicht, oder du bist dort kein Mitglied", hub.name)))?;
    let l = HubProject { connector: hub.id.clone(), id: found.id, title: found.title, link: found.link, broken: false };
    let mut all = saved(&c);
    all.insert(project.clone(), l.clone());
    save(&c, &all)?;
    // Its skills come with the next match, right away.
    c.update(|s| s.hub_skill_sync.at = 0);
    Ok(json!({"project": project, "hub_project": l}))
}

/// `collabhub.project_unlink`: forget the link (the project in KI-CollabHub stays as it is).
pub(crate) async fn unlink(c: Ctx, p: Value) -> Result<Value> {
    let project = req_str(&p, "project")?;
    let gone = forget(&c, &project)?;
    if gone {
        c.update(|s| s.hub_skill_sync.at = 0);
    }
    Ok(json!({"unlinked": gone}))
}

/// Forget the link of a project (unlinked or deleted). Returns whether there was one.
pub(crate) fn forget(c: &Ctx, project: &str) -> Result<bool> {
    let mut all = saved(c);
    let gone = all.remove(project).is_some();
    if gone {
        save(c, &all)?;
    }
    Ok(gone)
}

/// Mark the links to a hub project as broken or working again (after a match).
pub(crate) fn set_broken(c: &Ctx, connector: &str, hub_project: &str, broken: bool) -> Result<()> {
    let mut all = saved(c);
    let mut changed = false;
    for l in all.values_mut().filter(|l| l.connector == connector && l.id == hub_project && l.broken != broken) {
        l.broken = broken;
        changed = true;
    }
    if changed {
        save(c, &all)?;
    }
    Ok(())
}

pub(crate) static COMMANDS: &[crate::CommandSpec] = &[
    crate::CommandSpec {
        id: "collabhub.projects",
        label: "KI-CollabHub: Projekte anzeigen",
        group: "Zusammenarbeit",
        shortcut: None,
        params: "Antwort: {connector, name, projects: [{id, title, description, link}] (nur Projekte, in denen du Mitglied bist), links: {Projekt hier → {connector, id, title, link, broken?}}}",
        palette: false,
        run: |c, p| Box::pin(projects(c, p)),
    },
    crate::CommandSpec {
        id: "collabhub.project_link",
        label: "Projekt mit KI-CollabHub verknüpfen",
        group: "Zusammenarbeit",
        shortcut: None,
        params: "project: string (Projekt hier), hub_project: string (ID aus collabhub.projects). Skills des CollabHub-Projekts gelten dann in den Chats des Projekts; Teilen legt Dokumente dort an",
        palette: false,
        run: |c, p| Box::pin(link(c, p)),
    },
    crate::CommandSpec {
        id: "collabhub.project_unlink",
        label: "Verknüpfung mit KI-CollabHub-Projekt lösen",
        group: "Zusammenarbeit",
        shortcut: None,
        params: "project: string. Vergisst hier, welches CollabHub-Projekt dazugehört; dort bleibt es",
        palette: false,
        run: |c, p| Box::pin(unlink(c, p)),
    },
];

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn malformed_projects_are_left_out_and_titles_cut_short() {
        let v = json!({"projekte": [
            {"id": "p1", "titel": "Klima\u{7}woche", "beschreibung": "Fächerübergreifend", "link": "https://hub.example.org/p/p1"},
            {"id": "../p2", "titel": "Böse"},
            {"id": "p3", "titel": "", "link": "javascript:alert(1)"},
            {"id": "p1", "titel": "Doppelt"},
            {"id": "p4", "titel": "x".repeat(500)},
        ]});
        let l = listed(&v);
        assert_eq!(l.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(), vec!["p1", "p3", "p4"]);
        assert_eq!(l[0].title, "Klimawoche");
        assert_eq!(l[0].link, "https://hub.example.org/p/p1");
        assert_eq!(l[1].title, "Ohne Titel");
        assert_eq!(l[1].link, "");
        assert_eq!(l[2].title.chars().count(), MAX_TITLE);
        assert!(listed(&json!({"projekte": "nein"})).is_empty());
        let many: Vec<Value> = (0..MAX_HUB_PROJECTS + 5).map(|i| json!({"id": format!("p{i}"), "titel": "P"})).collect();
        assert_eq!(listed(&json!({"projekte": many})).len(), MAX_HUB_PROJECTS);
    }
}
