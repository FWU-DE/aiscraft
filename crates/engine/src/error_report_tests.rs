use serde_json::json;

#[test]
fn failures_are_kept_anonymised_shown_exported_and_cleared() {
    let engine = crate::Engine::open(crate::Options { data_dir: None, secrets: Some(crate::Secrets::memory()) }).unwrap();
    assert!(engine.call("errors.show", json!({})).unwrap()["text"].as_str().unwrap().contains("Keine Fehler aufgezeichnet"));
    let e = aiscraft_core::Error::network("Server nicht erreichbar: https://ki.privat-schule.de/v1 (Technische Angabe: von lehrer@schule.de)");
    crate::error_report::record(&engine.ctx, "gibt-es-nicht", "m", "Antwort", &e);
    crate::error_report::record(&engine.ctx, "gibt-es-nicht", "m", "Antwort", &e); // the same again takes one line
    crate::error_report::record(&engine.ctx, "x", "m", "Antwort", &aiscraft_core::Error::cancelled()); // a stop is no error
    let shown = engine.call("errors.show", json!({})).unwrap();
    assert_eq!(shown["entries"], 1, "{shown}");
    let text = shown["text"].as_str().unwrap();
    assert!(text.contains("Netzwerk") && text.contains("<Server>") && text.contains("<E-Mail>"), "{text}");
    assert!(!text.contains("privat-schule") && !text.contains("lehrer@"), "{text}");
    let path = std::env::temp_dir().join(format!("aiscraft-fehler-{}.txt", std::process::id()));
    assert!(engine.call("errors.export", json!({"path": ""})).is_err());
    engine.call("errors.export", json!({"path": path.display().to_string()})).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("<Server>"));
    let _ = std::fs::remove_file(path);
    engine.call("errors.clear", json!({})).unwrap();
    assert_eq!(engine.call("errors.show", json!({})).unwrap()["entries"], 0);
}
