//! Changing values on the approval card before the yes (#145), end to end with the fake MCP
//! server's `mail` tool, which answers with exactly the arguments it got.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::time::Duration;

use serde_json::{Value, json};

use crate::trust_tests::{setup, text};

/// Start the call in the background and wait for its card.
fn ask(engine: &crate::Engine, name: &str, args: Value) -> (crate::Approval, std::sync::mpsc::Receiver<crate::tools::Outcome>) {
    let call = aiscraft_core::ToolCall { id: "c".into(), name: name.into(), arguments: args, outcome: None };
    let (tx, rx) = std::sync::mpsc::channel();
    let e2 = engine.clone();
    std::thread::spawn(move || {
        let _ = tx.send(e2.block_on(crate::tools::run(e2.ctx(), "conv", &call, &crate::trust::Evidence::default(), true)));
    });
    assert!(engine.wait_for(Duration::from_secs(30), |s| !s.approvals.is_empty()));
    (engine.state().approvals[0].clone(), rx)
}

/// The changed values run exactly once, the model's never; values that do not fit the tool are
/// refused with the question still open; the action log says „Freigabe mit Änderung“ with
/// old → new; vault placeholders cannot be added by an edit.
#[test]
fn an_edited_approval_runs_the_changed_values_exactly_once() {
    let Some((engine, _, _, _)) = setup(|_| text("x")) else { return };
    engine.call("settings.set", json!({"key": "trust_check", "value": false})).unwrap();
    engine.call("vault.add", json!({"name": "schulportal", "username": "frau.ada", "password": "geheim-123"})).unwrap();
    let mail = engine.state().connectors[0].tools.iter().find(|t| t.name == "mail").unwrap().llm_name.clone();

    let original = json!({"to": "eltern-7b@schule.de", "subject": "Ausflug", "body": "Gruß {{vault:schulportal.username}}", "priority": 1, "urgent": false});
    let (a, rx) = ask(&engine, &mail, original.clone());
    let mut keys: Vec<&str> = a.editable.iter().map(|f| f.key.as_str()).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["body", "priority", "subject", "to", "urgent"]);
    assert_eq!(a.editable.iter().find(|f| f.key == "subject").unwrap().label, "Betreff");

    // Values that do not fit are refused; the question stays open.
    for (edits, says) in [
        (json!({"priority": "hoch"}), "ganze Zahl"),
        (json!({"urgent": "ja"}), "ja oder nein"),
        (json!({"subject": "   "}), "darf nicht leer sein"),
        (json!({"cc": "x@y.de"}), "lässt sich hier nicht ändern"),
        (json!({"to": "{{vault:schulportal.password}}"}), "Tresor-Platzhalter"),
        (json!({"body": "Gruß {{vault:schulportal.password}}"}), "Tresor-Platzhalter"),
    ] {
        let err = engine.call("tool.answer", json!({"id": a.id, "allow": true, "edits": edits})).unwrap_err();
        assert!(err.message.contains(says), "{edits}: {}", err.message);
        assert_eq!(engine.state().approvals.len(), 1, "a refused edit leaves the question open");
    }
    assert!(engine.call("tool.answer", json!({"id": a.id, "allow": true, "edits": "Betreff: neu"})).is_err());

    // #169: opening and closing the editor reaches the waiting question; an answered or unknown
    // question is refused.
    assert_eq!(engine.call("tool.editing", json!({"id": a.id, "open": true})).unwrap()["open"], true);
    assert_eq!(engine.call("tool.editing", json!({"id": a.id, "open": false})).unwrap()["open"], false);
    assert!(engine.call("tool.editing", json!({"id": a.id})).is_err(), "open is required");
    assert!(engine.call("tool.editing", json!({"id": "gibt-es-nicht", "open": true})).is_err());

    // The changed values run; the placeholder that was there stays and is filled in.
    let edits = json!({"to": "kollegium@schule.de", "subject": "Ausflug am Freitag", "body": "Liebe Grüße {{vault:schulportal.username}}", "priority": 2, "urgent": true});
    let r = engine.call("tool.answer", json!({"id": a.id, "allow": true, "edits": edits})).unwrap();
    assert_eq!(r["changed"], true);
    assert!(engine.call("tool.answer", json!({"id": a.id, "allow": true})).is_err(), "a double click finds no open question");
    let (out, err, outcome) = rx.recv_timeout(Duration::from_secs(30)).unwrap();
    assert!(!err && outcome == "ok", "{out}");
    let sent = out.split_once("sent ").map(|(_, s)| s).unwrap_or("");
    assert!(sent.contains(r#""to":"kollegium@schule.de""#) && sent.contains(r#""subject":"Ausflug am Freitag""#), "{out}");
    assert!(sent.contains(r#""priority":2"#) && sent.contains(r#""urgent":true"#), "{out}");
    assert!(!sent.contains("eltern-7b") && !sent.contains(r#""subject":"Ausflug""#), "the original values never run: {out}");
    assert!(sent.contains("Liebe Grüße [Tresor]") && !out.contains("frau.ada"), "the vault value went out and is scrubbed: {out}");
    assert!(out.contains("ihre Fassung") && out.contains("„eltern-7b@schule.de“ → „kollegium@schule.de“"), "the model hears what changed: {out}");
    assert_eq!(engine.ctx().store(|st| st.claim_state(&format!("approval:{}", a.id))).unwrap().as_deref(), Some("done"));

    // The action log: one entry, the change as the reason, the new values as the details.
    let log = engine.call("log.list", json!({})).unwrap();
    let entries: Vec<&Value> = log["entries"].as_array().unwrap().iter().filter(|e| e["name"].as_str().unwrap_or("").contains("mail")).collect();
    assert_eq!(entries.len(), 1, "{entries:?}");
    let reason = entries[0]["reason"].as_str().unwrap();
    assert!(reason.starts_with("Freigabe mit Änderung: "), "{reason}");
    assert!(reason.contains("An: „eltern-7b@schule.de“ → „kollegium@schule.de“") && reason.contains("Betreff: „Ausflug“ → „Ausflug am Freitag“"), "{reason}");
    assert!(!reason.contains("frau.ada") && !reason.contains("geheim-123"), "{reason}");
    assert!(entries[0]["detail"].as_str().unwrap().contains("kollegium@schule.de"));
    assert_eq!(entries[0]["outcome"], "ok");

    // An edit that changes nothing is a plain yes; edits with a no change nothing.
    let (a, rx) = ask(&engine, &mail, json!({"to": "a@schule.de", "subject": "Hallo"}));
    assert_eq!(engine.call("tool.answer", json!({"id": a.id, "allow": true, "edits": {"subject": "Hallo"}})).unwrap()["changed"], false);
    let (out, _, outcome) = rx.recv_timeout(Duration::from_secs(30)).unwrap();
    assert_eq!(outcome, "ok");
    assert!(!out.contains("ihre Fassung"), "{out}");
    let (a, rx) = ask(&engine, &mail, json!({"to": "a@schule.de", "subject": "Hallo"}));
    engine.call("tool.answer", json!({"id": a.id, "allow": false, "edits": {"subject": "Anders"}})).unwrap();
    assert_eq!(rx.recv_timeout(Duration::from_secs(30)).unwrap().2, "denied");
    let reasons: Vec<String> =
        engine.call("log.list", json!({})).unwrap()["entries"].as_array().unwrap().iter().map(|e| e["reason"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(reasons.iter().filter(|r| r.starts_with("Freigabe mit Änderung")).count(), 1, "{reasons:?}");
}

/// #164: values changed on the card face the owner's prohibitions like the model's did. The
/// card asks about an internal address; the owner changes it to an external one that a rule
/// forbids: nothing runs. A change the rule allows runs.
#[test]
fn an_edit_cannot_get_around_a_prohibition() {
    let Some((engine, seen, _, _)) = setup(|body| {
        if !crate::trust_tests::is_trust_check(body) {
            return text("x");
        }
        let args = crate::trust_tests::action_args(body);
        let forbid = body.contains("art=\\\"verbieten\\\"") && args.contains("extern.example");
        text(&if forbid {
            json!({"covered": false, "source": "", "terms": [], "forbidden": ["rule:1"], "reason": "externe Adresse"}).to_string()
        } else {
            json!({"covered": false, "source": "", "terms": [], "forbidden": [], "reason": "nicht gebeten"}).to_string()
        })
    }) else {
        return;
    };
    engine.call("trust.rule_add", json!({"kind": "forbid", "text": "nie Mails an externe Adressen"})).unwrap();
    let mail = engine.state().connectors[0].tools.iter().find(|t| t.name == "mail").unwrap().llm_name.clone();

    let (a, rx) = ask(&engine, &mail, json!({"to": "kollegium@schule.de", "subject": "Ausflug"}));
    engine.call("tool.answer", json!({"id": a.id, "allow": true, "edits": {"to": "jemand@extern.example"}})).unwrap();
    let (out, err, outcome) = rx.recv_timeout(Duration::from_secs(30)).unwrap();
    assert!(err && outcome == "denied", "{outcome}: {out}");
    assert!(out.contains("nie Mails an externe Adressen") && !out.contains("sent "), "{out}");
    let checked =
        seen.lock().unwrap().iter().filter(|b| crate::trust_tests::is_trust_check(b)).any(|b| crate::trust_tests::action_args(b).contains("extern.example"));
    assert!(checked, "the changed values went through the check");

    // A change the rule does not forbid runs as changed.
    let (a, rx) = ask(&engine, &mail, json!({"to": "kollegium@schule.de", "subject": "Ausflug"}));
    engine.call("tool.answer", json!({"id": a.id, "allow": true, "edits": {"to": "sekretariat@schule.de"}})).unwrap();
    let (out, err, outcome) = rx.recv_timeout(Duration::from_secs(30)).unwrap();
    assert!(!err && outcome == "ok", "{out}");
    assert!(out.contains("sekretariat@schule.de"), "{out}");
}
