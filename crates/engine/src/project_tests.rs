//! Projects (#146): commands, what reaches the request, deleting. In the list
//! `every_command_has_a_functional_test` reads.

use serde_json::json;

use crate::tests::engine_with_recording;

fn temp_dir(what: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aiscraft-project-{what}-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The project commands: create, list, update, move chats in and out, files in and out, class
/// lists; deleting keeps the chats (also those in the trash), removes the files from the store
/// and the data folder, and turns lists imported only for it into lists for all chats.
#[test]
fn project_commands_create_list_update_move_and_delete() {
    let (engine, _) = engine_with_recording("Antwort");
    assert!(engine.call("project.create", json!({"name": "   "})).is_err(), "no empty name");
    let pid = engine.call("project.create", json!({"name": "Mathe 7b", "instructions": "Klasse 7"})).unwrap()["id"].as_str().unwrap().to_string();
    let other = engine.call("project.create", json!({"name": "Deutsch 7b"})).unwrap()["id"].as_str().unwrap().to_string();
    assert_eq!(engine.state().projects.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Deutsch 7b", "Mathe 7b"], "sorted by name");
    assert!(engine.call("project.create", json!({"name": "Zu lang", "instructions": "x".repeat(20_001)})).is_err(), "instructions have a limit");

    engine.call("project.update", json!({"id": pid, "name": "Mathe 7b (Herr Kaya)", "instructions": "Klasse 7, Lehrplan Bayern"})).unwrap();
    assert!(engine.call("project.update", json!({"id": "weg", "name": "x"})).is_err());

    // Two chats in the project: one new inside it, one moved in.
    engine.call("chat.new", json!({"project": pid})).unwrap();
    engine.call("chat.send", json!({"text": "Erste Frage"})).unwrap();
    let inside = engine.state().current.clone().unwrap();
    engine.call("chat.new", json!({})).unwrap();
    engine.call("chat.send", json!({"text": "Zweite Frage"})).unwrap();
    let moved = engine.state().current.clone().unwrap();
    engine.call("chat.move", json!({"id": moved, "project": pid})).unwrap();

    // A file and class lists.
    let dir = temp_dir("commands");
    let txt = dir.join("lehrplan.txt");
    std::fs::write(&txt, "Lehrplan Mathematik 7: Bruchrechnung.").unwrap();
    let file = engine.call("project.file_add", json!({"project": pid, "path": txt.display().to_string()})).unwrap();
    let copy = engine.state().project_files[0].path.clone();
    assert!(std::path::Path::new(&copy).is_file(), "the file is copied into the data folder");
    let only_here = engine.call("privacy.list_add", json!({"text": "Lea Müller", "name": "7b", "project": pid})).unwrap()["id"].as_str().unwrap().to_string();
    let named =
        engine.call("privacy.list_add", json!({"text": "Jonas Schmidt", "name": "Förderkurs", "project": other})).unwrap()["id"].as_str().unwrap().to_string();
    let chosen = engine.call("privacy.project_lists", json!({"project": pid, "lists": [named, named]})).unwrap();
    assert_eq!(chosen["lists"], json!([named]), "each list once");
    assert_eq!(chosen["protected"], true);
    assert!(engine.call("privacy.project_lists", json!({"project": pid, "lists": ["weg"]})).is_err());
    assert!(engine.call("privacy.project_lists", json!({"project": "weg", "lists": []})).is_err());
    assert!(engine.call("privacy.project_lists", json!({"project": pid})).is_err(), "lists is needed");

    let listed = engine.call("project.list", json!({})).unwrap();
    let mathe = listed.as_array().unwrap().iter().find(|p| p["id"] == pid.as_str()).unwrap().clone();
    assert_eq!(mathe["name"], "Mathe 7b (Herr Kaya)");
    assert_eq!(mathe["instructions"], "Klasse 7, Lehrplan Bayern");
    assert_eq!((mathe["chats"].as_u64(), mathe["files"].as_u64()), (Some(2), Some(1)));
    let lists: Vec<&str> = mathe["class_lists"].as_array().unwrap().iter().map(|l| l["name"].as_str().unwrap()).collect();
    assert_eq!(lists, ["7b", "Förderkurs"]);
    assert!(!listed.to_string().contains("Müller") && !listed.to_string().contains("Jonas"), "no pupil's name in the list");

    // Out of the project and back.
    engine.call("chat.move", json!({"id": moved, "project": null})).unwrap();
    assert_eq!(engine.state().conversation(&moved).unwrap().project_id, None);
    engine.call("chat.move", json!({"id": moved, "project": pid})).unwrap();

    // A file goes again; a second one comes.
    engine.call("project.file_remove", json!({"id": file["id"]})).unwrap();
    assert!(!std::path::Path::new(&copy).exists(), "removing a file deletes its copy");
    engine.call("project.file_add", json!({"project": pid, "path": txt.display().to_string()})).unwrap();
    let copy = engine.state().project_files[0].path.clone();
    assert!(engine.call("project.files", json!({"project": pid})).unwrap()["files"].as_array().unwrap().len() == 1);

    // One chat in the trash, then the project goes.
    engine.call("chat.delete", json!({"id": inside})).unwrap();
    let out = engine.call("project.delete", json!({"id": pid})).unwrap();
    assert_eq!(out["files_removed"], 1);
    assert_eq!(out["class_lists_for_all"], json!(["7b"]));
    let s = engine.state();
    assert!(s.projects.iter().all(|p| p.id != pid));
    assert!(s.project_files.is_empty() && !std::path::Path::new(&copy).exists(), "the project's files are gone, on disk too");
    assert_eq!(s.conversation(&moved).unwrap().project_id, None, "chats stay and leave the project");
    assert!(s.trash.iter().any(|c| c.id == inside && c.project_id.is_none()), "chats in the trash leave it too");
    assert!(s.privacy.lists.iter().any(|l| l.id == only_here && l.project_id.is_none()), "its own list now protects every chat");
    assert!(engine.call("project.delete", json!({"id": pid})).is_err());

    // Removing a class list takes it out of the projects that named it.
    engine.call("privacy.project_lists", json!({"project": other, "lists": [named]})).unwrap();
    engine.call("privacy.list_remove", json!({"id": named})).unwrap();
    assert!(engine.state().projects.iter().all(|p| p.class_lists.is_empty()));
    let _ = std::fs::remove_dir_all(dir);
}

/// The project's instructions and files go along in the request body of every chat in the
/// project, read again for each request, and in no chat outside it.
#[test]
fn project_instructions_and_files_reach_the_request_body() {
    let (engine, seen) = engine_with_recording("Gern.");
    let pid = engine.call("project.create", json!({"name": "Mathe 7b", "instructions": "Klassenstufe 7, Lehrplan Bayern, freundlicher Ton."})).unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    let dir = temp_dir("request");
    let txt = dir.join("merksatz.txt");
    std::fs::write(&txt, "Merksatz Bruchrechnung: Zähler mal Zähler, Nenner mal Nenner.").unwrap();
    engine.call("project.file_add", json!({"project": pid, "path": txt.display().to_string()})).unwrap();
    // The original may go away: the copy in the data folder and the text in the store remain.
    std::fs::remove_file(&txt).unwrap();
    let posts = || seen.lock().unwrap().iter().filter(|r| r.starts_with("POST")).cloned().collect::<Vec<_>>();

    engine.call("chat.new", json!({"project": pid})).unwrap();
    engine.call("chat.send", json!({"text": "Plane eine Stunde"})).unwrap();
    engine.call("chat.send", json!({"text": "Und eine zweite"})).unwrap();
    for body in posts() {
        assert!(body.contains("Klassenstufe 7, Lehrplan Bayern, freundlicher Ton."), "instructions missing: {body}");
        assert!(body.contains("Zähler mal Zähler, Nenner mal Nenner"), "file missing: {body}");
    }
    assert_eq!(posts().len(), 2);

    // Changed instructions apply to the next request.
    engine.call("project.update", json!({"id": pid, "instructions": "Klassenstufe 8."})).unwrap();
    engine.call("chat.send", json!({"text": "Und eine dritte"})).unwrap();
    let last = posts().pop().unwrap();
    assert!(last.contains("Klassenstufe 8.") && !last.contains("Lehrplan Bayern"), "{last}");

    // A chat outside the project gets neither.
    engine.call("chat.new", json!({"project": null})).unwrap();
    engine.call("chat.send", json!({"text": "Ohne Projekt"})).unwrap();
    let outside = posts().pop().unwrap();
    assert!(!outside.contains("Klassenstufe") && !outside.contains("Zähler mal Zähler"), "{outside}");
    // Moved in, it gets both.
    let conv = engine.state().current.clone().unwrap();
    engine.call("chat.move", json!({"id": conv, "project": pid})).unwrap();
    engine.call("chat.send", json!({"text": "Jetzt im Projekt"})).unwrap();
    let inside = posts().pop().unwrap();
    assert!(inside.contains("Klassenstufe 8.") && inside.contains("Zähler mal Zähler"), "{inside}");
    let _ = std::fs::remove_dir_all(dir);
}
