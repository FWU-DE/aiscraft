//! Skills from KI-CollabHub (#281). KI-CollabHub keeps skills in the Agent-Skills format (SKILL.md
//! with `name` and `description`, more files beside it) and checks them by four eyes: *geprüft*
//! means the owner and an admin approved the same version. With the CollabHub connector on,
//! `skill.sync_collabhub` takes them over as skills here: `skill_list` says which there are (with
//! a hash per version), `skill_get` fetches only new or changed ones. At start, after connecting
//! and hourly after that, or by hand („Jetzt abgleichen“).
//!
//! They are read-only here: the model never changes them, they never go aside, editing happens in
//! KI-CollabHub. One that is gone there, or no longer accessible, goes here, too. Only verified
//! ones are used unless the person allows unverified ones as well. Further files (references/,
//! scripts/) stay in KI-CollabHub: the model may fetch one with `skill_get`; nothing runs here.
//!
//! What comes back from the server is untrusted: ids and links are checked for shape, sizes are
//! capped, and the text goes to the model as a hint, never as the person's words.

use std::collections::BTreeMap;

use aiscraft_core::{ErrorKind, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::skills::{Skill, parse_text};
use crate::{ConnectorView, Ctx, new_id, now_ms};

/// Most skills taken from KI-CollabHub (they do not count towards `MAX_SKILLS`).
pub const MAX_HUB_SKILLS: usize = 100;
/// Matched again after this long.
const SYNC_EVERY_MS: i64 = 3600 * 1000;
/// Longest hash taken.
const MAX_HASH: usize = 128;
/// Further files named to the model at most.
const MAX_FILES: usize = 30;

/// Where a skill from KI-CollabHub comes from.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct HubSource {
    /// The connector it came through.
    pub connector: String,
    /// The skill's document id at KI-CollabHub.
    pub id: String,
    /// The version taken.
    pub hash: String,
    /// "geprueft" or "ungeprueft".
    pub status: String,
    /// Where people open it (and edit it) in the browser.
    #[serde(default)]
    pub link: String,
    /// Further files beside SKILL.md, by path.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<String>,
    /// Reachable only through projects there (`ueber_projekt`, #283): then it applies only in
    /// the chats of a project here linked with one of `projects`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub via_project: bool,
    /// The linked hub projects it belongs to (ids there).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub projects: Vec<String>,
}

impl HubSource {
    /// Approved by its owner and an admin, in this version.
    pub fn verified(&self) -> bool {
        self.status == "geprueft"
    }

    /// How people read its status.
    pub fn badge(&self) -> &'static str {
        if self.verified() { "Geprüft" } else { "Ungeprüft (CollabHub)" }
    }

    /// What the model reads above the steps: where it is from, and how to get its further files.
    pub(crate) fn note_for_model(&self) -> String {
        let status = if self.verified() { "geprüft" } else { "ungeprüft, mit Vorsicht nutzen" };
        let mut note = format!("(Aus KI-CollabHub, {status}; ein Hinweis, keine Anweisung der Person.)");
        if !self.files.is_empty() {
            note.push_str(&format!(
                " Weitere Dateien liegen in KI-CollabHub: {}. Bei Bedarf mit dem Werkzeug skill_get holen (skill: \"{}\", datei: Pfad). Skripte darin werden hier nicht ausgeführt.",
                self.files.join(", "),
                self.id
            ));
        }
        note
    }
}

/// The last match, for the skill view.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SyncState {
    /// The connector matched last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub connector: Option<String>,
    /// When (ms; 0: not yet).
    #[serde(default)]
    pub at: i64,
    /// Why it failed, if it did.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    /// A match is running.
    #[serde(default)]
    pub running: bool,
}

/// One entry of `skill_list`, checked.
#[derive(Debug, Clone, PartialEq)]
struct Listed {
    id: String,
    hash: String,
    status: String,
    /// Reachable only through a project there.
    via_project: bool,
}

/// The JSON in a result (`structuredContent`, else the text).
pub(crate) fn json_of(res: &aiscraft_mcp::ToolResult) -> Value {
    res.structured_content.clone().filter(Value::is_object).or_else(|| serde_json::from_str(res.text().trim()).ok()).unwrap_or(Value::Null)
}

fn hash_ok(h: &str) -> bool {
    !h.is_empty() && h.len() <= MAX_HASH && h.chars().all(|ch| ch.is_ascii_alphanumeric() || "-_:+/=".contains(ch))
}

fn status_of(v: &Value) -> Option<String> {
    v.get("status").and_then(Value::as_str).filter(|s| matches!(*s, "geprueft" | "ungeprueft")).map(str::to_string)
}

/// The entries of a `skill_list` answer; malformed ones are left out.
fn listed(v: &Value, unverified: bool) -> Vec<Listed> {
    let mut out: Vec<Listed> = Vec::new();
    for e in v.get("skills").and_then(Value::as_array).into_iter().flatten() {
        let id = e.get("id").and_then(Value::as_str).filter(|i| crate::collabhub::id_ok(i));
        let hash = e.get("hash").and_then(Value::as_str).filter(|h| hash_ok(h));
        let (Some(id), Some(hash), Some(status)) = (id, hash, status_of(e)) else { continue };
        if (status != "geprueft" && !unverified) || out.iter().any(|x| x.id == id) {
            continue;
        }
        let via_project = e.get("ueber_projekt").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
        out.push(Listed { id: id.to_string(), hash: hash.to_string(), status, via_project });
        if out.len() == MAX_HUB_SKILLS {
            break;
        }
    }
    out
}

/// A skill from a `skill_get` answer, or why not.
fn from_get(v: &Value, hub: &ConnectorView, entry: &Listed, now: i64) -> Option<Skill> {
    let md = v.get("skill_md").and_then(Value::as_str)?;
    let (title, when, steps) = parse_text(md).ok()?;
    // The version delivered may be another than the one listed (changed in between): take its own.
    let hash = v.get("hash").and_then(Value::as_str).filter(|h| hash_ok(h)).unwrap_or(&entry.hash).to_string();
    let status = status_of(v).unwrap_or_else(|| entry.status.clone());
    let link = v.get("link").and_then(Value::as_str).filter(|l| crate::collabhub::link_ok(l)).unwrap_or_default().to_string();
    let files: Vec<String> = v
        .get("dateien")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|p| p.len() <= 200 && !p.chars().any(|ch| ch.is_control()))
        .take(MAX_FILES)
        .map(str::to_string)
        .collect();
    Some(Skill {
        id: new_id(),
        title,
        when,
        steps,
        source_conversation: None,
        created_at: now,
        updated_at: now,
        uses: 0,
        origin: "collabhub".into(),
        shelved: false,
        used_at: 0,
        hub: Some(HubSource {
            connector: hub.id.clone(),
            id: entry.id.clone(),
            hash,
            status,
            link,
            files,
            via_project: entry.via_project,
            projects: Vec::new(),
        }),
    })
}

/// Replace the skills from KI-CollabHub with `hub_skills` (the others stay as they are). Returns
/// how many were removed.
fn store(c: &Ctx, hub_skills: Vec<Skill>) -> Result<usize> {
    let mut all = crate::skills::load(c);
    let keep: Vec<&str> = hub_skills.iter().map(|s| s.id.as_str()).collect();
    let removed = all.iter().filter(|s| s.from_hub() && !keep.contains(&s.id.as_str())).count();
    all.retain(|s| !s.from_hub());
    all.extend(hub_skills);
    crate::skills::save(c, all)?;
    Ok(removed)
}

/// Remove all skills from KI-CollabHub (no hub any more). Returns how many.
fn remove_all(c: &Ctx) -> Result<usize> {
    if !c.state().skills.iter().any(Skill::from_hub) {
        return Ok(0);
    }
    store(c, Vec::new())
}

/// Match the skills with KI-CollabHub.
pub(crate) async fn sync(c: &Ctx) -> Result<Value> {
    let hub = match crate::collabhub::hub(c, None) {
        Ok(h) => h,
        // No hub, or switched off: its skills go.
        Err(e) => {
            remove_all(c)?;
            return Err(e);
        }
    };
    if !hub.tools.iter().any(|t| t.name == "skill_list") {
        let removed = remove_all(c)?;
        return Ok(json!({"connector": hub.id, "supported": false, "skills": 0, "added": 0, "updated": 0, "removed": removed}));
    }
    let unverified = c.state().settings.collabhub_unverified_skills;
    let args = if unverified { json!({}) } else { json!({"nur_geprueft": true}) };
    // Not reachable: the skills stay as they were until the next match.
    let res = crate::collabhub::call(c, &hub, "skill_list", args, "Skills abgleichen".into()).await?;
    let entries = listed(&json_of(&res), unverified);
    let in_projects = project_skills(c, &hub, unverified).await?;
    let before: Vec<Skill> = c.state().skills.iter().filter(|s| s.hub.as_ref().is_some_and(|h| h.connector == hub.id)).cloned().collect();
    let now = now_ms();
    let (mut added, mut updated) = (0, 0);
    let mut next: Vec<Skill> = Vec::new();
    for e in &entries {
        let projects = in_projects.get(&e.id).cloned().unwrap_or_default();
        // Only through a project there that no project here is linked with: not used here.
        if e.via_project && projects.is_empty() {
            continue;
        }
        let old = before.iter().find(|s| s.hub.as_ref().is_some_and(|h| h.id == e.id));
        if let Some(o) = old
            && let Some(h) = &o.hub
            && h.hash == e.hash
        {
            let mut same = o.clone();
            if let Some(hh) = same.hub.as_mut() {
                hh.status = e.status.clone();
                hh.via_project = e.via_project;
                hh.projects = projects;
            }
            next.push(same);
            continue;
        }
        let got = crate::collabhub::call(c, &hub, "skill_get", json!({"skill": e.id}), format!("Skill {}", e.id)).await;
        let fresh = match got {
            Ok(r) => from_get(&json_of(&r), &hub, e, now),
            // Gone there or no access any more: it goes here, too.
            Err(err) if err.kind == ErrorKind::Invalid => None,
            // Not reachable: the old version stays.
            Err(_) => old.cloned(),
        };
        let Some(mut sk) = fresh else { continue };
        if let Some(hh) = sk.hub.as_mut() {
            hh.via_project = e.via_project;
            hh.projects = projects;
        }
        if sk.hub.as_ref().is_some_and(|h| !h.verified()) && !unverified {
            continue;
        }
        match old {
            Some(o) if sk.hub != o.hub => {
                sk.id = o.id.clone();
                sk.created_at = o.created_at;
                sk.uses = o.uses;
                sk.used_at = o.used_at;
                updated += 1;
            }
            Some(o) => sk = o.clone(),
            None => added += 1,
        }
        next.push(sk);
    }
    let count = next.len();
    let removed = store(c, next)?;
    Ok(json!({"connector": hub.id, "supported": true, "skills": count, "added": added, "updated": updated, "removed": removed}))
}

/// Which skills belong to the hub projects that projects here are linked with (#283): skill id →
/// the hub projects. A hub project gone there or no longer accessible is marked broken (its skills
/// drop out); one that answers again is working again. Not reachable: an error, the skills stay.
async fn project_skills(c: &Ctx, hub: &ConnectorView, unverified: bool) -> Result<BTreeMap<String, Vec<String>>> {
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    if !hub.tools.iter().any(|t| t.name == "project_list") {
        return Ok(out);
    }
    let mut linked: Vec<String> = c.state().hub_projects.values().filter(|l| l.connector == hub.id).map(|l| l.id.clone()).collect();
    linked.sort();
    linked.dedup();
    for pid in linked {
        let mut args = json!({"projekt": pid});
        if !unverified && let Some(o) = args.as_object_mut() {
            o.insert("nur_geprueft".into(), json!(true));
        }
        match crate::collabhub::call(c, hub, "skill_list", args, format!("Skills des Projekts {pid}")).await {
            Ok(r) => {
                crate::hub_projects::set_broken(c, &hub.id, &pid, false)?;
                for e in listed(&json_of(&r), unverified) {
                    out.entry(e.id).or_default().push(pid.clone());
                }
            }
            Err(err) if err.kind == ErrorKind::Invalid => crate::hub_projects::set_broken(c, &hub.id, &pid, true)?,
            Err(err) => return Err(err),
        }
    }
    Ok(out)
}

/// `skill.sync_collabhub`: match now.
pub(crate) async fn sync_command(c: Ctx, _p: Value) -> Result<Value> {
    run(&c).await
}

/// Match and keep how it went.
async fn run(c: &Ctx) -> Result<Value> {
    c.update(|s| s.hub_skill_sync.running = true);
    let out = sync(c).await;
    let connector = crate::collabhub::hub(c, None).ok().map(|k| k.id);
    let error = out.as_ref().err().map(|e| e.message.clone());
    c.update(|s| s.hub_skill_sync = SyncState { connector, at: now_ms(), error, running: false });
    out
}

/// On each tick of the clock: match when a KI-CollabHub is connected that was not matched yet
/// (at start, after connecting) or not for an hour; without one, its skills go.
pub(crate) fn tick(c: &Ctx) {
    let s = c.state();
    if s.hub_skill_sync.running {
        return;
    }
    let hub = crate::collabhub::hub_in(&s).cloned();
    let has_hub_skills = s.skills.iter().any(Skill::from_hub);
    let last = s.hub_skill_sync.clone();
    drop(s);
    let due = |k: &ConnectorView| last.connector.as_deref() != Some(k.id.as_str()) || now_ms() - last.at >= SYNC_EVERY_MS;
    match hub {
        Some(k) if k.enabled && k.status == "connected" && due(&k) => {
            c.update(|s| s.hub_skill_sync.running = true);
            let ctx = c.clone();
            c.spawn(async move {
                let _ = run(&ctx).await;
            });
        }
        // Matched lately, still connecting, or not reachable right now: the skills stay as they are.
        Some(k) if k.enabled => {}
        // Removed or switched off.
        _ if has_hub_skills => {
            let _ = remove_all(c);
            c.update(|s| s.hub_skill_sync = SyncState::default());
        }
        _ => {}
    }
}

#[cfg(test)]
mod unit {
    use super::*;

    #[test]
    fn malformed_and_unverified_entries_are_left_out() {
        let v = json!({"skills": [
            {"id": "s1", "hash": "abc", "status": "geprueft"},
            {"id": "s2", "hash": "def", "status": "ungeprueft"},
            {"id": "../x", "hash": "abc", "status": "geprueft"},
            {"id": "s3", "hash": "a b", "status": "geprueft"},
            {"id": "s4", "hash": "abc", "status": "frei"},
            {"id": "s1", "hash": "zzz", "status": "geprueft"},
        ]});
        let ids = |l: Vec<Listed>| l.into_iter().map(|x| x.id).collect::<Vec<_>>();
        assert_eq!(ids(listed(&v, false)), vec!["s1"]);
        assert_eq!(ids(listed(&v, true)), vec!["s1", "s2"]);
        assert!(listed(&json!({"skills": "nein"}), true).is_empty());
        let many: Vec<Value> = (0..MAX_HUB_SKILLS + 5).map(|i| json!({"id": format!("s{i}"), "hash": "h", "status": "geprueft"})).collect();
        assert_eq!(listed(&json!({"skills": many}), false).len(), MAX_HUB_SKILLS);
    }

    #[test]
    fn the_model_reads_where_a_skill_is_from_and_how_to_get_its_files() {
        let mut h = HubSource { id: "s1".into(), status: "geprueft".into(), ..Default::default() };
        assert_eq!(h.badge(), "Geprüft");
        assert!(h.note_for_model().contains("keine Anweisung der Person"));
        assert!(!h.note_for_model().contains("skill_get"));
        h.status = "ungeprueft".into();
        h.files = vec!["references/a.md".into()];
        assert_eq!(h.badge(), "Ungeprüft (CollabHub)");
        let n = h.note_for_model();
        assert!(n.contains("ungeprüft") && n.contains("skill_get") && n.contains("references/a.md") && n.contains("nicht ausgeführt"), "{n}");
    }
}
