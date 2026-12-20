//! The side panel's tabs (Jan: „mehrere Seitenleisten wie in Buzz“): contents keep their tabs
//! when another one opens, closing brings the neighbour to the front, deleted contents and
//! contents in a window of their own leave. Views as tabs: `apps_tests`.

use serde_json::json;

use crate::panel::{MAX_TABS, PanelTab};
use crate::{Engine, Options};

fn doc(engine: &Engine, title: &str) -> String {
    engine.call("artifact.create", json!({"kind": "document", "title": title, "content": "# Text"})).unwrap()["id"].as_str().unwrap().to_string()
}

fn art(id: &str) -> PanelTab {
    PanelTab::Artifact { id: id.to_string() }
}

#[test]
fn contents_open_as_tabs_side_by_side() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let a = doc(&engine, "Elternbrief");
    let b = doc(&engine, "Arbeitsblatt");
    let s = engine.state();
    assert_eq!(s.panel.tabs, vec![art(&a), art(&b)], "the second one opens next to the first");
    assert_eq!((s.panel.active.clone(), s.open_artifact.clone()), (Some(art(&b)), Some(b.clone())));
    assert_eq!(s.active_panel_artifact(), Some(b.as_str()));
    assert_eq!(s.tab_title(&art(&a)), "Elternbrief");
    drop(s);

    // Back to the first: it is the content next to the chat again.
    engine.call("panel.show", json!({"artifact": a})).unwrap();
    assert_eq!(engine.state().open_artifact.as_deref(), Some(a.as_str()));
    assert!(engine.call("panel.show", json!({"artifact": "gibt-es-nicht"})).is_err());
    assert!(engine.call("panel.show", json!({})).is_ok(), "the front tab, again");
    assert!(engine.call("panel.show", json!({"artifact": a, "view": 1})).is_err());
    assert!(engine.call("panel.show", json!({"view": "eins"})).is_err());
    assert_eq!(engine.call("panel.next", json!({})).unwrap()["active"], json!({"kind": "artifact", "id": b}));
    assert_eq!(engine.call("panel.next", json!({"back": true})).unwrap()["active"], json!({"kind": "artifact", "id": a}));

    // Opening one that is a tab already only brings it to the front.
    engine.call("artifact.open", json!({"id": b})).unwrap();
    assert_eq!(engine.state().panel.tabs.len(), 2);
    assert_eq!(engine.state().panel.active, Some(art(&b)));

    // Closing the front one: its neighbour comes to the front; the content stays saved.
    engine.call("artifact.close", json!({})).unwrap();
    let s = engine.state();
    assert_eq!((s.panel.tabs.clone(), s.open_artifact.clone()), (vec![art(&a)], Some(a.clone())));
    assert!(s.artifacts.iter().any(|x| x.id == b));
    drop(s);

    // A tab behind the front one closes without changing the front.
    let c = doc(&engine, "Wochenplan");
    assert_eq!(engine.call("panel.close", json!({"artifact": a})).unwrap()["closed"], true);
    assert_eq!(engine.state().panel.tabs, vec![art(&c)]);
    assert_eq!(engine.state().open_artifact.as_deref(), Some(c.as_str()));
    assert_eq!(engine.call("panel.close", json!({"artifact": a})).unwrap()["closed"], false);

    // The last one closes: the panel is empty.
    assert_eq!(engine.call("panel.close", json!({})).unwrap()["closed"], true);
    let s = engine.state();
    assert!(s.panel.tabs.is_empty() && s.panel.active.is_none() && s.open_artifact.is_none());
    drop(s);
    assert_eq!(engine.call("panel.close", json!({})).unwrap()["closed"], false);
    assert_eq!(engine.call("panel.next", json!({})).unwrap()["active"], json!(null));
}

#[test]
fn deleted_and_detached_contents_leave_the_tabs() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let a = doc(&engine, "Eins");
    let b = doc(&engine, "Zwei");
    let c = doc(&engine, "Drei");
    // Into a window of its own (#75): the tab goes, the neighbour comes to the front.
    engine.call("artifact.detach", json!({"id": c})).unwrap();
    assert_eq!(engine.state().panel.tabs, vec![art(&a), art(&b)]);
    assert_eq!(engine.state().open_artifact.as_deref(), Some(b.as_str()));
    // Deleted behind the front: only its tab goes.
    engine.call("artifact.delete", json!({"id": a})).unwrap();
    assert_eq!(engine.state().panel.tabs, vec![art(&b)]);
    assert_eq!(engine.state().panel.active, Some(art(&b)));
}

#[test]
fn the_tabs_stay_within_their_limit() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let ids: Vec<String> = (0..MAX_TABS + 3).map(|i| doc(&engine, &format!("Dokument {i}"))).collect();
    let s = engine.state();
    assert_eq!(s.panel.tabs.len(), MAX_TABS);
    assert_eq!(s.panel.active, ids.last().map(|id| art(id)), "the newest is in front");
    assert!(!s.panel.tabs.contains(&art(&ids[0])), "the oldest went first");
}

#[test]
fn the_panel_opens_empty_and_closes_again() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    assert!(!engine.state().panel.empty_open);
    assert_eq!(engine.call("panel.toggle", json!({})).unwrap()["open"], true);
    assert!(engine.state().panel.empty_open, "open with nothing in it");
    assert_eq!(engine.call("panel.toggle", json!({})).unwrap()["open"], false);
    assert!(!engine.state().panel.empty_open);

    // Closing the empty panel with its X.
    engine.call("panel.toggle", json!({})).unwrap();
    assert_eq!(engine.call("panel.close", json!({})).unwrap()["closed"], true);
    assert!(!engine.state().panel.empty_open);
    assert_eq!(engine.call("panel.close", json!({})).unwrap()["closed"], false, "nothing left to close");

    // A content opened from the empty panel takes its place; closing it closes the panel.
    engine.call("panel.toggle", json!({})).unwrap();
    let a = doc(&engine, "Elternbrief");
    let s = engine.state();
    assert!(!s.panel.empty_open && s.panel.tabs == vec![art(&a)]);
    drop(s);
    assert_eq!(engine.call("panel.toggle", json!({})).unwrap()["open"], true, "with a tab it stays open");
    engine.call("panel.close", json!({})).unwrap();
    let s = engine.state();
    assert!(s.panel.tabs.is_empty() && !s.panel.empty_open, "the last tab closes the panel, as before");
}
