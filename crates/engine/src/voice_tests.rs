//! #232: AIS.chat's audio features. The voices of the instance and the person's speech settings
//! come from the page; a read-aloud carries the voice (the assistant's or character's own, else
//! the one chosen here, else AIS.chat's default) and the chat it belongs to; „Nur Sprache“ comes
//! from the character, the setting here or AIS.chat. A scripted AIS.chat answers; nothing is
//! played (engines in memory have no devices) and nothing costs.

use std::sync::{Arc, Mutex};

use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{Engine, Options};

/// The speech requests seen: path and JSON body.
type Seen = Arc<Mutex<Vec<(String, Value)>>>;

/// A signed-in AIS.chat with two voices, Katja as the person's default there and „Nur Sprache“
/// on; one chat in its history. Records the bodies of the speech requests.
fn ais_with_voices(engine: &Engine) -> (String, Seen) {
    let seen: Seen = Arc::default();
    let rec = seen.clone();
    let base = engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let rec = rec.clone();
                tokio::spawn(async move {
                    // The whole request: the head, then as many bytes as it announces.
                    let mut buf = Vec::new();
                    let mut chunk = vec![0u8; 1 << 16];
                    loop {
                        let n = sock.read(&mut chunk).await.unwrap_or(0);
                        if n == 0 {
                            break;
                        }
                        buf.extend_from_slice(&chunk[..n]);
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
                    }
                    let req = String::from_utf8_lossy(&buf).to_string();
                    let authed = req.contains("ais-chat-app.authjs.session-token=good");
                    let page = |row: &str| format!("<script>self.__next_f.push([1,{}])</script>", serde_json::to_string(&format!("{row}\n")).unwrap());
                    let (status, ctype, body) = if !authed {
                        ("307 Temporary Redirect\r\nlocation: /login", "text/plain", String::new())
                    } else if req.starts_with("GET /api/auth/session") {
                        ("200 OK", "application/json", r#"{"user":{"firstName":"Ada","lastName":"Lehrerin"},"expires":"2030-01-01"}"#.to_string())
                    } else if req.starts_with("GET /api/conversations") {
                        ("200 OK", "application/json", r#"{"conversations":[{"id":"r1","name":"Alter Chat","updatedAt":"2026-11-01"}]}"#.to_string())
                    } else if req.starts_with("GET /d/r1") {
                        ("200 OK", "text/html", page(r#"5:{"messages":[{"id":"u1","role":"user","content":"Hallo AIS"},{"id":"a1","role":"assistant","content":"Hallo zurück"}]}"#))
                    } else if req.starts_with("GET / ") {
                        // The props of AIS.chat's UserSettingsProvider (chat layout).
                        let row = r#"3:{"models":[{"id":"m-uuid","name":"gpt","displayName":"GPT","priceMetadata":{"type":"text"}}],"x":["$","$L9",null,{"settings":{"defaultSpeechVoice":"de-DE-Katja","defaultIsSpeechOnly":true},"speechVoices":[{"name":"de-DE-Katja","displayName":"Katja"},{"name":"de-DE-Conrad","displayName":"Conrad"}]}]}"#;
                        ("200 OK", "text/html", page(row))
                    } else if req.starts_with("POST /api/v1/speech/") {
                        let path = req.split_whitespace().nth(1).unwrap_or("").to_string();
                        let body = req.split_once("\r\n\r\n").map_or("", |(_, b)| b);
                        rec.lock().unwrap().push((path, serde_json::from_str(body).unwrap_or(Value::Null)));
                        ("200 OK", "audio/mpeg", "\u{7f}MP3".to_string())
                    } else {
                        ("404 Not Found", "text/plain", String::new())
                    };
                    let _ = sock.write_all(format!("HTTP/1.1 {status}\r\ncontent-type: {ctype}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes()).await;
                });
            }
        });
        format!("http://{addr}")
    });
    engine.call("backend.update", json!({"id": "ais-chat", "base_url": base})).unwrap();
    engine.call("backend.login", json!({"id": "ais-chat", "secret": "good"})).unwrap();
    (base, seen)
}

#[test]
fn voices_from_ais_chat_and_the_voice_each_read_aloud_takes() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let (_, seen) = ais_with_voices(&engine);
    let last = || seen.lock().unwrap().last().cloned().unwrap();

    // The list and the person's choices in AIS.chat; reading takes AIS.chat's default voice.
    let v = engine.call("voice.voices", json!({})).unwrap();
    assert_eq!(v["voices"], json!([{"name": "de-DE-Katja", "display_name": "Katja"}, {"name": "de-DE-Conrad", "display_name": "Conrad"}]));
    assert_eq!((v["ais_default_voice"].as_str(), v["ais_speech_only"].as_bool()), (Some("de-DE-Katja"), Some(true)));
    assert_eq!(v["reads_with"], "de-DE-Katja");

    // A voice chosen here wins; one the instance does not offer is passed over.
    engine.call("settings.set", json!({"key": "voice", "value": "de-DE-Conrad"})).unwrap();
    assert_eq!(engine.call("voice.voices", json!({})).unwrap()["reads_with"], "de-DE-Conrad");
    engine.call("settings.set", json!({"key": "voice", "value": "gibt-es-nicht"})).unwrap();
    assert_eq!(engine.call("voice.voices", json!({})).unwrap()["reads_with"], "de-DE-Katja");
    engine.call("settings.set", json!({"key": "voice", "value": "de-DE-Conrad"})).unwrap();

    // A chat at AIS.chat the person wrote in: its id goes along, so the cost lands on it.
    engine.call("remote.import", json!({"backend": "ais-chat", "id": "r1"})).unwrap();
    engine.block_on(crate::voice::synthesize(engine.ctx(), "Hallo **Welt**", Some("r1"))).unwrap();
    assert_eq!(last(), ("/api/v1/speech/stream".to_string(), json!({"text": "Hallo Welt", "voice": "de-DE-Conrad", "conversationId": "r1"})));
    // Text outside a chat: no chat id.
    engine.block_on(crate::voice::synthesize(engine.ctx(), "Probe", None)).unwrap();
    assert_eq!(last().1, json!({"text": "Probe", "voice": "de-DE-Conrad"}));

    // A character with its own voice reads with it, and its „Nur Sprache“ holds.
    let character = aiscraft_core::PersonaInfo {
        kind: aiscraft_core::PersonaKind::Character,
        id: "goethe".into(),
        name: "Goethe".into(),
        description: None,
        own: false,
        initial_message: Some("Seid gegrüßt!".into()),
        exercise: None,
        prompt_suggestions: Vec::new(),
        model_id: None,
        picture_url: None,
        favorite: false,
        web_search: None,
        updated_at: None,
        popularity: 0,
        sharing: Default::default(),
        filters: Default::default(),
        voice: Some("de-DE-Katja".into()),
        speech_only: true,
    };
    engine.ctx().update(|s| {
        if let Some(b) = s.backends.iter_mut().find(|b| b.config.id == "ais-chat") {
            b.personas = Some(vec![character.clone()]);
        }
        if let Some(c) = s.conversations.iter_mut().find(|c| c.id == "r1") {
            c.persona = Some(character.persona());
        }
    });
    engine.block_on(crate::voice::synthesize(engine.ctx(), "Seid gegrüßt!", Some("r1"))).unwrap();
    assert_eq!(last().1["voice"], "de-DE-Katja");
    assert!(crate::voice::speech_only_for(&engine.state(), Some("r1")));

    // „Nur Sprache“ without a character: as in AIS.chat until chosen here.
    assert!(crate::voice::speech_only_for(&engine.state(), None), "AIS.chat says on");
    engine.call("settings.set", json!({"key": "speech_only", "value": false})).unwrap();
    assert!(!crate::voice::speech_only_for(&engine.state(), None), "chosen here: off");
    assert!(crate::voice::speech_only_for(&engine.state(), Some("r1")), "the character still reads aloud");
    engine.call("settings.set", json!({"key": "speech_only", "value": null})).unwrap();
    assert!(crate::voice::speech_only_for(&engine.state(), None), "back to AIS.chat's choice");

    // The sample: AIS.chat's own sentence in that voice. Playing it needs devices (none here).
    let e = engine.call("voice.preview", json!({"voice": "de-DE-Conrad"})).unwrap_err();
    assert_eq!(e.kind, aiscraft_core::ErrorKind::Unsupported, "{e:?}");
    let audio = engine.block_on(crate::voice::preview_audio(engine.ctx(), "de-DE-Conrad")).unwrap();
    assert!(!audio.is_empty());
    assert_eq!(last(), ("/api/v1/speech/preview".to_string(), json!({"voice": "de-DE-Conrad"})));
    assert!(engine.call("voice.preview", json!({})).is_err(), "a voice is needed");
}

/// Without AIS.chat there are no voices to choose; the setting stays empty.
#[test]
fn voices_need_ais_chat() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let e = engine.call("voice.voices", json!({})).unwrap_err();
    assert_eq!(e.kind, aiscraft_core::ErrorKind::Unsupported);
    assert!(engine.state().settings.voice.is_empty() && engine.state().settings.speech_only.is_none());
    assert!(!crate::voice::speech_only_for(&engine.state(), None));
}
