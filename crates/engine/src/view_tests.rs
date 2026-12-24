//! Ansichten (#303).

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use aiscraft_core::ErrorKind;
use serde_json::{Value, json};

use crate::view::{ViewAreas, keep_for_existing};
use crate::{Engine, Options, Settings};

fn open(dir: Option<&std::path::Path>) -> Engine {
    Engine::open(Options { data_dir: dir.map(std::path::Path::to_path_buf), secrets: Some(crate::Secrets::memory()) }).unwrap()
}

#[test]
fn a_view_sets_the_areas_and_each_can_be_changed() {
    let dir = std::env::temp_dir().join(format!("aiscraft-view-{}", crate::new_id()));
    let engine = open(Some(&dir));
    let s = engine.state().settings.clone();
    assert_eq!((s.view.as_str(), s.view_areas, s.all_controls, s.view_chosen), ("all", ViewAreas::default(), true, false));

    engine.call("view.set", json!({"view": "office"})).unwrap();
    let s = engine.state().settings.clone();
    assert!(s.view_areas.schedules && s.view_areas.bots && !s.view_areas.projects && !s.view_areas.create && !s.view_areas.explore);
    assert!(!s.all_controls && s.view_chosen);

    // One area and the composer on their own; the view stays.
    engine.call("view.set", json!({"areas": {"projects": true}, "all_controls": true})).unwrap();
    drop(engine);
    let engine = open(Some(&dir));
    let s = engine.state().settings.clone();
    assert_eq!(s.view, "office");
    assert!(s.view_areas.projects && s.view_areas.bots && !s.view_areas.create && s.all_controls && s.view_chosen, "kept over a restart");

    // Another view brings its own areas.
    engine.call("view.set", json!({"view": "teaching"})).unwrap();
    assert_eq!(engine.state().settings.view_areas, ViewAreas::of("teaching"));
    drop(engine);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_wrong_view_changes_nothing() {
    let engine = open(None);
    let before = engine.state().settings.clone();
    for bad in [
        json!({}),
        json!({"view": "x"}),
        json!({"view": 1}),
        json!({"view": "office", "areas": {"x": true}}),
        json!({"view": "office", "areas": {"bots": "ja"}}),
        json!({"areas": []}),
        json!({"view": "office", "all_controls": 1}),
    ] {
        assert_eq!(engine.call("view.set", bad.clone()).unwrap_err().kind, ErrorKind::Invalid, "{bad}");
    }
    for key in ["view", "view_areas", "all_controls"] {
        assert!(engine.call("settings.set", json!({"key": key, "value": Value::Null})).is_err(), "{key}");
    }
    assert_eq!(engine.state().settings, before);
}

/// Hidden areas are only out of sight: their commands work as before.
#[test]
fn hidden_areas_keep_working() {
    let engine = open(None);
    engine.call("view.set", json!({"view": "office"})).unwrap();
    engine.call("project.create", json!({"name": "Klasse 7b"})).unwrap();
    engine.call("artifact.create", json!({"kind": "document", "title": "Brief"})).unwrap();
    assert_eq!(engine.state().projects.len(), 1);
    assert_eq!(engine.state().artifacts.len(), 1);
}

#[test]
fn people_who_used_the_app_before_keep_everything_and_are_not_asked() {
    let check = |stored: Option<Value>, chats: bool| {
        let mut s: Settings = stored.clone().map(|v| serde_json::from_value(v).unwrap()).unwrap_or_default();
        keep_for_existing(&mut s, stored.as_ref(), chats);
        assert_eq!((s.view.as_str(), s.view_areas, s.all_controls), ("all", ViewAreas::default(), true));
        s.view_chosen
    };
    assert!(check(Some(json!({"look_chosen": true})), false), "settings from an earlier version");
    assert!(check(None, true), "chats, but no setting ever changed");
    assert!(!check(None, false), "a fresh profile is asked");
    assert!(!check(Some(json!({"look_chosen": true, "view_chosen": false})), true), "not answered yet: still asked");
}

/// The same through a real profile on disk.
#[test]
fn a_profile_from_before_views_opens_as_chosen() {
    let dir = std::env::temp_dir().join(format!("aiscraft-view-{}", crate::new_id()));
    let engine = open(Some(&dir));
    engine.ctx().store(|st| st.set_setting("settings", &json!({"look_chosen": true, "zoom": 1.2}))).unwrap();
    drop(engine);
    let s = open(Some(&dir)).state().settings.clone();
    assert!(s.view_chosen && s.view == "all" && (s.zoom - 1.2).abs() < 0.001);
    std::fs::remove_dir_all(&dir).ok();
}
