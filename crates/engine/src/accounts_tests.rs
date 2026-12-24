//! Connected apps (#26): the catalog, the OAuth sign-in against a local authorization server
//! (PKCE, refresh, wrong state, timeout), Microsoft Graph and CalDAV against scripted servers.
//! No browser opens: the tests play the browser by requesting the loopback address.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use base64::Engine as _;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use crate::{Engine, Options};

#[derive(Default)]
struct Srv {
    /// The PKCE challenge the "browser" saw on the sign-in page.
    challenge: Option<String>,
    redirect_uri: Option<String>,
    /// The first access token no longer works (the server revoked it).
    reject_first: bool,
    /// The authorization server names a revocation endpoint (RFC 7009) …
    revocation: bool,
    /// What the metadata names as issuer instead of its own address; empty: nothing at all.
    issuer: Option<String>,
    /// … at another address than its own.
    revocation_at: Option<String>,
    /// … which answers with an error.
    revocation_fails: bool,
    /// Every request: method, path and body.
    seen: Vec<String>,
}

type Shared = Arc<Mutex<Srv>>;

async fn read_request(sock: &mut tokio::net::TcpStream) -> String {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        let n = sock.read(&mut chunk).await.unwrap_or(0);
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
        let s = String::from_utf8_lossy(&buf).to_string();
        if let Some(end) = s.find("\r\n\r\n") {
            let len = s[..end]
                .lines()
                .find_map(|l| l.to_ascii_lowercase().strip_prefix("content-length:").map(|v| v.trim().parse::<usize>().unwrap_or(0)))
                .unwrap_or(0);
            if buf.len() >= end + 4 + len {
                break;
            }
        }
    }
    String::from_utf8_lossy(&buf).to_string()
}

async fn respond(sock: &mut tokio::net::TcpStream, status: &str, ctype: &str, body: &str) {
    let _ = sock
        .write_all(format!("HTTP/1.1 {status}\r\ncontent-type: {ctype}\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{body}", body.len()).as_bytes())
        .await;
}

fn form_value(body: &str, key: &str) -> String {
    aiscraft_backends::oauth::query_pairs(body).into_iter().find(|(k, _)| k == key).map(|(_, v)| v).unwrap_or_default()
}

const CALDAV_AUTH: &str = "lehrerin:app-geheim";

/// One server for the authorization server, Graph and CalDAV.
fn server(engine: &Engine, shared: Shared) -> String {
    engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let shared = shared.clone();
                tokio::spawn(async move {
                    let req = read_request(&mut sock).await;
                    let head = req.split("\r\n\r\n").next().unwrap_or("").to_string();
                    let body = req.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default();
                    let line = head.lines().next().unwrap_or("").to_string();
                    let mut parts = line.split(' ');
                    let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
                    let path = target.split('?').next().unwrap_or("").to_string();
                    let auth = head.lines().find_map(|l| l.to_ascii_lowercase().starts_with("authorization:").then(|| l[14..].trim().to_string())).unwrap_or_default();
                    shared.lock().unwrap().seen.push(format!("{method} {target} {body}"));
                    if method == "POST" && path.ends_with("/revoke") {
                        // Like Google: the access token ended with the refresh token.
                        let status = if form_value(&body, "token").starts_with("RT") { "200 OK" } else { "400 Bad Request" };
                        respond(&mut sock, status, "application/json", "{}").await;
                        return;
                    }
                    // The authorization server.
                    if method == "POST" && path.ends_with("/token") {
                        let grant = form_value(&body, "grant_type");
                        let (status, out) = if grant == "authorization_code" {
                            let s = shared.lock().unwrap();
                            let verifier = form_value(&body, "code_verifier");
                            let pkce_ok = s.challenge.as_deref() == Some(aiscraft_backends::oauth::challenge(&verifier).as_str());
                            let redirect_ok = s.redirect_uri.as_deref() == Some(form_value(&body, "redirect_uri").as_str());
                            if form_value(&body, "code") == "CODE1" && pkce_ok && redirect_ok && form_value(&body, "client_id") == "cid" {
                                ("200 OK", json!({"access_token": "AT1", "refresh_token": "RT1", "expires_in": 3600, "token_type": "Bearer"}))
                            } else {
                                ("400 Bad Request", json!({"error": "invalid_grant", "error_description": "PKCE oder Code falsch"}))
                            }
                        } else if grant == "refresh_token" && form_value(&body, "refresh_token") == "RT1" {
                            ("200 OK", json!({"access_token": "AT2", "expires_in": 3600}))
                        } else {
                            ("400 Bad Request", json!({"error": "invalid_grant"}))
                        };
                        respond(&mut sock, status, "application/json", &out.to_string()).await;
                        return;
                    }
                    // CalDAV, with basic auth.
                    if path.starts_with("/dav/") {
                        let want = format!("basic {}", base64::engine::general_purpose::STANDARD.encode(CALDAV_AUTH));
                        if !auth.eq_ignore_ascii_case(&want) {
                            respond(&mut sock, "401 Unauthorized", "text/plain", "nein").await;
                            return;
                        }
                        let xml = if method == "PROPFIND" && path == "/dav/" {
                            r#"<?xml version="1.0"?><d:multistatus xmlns:d="DAV:" xmlns:C="urn:ietf:params:xml:ns:caldav">
<d:response><d:href>/dav/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
<d:response><d:href>/dav/schule/</d:href><d:propstat><d:prop><d:resourcetype><d:collection/><C:calendar/></d:resourcetype><d:displayname>Schule</d:displayname></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>
</d:multistatus>"#
                        } else if method == "REPORT" && path == "/dav/schule/" && body.contains("time-range") {
                            "<?xml version=\"1.0\"?><d:multistatus xmlns:d=\"DAV:\" xmlns:c=\"urn:ietf:params:xml:ns:caldav\"><d:response><d:href>/dav/schule/1.ics</d:href><d:propstat><d:prop><c:calendar-data>BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\nUID:1\r\nSUMMARY:Elternabend 7b\r\nDTSTART:20261203T170000Z\r\nDTEND:20261203T183000Z\r\nLOCATION:Aula\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n</c:calendar-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response></d:multistatus>"
                        } else {
                            respond(&mut sock, "404 Not Found", "text/plain", "").await;
                            return;
                        };
                        respond(&mut sock, "207 Multi-Status", "application/xml; charset=utf-8", xml).await;
                        return;
                    }
                    // Microsoft Graph.
                    let reject_first = shared.lock().unwrap().reject_first;
                    let token_ok = auth == "Bearer AT2" || (auth == "Bearer AT1" && !reject_first);
                    if !token_ok {
                        respond(&mut sock, "401 Unauthorized", "application/json", r#"{"error":{"code":"InvalidAuthenticationToken","message":"Token abgelaufen"}}"#).await;
                        return;
                    }
                    let out = match (method.as_str(), path.as_str()) {
                        ("GET", "/v1.0/me/mailFolders/inbox/messages") => json!({"value": [{"id": "m1", "subject": "Klassenfahrt 7b", "receivedDateTime": "2026-11-20T08:00:00Z",
                            "from": {"emailAddress": {"name": "Schulleitung", "address": "leitung@schule.example"}}, "bodyPreview": "Liebe Kolleginnen"}]}),
                        ("GET", "/v1.0/me/calendarView") => json!({"value": [{"subject": "Zeugniskonferenz", "isAllDay": false,
                            "start": {"dateTime": "2026-12-04T13:00:00.0000000", "timeZone": "UTC"}, "end": {"dateTime": "2026-12-04T15:00:00.0000000", "timeZone": "UTC"},
                            "location": {"displayName": "Lehrerzimmer"}}]}),
                        ("POST", "/v1.0/me/events") => json!({"id": "ev1"}),
                        _ => {
                            respond(&mut sock, "404 Not Found", "application/json", r#"{"error":{"message":"gibt es nicht"}}"#).await;
                            return;
                        }
                    };
                    respond(&mut sock, "200 OK", "application/json", &out.to_string()).await;
                });
            }
        });
        format!("http://{addr}")
    })
}

#[derive(Clone, Copy, PartialEq)]
enum Browser {
    /// Signs in and comes back with the code and the right state.
    SignsIn,
    /// Comes back with a state that belongs to another sign-in.
    WrongState,
    /// The person cancels.
    Cancels,
    /// Never comes back.
    Gone,
}

/// Plays the browser: reads the sign-in address and requests the loopback redirect.
fn browser(shared: Shared, how: Browser) -> crate::accounts::Opener {
    Arc::new(move |url: &str| {
        let q = url.split_once('?').map(|(_, q)| q).unwrap_or("");
        let get = |k: &str| aiscraft_backends::oauth::query_pairs(q).into_iter().find(|(n, _)| n == k).map(|(_, v)| v).unwrap_or_default();
        assert_eq!(get("code_challenge_method"), "S256");
        assert_eq!(get("response_type"), "code");
        let redirect = get("redirect_uri");
        assert!(redirect.starts_with("http://127.0.0.1:"), "{redirect}");
        {
            let mut s = shared.lock().unwrap();
            s.challenge = Some(get("code_challenge"));
            s.redirect_uri = Some(redirect.clone());
            s.seen.push(format!("SCOPE {}", get("scope")));
            s.seen.push(format!("CLIENT {} RESOURCE {}", get("client_id"), get("resource")));
        }
        let back = match how {
            Browser::SignsIn => format!("{redirect}?code=CODE1&state={}", aiscraft_backends::oauth::encode(&get("state"))),
            Browser::WrongState => format!("{redirect}?code=CODE1&state=fremd"),
            Browser::Cancels => {
                format!("{redirect}?error=access_denied&error_description=abgebrochen&state={}", aiscraft_backends::oauth::encode(&get("state")))
            }
            Browser::Gone => return Ok(()),
        };
        std::thread::spawn(move || {
            let rest = back.strip_prefix("http://").unwrap();
            let (host, path) = rest.split_at(rest.find('/').unwrap());
            let mut s = std::net::TcpStream::connect(host).unwrap();
            // A favicon request first, as browsers do: it must not end the sign-in.
            let _ = s.write_all(b"GET /favicon.ico HTTP/1.1\r\nHost: x\r\n\r\n");
            let mut sink = String::new();
            let _ = s.read_to_string(&mut sink);
            let mut s = std::net::TcpStream::connect(host).unwrap();
            s.write_all(format!("GET {path} HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).unwrap();
            let mut page = String::new();
            let _ = s.read_to_string(&mut page);
        });
        Ok(())
    })
}

fn setup(how: Browser, timeout: Duration) -> (Engine, Shared, String) {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let shared: Shared = Arc::default();
    let origin = server(&engine, shared.clone());
    engine.ctx().0.accounts.set_test(Some(origin.clone()), Some(browser(shared.clone(), how)), timeout);
    // No model behind the trust check in these tests.
    engine.call("settings.set", json!({"key": "trust_check", "value": false})).unwrap();
    (engine, shared, origin)
}

fn tool_name(engine: &Engine, id: &str, tool: &str) -> String {
    engine.state().connectors.iter().find(|k| k.id == id).unwrap().tools.iter().find(|t| t.name == tool).unwrap().llm_name.clone()
}

#[test]
fn connector_catalog_lists_filters_and_every_entry_is_well_formed() {
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let all = engine.call("connector.catalog", json!({})).unwrap();
    assert_eq!(all["categories"], json!(["Mail", "Kalender", "Dateien", "Zusammenarbeit"]));
    let entries = all["entries"].as_array().unwrap();
    assert!(entries.len() >= 7);
    let mut ids = std::collections::HashSet::new();
    for e in crate::accounts::catalog("", "") {
        assert!(ids.insert(e.id), "{} twice", e.id);
        assert!(!e.name.is_empty() && !e.description.is_empty() && !e.runs.is_empty() && !e.setup_hint.is_empty() && !e.reads.is_empty(), "{}", e.id);
        assert!(!e.categories.is_empty() && e.categories.iter().all(|c| crate::accounts::catalog_categories().contains(c)), "{}", e.id);
        let keys: std::collections::HashSet<_> = e.fields.iter().map(|f| f.key).collect();
        assert_eq!(keys.len(), e.fields.len(), "{}: field keys unique", e.id);
        match e.provider {
            "microsoft" | "google" => {
                assert_eq!(e.auth, "oauth", "{}", e.id);
                assert!(!e.read_scopes.is_empty() && keys.contains("client_id"), "{}", e.id);
                // Read-only by default: no scope that writes unless writing is ticked.
                assert!(e.read_scopes.iter().all(|s| !s.contains("ReadWrite") && !s.contains("compose") && !s.ends_with("calendar.events")), "{}", e.id);
            }
            "caldav" => assert_eq!(e.auth, "password"),
            "mcp" => {
                assert_eq!(e.auth, "own");
                // npx and uvx fetch what the command names on every start: an exact version.
                for org in [false, true] {
                    let cmd = crate::accounts::mcp_command(e.id, org);
                    let pkg = cmd.split_whitespace().find(|w| w.contains("mcp") && !w.starts_with('-')).unwrap();
                    let version = pkg.rsplit_once('@').map(|(_, v)| v).unwrap_or("");
                    assert!(version.split('.').count() == 3 && version.split('.').all(|n| n.parse::<u32>().is_ok()), "{}: {cmd}", e.id);
                }
            }
            "mcp-http" => {
                // A remote MCP server signing in in the browser (#231), with a default address.
                assert_eq!(e.auth, "oauth");
                assert!(keys.contains("url") && e.fields.iter().all(|f| !f.required), "{}", e.id);
            }
            other => panic!("unknown provider {other}"),
        }
        assert_eq!(e.writes.is_empty(), e.write_scopes.is_empty(), "{}: writes and write scopes go together", e.id);
        let tools = crate::accounts::tool_names(e.id);
        if e.provider != "mcp" && e.provider != "mcp-http" {
            assert!(tools.iter().any(|(_, w)| !w), "{}: reads something", e.id);
            assert_eq!(tools.iter().any(|(_, w)| *w), !e.writes.is_empty(), "{}: a write tool only with writes", e.id);
        }
    }
    let cal = engine.call("connector.catalog", json!({"category": "kalender"})).unwrap();
    let cal = cal["entries"].as_array().unwrap();
    assert!(cal.len() >= 3 && cal.iter().all(|e| e["categories"].as_array().unwrap().contains(&json!("Kalender"))));
    let found = engine.call("connector.catalog", json!({"query": "Nextcloud"})).unwrap();
    assert_eq!(found["entries"][0]["id"], "caldav");
    assert_eq!(found["entries"].as_array().unwrap().len(), 1);
    let both = engine.call("connector.catalog", json!({"query": "outlook", "category": "Mail"})).unwrap();
    let ids: Vec<&str> = both["entries"].as_array().unwrap().iter().map(|e| e["id"].as_str().unwrap()).collect();
    assert!(ids.contains(&"outlook-mail") && !ids.contains(&"outlook-calendar"), "{ids:?}");
    assert!(engine.call("connector.catalog", json!({"query": "gibtsnicht"})).unwrap()["entries"].as_array().unwrap().is_empty());
    assert!(engine.call("connector.catalog", json!({"category": "Fotos"})).is_err());
    // No secrets in what agents read.
    assert!(!all.to_string().contains("scope"));
}

#[test]
fn sign_in_with_pkce_reads_mail_and_renews_the_token() {
    let (engine, shared, _) = setup(Browser::SignsIn, Duration::from_secs(20));
    // The client ID comes from the person until AIS.ChatCraft has its own.
    let e = engine.call("connector.connect", json!({"entry": "outlook-mail"})).unwrap_err();
    assert!(e.message.contains("Client-ID") && e.message.contains("App-Registrierungen"), "{}", e.message);
    assert!(engine.call("connector.connect", json!({"entry": "gibtsnicht", "client_id": "cid"})).is_err());

    let out = engine.call("connector.connect", json!({"entry": "outlook-mail", "client_id": "cid", "tenant": "organizations"})).unwrap();
    let id = out["id"].as_str().unwrap().to_string();
    let scope = shared.lock().unwrap().seen.iter().find(|s| s.starts_with("SCOPE")).cloned().unwrap();
    assert!(scope.contains("Mail.Read") && scope.contains("offline_access") && !scope.contains("ReadWrite"), "read-only scopes: {scope}");
    assert!(shared.lock().unwrap().seen.iter().any(|s| s.starts_with("POST /organizations/oauth2/v2.0/token") && s.contains("code_verifier=")));
    let s = engine.state();
    let k = s.connectors.iter().find(|k| k.id == id).unwrap();
    assert_eq!(k.status, "connected");
    assert!(k.tools.iter().all(|t| t.read_only), "read only by default");
    assert!(k.tools.iter().all(|t| t.name != "mail_draft"));
    assert!(s.app_sign_in.is_none());
    // Tokens live in the keychain, not in the state or the database.
    let tokens = crate::accounts::load_secret(engine.ctx(), &id).tokens.unwrap();
    assert_eq!((tokens.access_token.as_str(), tokens.refresh_token.as_deref()), ("AT1", Some("RT1")));
    let state_json = serde_json::to_string(&*engine.state()).unwrap();
    assert!(!state_json.contains("AT1") && !state_json.contains("RT1"));

    // A read tool: in the composer, for backends without tools.
    let list = tool_name(&engine, &id, "mail_list");
    let r = engine.call("connector.insert", json!({"tool": list})).unwrap();
    assert!(r["text"].as_str().unwrap().contains("Klassenfahrt 7b"), "{r}");
    // The token is revoked: one refresh with the refresh token, then the call goes through.
    shared.lock().unwrap().reject_first = true;
    let r = engine.call("connector.insert", json!({"tool": list, "arguments": {"count": 3}})).unwrap();
    assert!(r["text"].as_str().unwrap().contains("Schulleitung"));
    assert!(shared.lock().unwrap().seen.iter().any(|s| s.contains("grant_type=refresh_token") && s.contains("refresh_token=RT1")));
    let tokens = crate::accounts::load_secret(engine.ctx(), &id).tokens.unwrap();
    assert_eq!((tokens.access_token.as_str(), tokens.refresh_token.as_deref()), ("AT2", Some("RT1")), "the refresh token is kept");
    // „Neu verbinden“ renews the token.
    engine.call("connector.refresh", json!({"id": id})).unwrap();

    // The code is worth nothing without the PKCE verifier.
    let client = aiscraft_backends::oauth::Client {
        auth_url: String::new(),
        token_url: crate::accounts::endpoint(engine.ctx(), "https://login.microsoftonline.com/x/oauth2/v2.0/token"),
        client_id: "cid".into(),
        client_secret: None,
        scopes: vec![],
        extra: vec![],
    };
    let redirect = shared.lock().unwrap().redirect_uri.clone().unwrap();
    let e = engine.block_on(aiscraft_backends::oauth::exchange(&client, "CODE1", "falscher-verifier", &redirect)).unwrap_err();
    assert!(e.message.contains("PKCE") || e.message.contains("invalid_grant"), "{}", e.message);

    // Switched off, the app does not run; removed, its keychain entry is gone.
    engine.call("connector.toggle", json!({"id": id, "enabled": false})).unwrap();
    assert!(engine.call("connector.insert", json!({"tool": list})).is_err());
    engine.call("connector.remove", json!({"id": id})).unwrap();
    assert!(engine.state().connectors.iter().all(|k| k.id != id));
    assert!(crate::accounts::load_secret(engine.ctx(), &id).tokens.is_none());
}

#[test]
fn a_wrong_state_a_cancel_a_timeout_and_no_browser_are_refused() {
    // A callback with another state is ignored (anything on this computer can reach the port);
    // the sign-in keeps waiting for the real browser until its time is up.
    let (engine, _, _) = setup(Browser::WrongState, Duration::from_millis(1500));
    let e = engine.call("connector.connect", json!({"entry": "outlook-calendar", "client_id": "cid"})).unwrap_err();
    assert!(e.message.contains("nicht rechtzeitig"), "{}", e.message);
    assert!(engine.state().connectors.is_empty(), "nothing is kept");

    let (engine, _, _) = setup(Browser::Cancels, Duration::from_secs(20));
    let e = engine.call("connector.connect", json!({"entry": "gmail", "client_id": "cid"})).unwrap_err();
    assert_eq!(e.kind, aiscraft_core::ErrorKind::Auth, "{}", e.message);
    assert!(e.message.contains("abgebrochen"));

    let (engine, _, _) = setup(Browser::Gone, Duration::from_millis(400));
    let e = engine.call("connector.connect", json!({"entry": "outlook-mail", "client_id": "cid"})).unwrap_err();
    assert!(e.message.contains("nicht rechtzeitig"), "{}", e.message);
    assert!(engine.state().app_sign_in.is_none(), "the waiting ends");
    assert!(engine.state().connectors.is_empty());

    // Engines in memory never open a browser.
    let engine = Engine::open(Options { data_dir: None, secrets: None }).unwrap();
    let e = engine.call("connector.connect", json!({"entry": "outlook-mail", "client_id": "cid"})).unwrap_err();
    assert_eq!(e.kind, aiscraft_core::ErrorKind::Unsupported);
    assert!(engine.call("connector.connect", json!({"entry": "outlook-mail", "client_id": "cid", "tenant": "a/../b"})).is_err());
}

#[test]
fn writing_needs_the_tick_and_the_owners_yes() {
    let (engine, shared, _) = setup(Browser::SignsIn, Duration::from_secs(20));
    let id =
        engine.call("connector.connect", json!({"entry": "outlook-calendar", "client_id": "cid", "write": true})).unwrap()["id"].as_str().unwrap().to_string();
    let scope = shared.lock().unwrap().seen.iter().find(|s| s.starts_with("SCOPE")).cloned().unwrap();
    assert!(scope.contains("Calendars.ReadWrite"), "{scope}");
    let create = tool_name(&engine, &id, "calendar_event_create");
    let events = tool_name(&engine, &id, "calendar_events");
    let k = engine.state().connectors.iter().find(|k| k.id == id).cloned().unwrap();
    assert!(!k.tools.iter().find(|t| t.name == "calendar_event_create").unwrap().read_only);
    // A write tool never goes into the composer.
    assert!(
        engine.call("connector.insert", json!({"tool": create, "arguments": {"title": "x", "start": "2026-12-01T10:00", "end": "2026-12-01T11:00"}})).is_err()
    );

    let ctx = engine.ctx().clone();
    let call = |name: &str, args: Value| aiscraft_core::ToolCall { id: crate::new_id(), name: name.into(), arguments: args, outcome: None };
    // Reading runs; without a person present, writing is refused.
    let ev = crate::trust::Evidence::default();
    let (text, failed, _) = engine.block_on(crate::tools::run(&ctx, "c1", &call(&events, json!({"from": "2026-12-01", "to": "2026-12-08"})), &ev, false));
    assert!(!failed && text.contains("Zeugniskonferenz") && text.contains("untrusted_tool_result"), "{text}");
    let args = json!({"title": "Elternsprechtag", "start": "2026-12-10T15:00", "end": "2026-12-10T18:00"});
    let (text, failed, label) = engine.block_on(crate::tools::run(&ctx, "c1", &call(&create, args.clone()), &ev, false));
    assert!(failed && label == "denied", "{text}");
    assert!(!shared.lock().unwrap().seen.iter().any(|s| s.starts_with("POST /v1.0/me/events")));
    // With the person there, the call asks; the yes runs it once.
    let (tx, rx) = std::sync::mpsc::channel();
    {
        let (engine2, ctx, c) = (engine.clone(), ctx.clone(), call(&create, args));
        std::thread::spawn(move || {
            let _ = tx.send(engine2.block_on(crate::tools::run(&ctx, "c1", &c, &crate::trust::Evidence::default(), true)));
        });
    }
    assert!(engine.wait_for(Duration::from_secs(20), |s| !s.approvals.is_empty()), "asks the owner");
    let a = engine.state().approvals[0].clone();
    assert!(a.label.contains("Termin anlegen"), "{}", a.label);
    engine.call("tool.answer", json!({"id": a.id, "allow": true})).unwrap();
    let (text, failed, _) = rx.recv_timeout(Duration::from_secs(20)).unwrap();
    assert!(!failed && text.contains("Termin angelegt"), "{text}");
    let posts: Vec<String> = shared.lock().unwrap().seen.iter().filter(|s| s.starts_with("POST /v1.0/me/events")).cloned().collect();
    assert_eq!(posts.len(), 1);
    assert!(posts[0].contains("Elternsprechtag"));
}

#[test]
fn caldav_calendars_and_events_from_a_scripted_server() {
    let (engine, shared, origin) = setup(Browser::Gone, Duration::from_secs(5));
    let url = format!("{origin}/dav/");
    let e = engine.call("connector.connect", json!({"entry": "caldav", "url": url, "username": "lehrerin", "password": "falsch"})).unwrap_err();
    assert_eq!(e.kind, aiscraft_core::ErrorKind::Auth, "{}", e.message);
    assert!(engine.state().connectors.is_empty(), "a password that does not work is not kept");
    assert!(
        engine.call("connector.connect", json!({"entry": "caldav", "url": "http://example.org/dav/", "username": "a", "password": "b"})).is_err(),
        "https only"
    );
    assert!(engine.call("connector.connect", json!({"entry": "caldav", "url": url})).is_err(), "user name and password needed");

    let id = engine.call("connector.connect", json!({"entry": "caldav", "url": url, "username": "lehrerin", "password": "app-geheim", "write": true})).unwrap()
        ["id"]
        .as_str()
        .unwrap()
        .to_string();
    let k = engine.state().connectors.iter().find(|k| k.id == id).cloned().unwrap();
    assert!(k.tools.iter().all(|t| t.read_only) && k.tools.len() == 2, "CalDAV only reads");
    assert!(!serde_json::to_string(&*engine.state()).unwrap().contains("app-geheim"));
    let r = engine.call("connector.insert", json!({"tool": tool_name(&engine, &id, "calendar_list")})).unwrap();
    assert!(r["text"].as_str().unwrap().contains("Schule"), "{r}");
    let r = engine
        .call("connector.insert", json!({"tool": tool_name(&engine, &id, "calendar_events"), "arguments": {"from": "2026-12-01", "to": "2026-12-08"}}))
        .unwrap();
    let text = r["text"].as_str().unwrap();
    assert!(text.contains("Elternabend 7b") && text.contains("Aula"), "{text}");
    assert!(shared.lock().unwrap().seen.iter().any(|s| s.starts_with("REPORT /dav/schule/") && s.contains("time-range start=\"2026")));
    assert!(engine.call("connector.insert", json!({"tool": tool_name(&engine, &id, "calendar_events"), "arguments": {"calendar": "Privat"}})).is_err());
    engine.call("connector.refresh", json!({"id": id})).unwrap();
    engine.call("connector.connect", json!({"id": id})).unwrap();
    engine.call("connector.remove", json!({"id": id})).unwrap();
    assert!(engine.state().connectors.is_empty());
}

/// A remote MCP server with its own OAuth server, as KI-CollabHub has (#231): resource and
/// authorization server metadata, dynamic client registration, PKCE, rotating refresh tokens.
fn collab_server(engine: &Engine, shared: Shared) -> String {
    engine.block_on(async move {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let origin = format!("http://{}", listener.local_addr().unwrap());
        let base = origin.clone();
        tokio::spawn(async move {
            loop {
                let Ok((mut sock, _)) = listener.accept().await else { return };
                let (shared, origin) = (shared.clone(), base.clone());
                tokio::spawn(async move {
                    let req = read_request(&mut sock).await;
                    let head = req.split("\r\n\r\n").next().unwrap_or("").to_string();
                    let body = req.split_once("\r\n\r\n").map(|(_, b)| b.to_string()).unwrap_or_default();
                    let line = head.lines().next().unwrap_or("").to_string();
                    let mut parts = line.split(' ');
                    let (method, target) = (parts.next().unwrap_or("").to_string(), parts.next().unwrap_or("").to_string());
                    let path = target.split('?').next().unwrap_or("").to_string();
                    let auth = head.lines().find_map(|l| l.to_ascii_lowercase().starts_with("authorization:").then(|| l[14..].trim().to_string())).unwrap_or_default();
                    shared.lock().unwrap().seen.push(format!("{method} {target} {auth} {body}"));
                    let (status, out) = match (method.as_str(), path.as_str()) {
                        ("GET", "/.well-known/oauth-protected-resource/mcp") => {
                            ("200 OK", json!({"resource": format!("{origin}/mcp"), "authorization_servers": [origin], "scopes_supported": ["werkzeuge"]}))
                        }
                        ("GET", "/.well-known/oauth-authorization-server") => {
                            let mut meta = json!({
                                "issuer": origin, "authorization_endpoint": format!("{origin}/authorize"), "token_endpoint": format!("{origin}/token"),
                                "registration_endpoint": format!("{origin}/register"), "code_challenge_methods_supported": ["S256"]});
                            if shared.lock().unwrap().revocation {
                                meta["revocation_endpoint"] = json!(format!("{origin}/revoke"));
                            }
                            if let Some(other) = &shared.lock().unwrap().revocation_at {
                                meta["revocation_endpoint"] = json!(other);
                            }
                            match shared.lock().unwrap().issuer.as_deref() {
                                Some("") => drop(meta.as_object_mut().unwrap().remove("issuer")),
                                Some(other) => meta["issuer"] = json!(other),
                                None => {}
                            }
                            ("200 OK", meta)
                        }
                        ("POST", "/revoke") if shared.lock().unwrap().revocation_fails => ("503 Service Unavailable", json!({"error": "RT1 kaputt"})),
                        ("POST", "/revoke") => ("200 OK", json!({})),
                        ("POST", "/register") => {
                            let v: Value = serde_json::from_str(&body).unwrap_or_default();
                            let one_loopback = v["redirect_uris"].as_array().is_some_and(|r| r.len() == 1 && r[0].as_str().unwrap_or("").starts_with("http://127.0.0.1:"));
                            if one_loopback && v["token_endpoint_auth_method"] == "none" {
                                ("201 Created", json!({"client_id": "dcr-1", "redirect_uris": v["redirect_uris"]}))
                            } else {
                                ("400 Bad Request", json!({"error": "invalid_client_metadata"}))
                            }
                        }
                        ("POST", "/token") => {
                            let s = shared.lock().unwrap();
                            let grant = form_value(&body, "grant_type");
                            let pkce_ok = s.challenge.as_deref() == Some(aiscraft_backends::oauth::challenge(&form_value(&body, "code_verifier")).as_str());
                            if form_value(&body, "client_id") != "dcr-1" {
                                ("400 Bad Request", json!({"error": "invalid_client"}))
                            } else if grant == "authorization_code" && form_value(&body, "code") == "CODE1" && pkce_ok {
                                ("200 OK", json!({"access_token": "AT1", "refresh_token": "RT1", "expires_in": 3600, "token_type": "bearer"}))
                            } else if grant == "refresh_token" && form_value(&body, "refresh_token") == "RT1" {
                                ("200 OK", json!({"access_token": "AT2", "refresh_token": "RT2", "expires_in": 3600, "token_type": "bearer"}))
                            } else {
                                ("400 Bad Request", json!({"error": "invalid_grant"}))
                            }
                        }
                        ("POST", "/mcp") => {
                            let reject_first = shared.lock().unwrap().reject_first;
                            if !(auth == "Bearer AT2" || (auth == "Bearer AT1" && !reject_first)) {
                                let _ = sock.write_all(format!("HTTP/1.1 401 Unauthorized\r\nwww-authenticate: Bearer resource_metadata=\"{origin}/.well-known/oauth-protected-resource/mcp\"\r\ncontent-type: application/json\r\nconnection: close\r\ncontent-length: 2\r\n\r\n{{}}").as_bytes()).await;
                                return;
                            }
                            let v: Value = serde_json::from_str(&body).unwrap_or_default();
                            let result = match v["method"].as_str().unwrap_or("") {
                                "initialize" => json!({"protocolVersion": "2025-06-18", "capabilities": {"tools": {}}, "serverInfo": {"name": "collabhub", "version": "0.11.0"}}),
                                "tools/list" => json!({"tools": [{"name": "doc_list", "description": "Dokumente auflisten", "inputSchema": {"type": "object"}, "annotations": {"readOnlyHint": true}}]}),
                                "tools/call" => json!({"content": [{"type": "text", "text": "Arbeitsblatt Brüche (Text)"}]}),
                                _ => {
                                    respond(&mut sock, "202 Accepted", "application/json", "").await;
                                    return;
                                }
                            };
                            ("200 OK", json!({"jsonrpc": "2.0", "id": v["id"], "result": result}))
                        }
                        ("DELETE", "/mcp") => ("200 OK", json!({})),
                        _ => ("404 Not Found", json!({"error": "gibt es nicht"})),
                    };
                    respond(&mut sock, status, "application/json", &out.to_string()).await;
                });
            }
        });
        origin
    })
}

#[test]
fn collabhub_signs_in_with_registration_and_renews_its_token() {
    let (engine, shared, _) = setup(Browser::SignsIn, Duration::from_secs(20));
    let origin = collab_server(&engine, shared.clone());
    // The catalog entry: the address without /mcp, as people know it.
    let out = engine.call("connector.connect", json!({"entry": "collabhub", "url": origin})).unwrap();
    let id = out["id"].as_str().unwrap().to_string();
    let seen = shared.lock().unwrap().seen.clone();
    assert!(seen.iter().any(|s| s.starts_with("POST /register")), "registered itself: {seen:?}");
    let client = seen.iter().find(|s| s.starts_with("CLIENT")).unwrap();
    assert_eq!(client, &format!("CLIENT dcr-1 RESOURCE {origin}/mcp"), "registered client, resource indicator");
    assert_eq!(seen.iter().find(|s| s.starts_with("SCOPE")).unwrap(), "SCOPE werkzeuge");
    let k = engine.state().connectors.iter().find(|k| k.id == id).cloned().unwrap();
    assert_eq!((k.name.as_str(), k.status.as_str(), k.target.clone()), ("KI-CollabHub", "connected", format!("{origin}/mcp")));
    assert!(k.tools.iter().any(|t| t.name == "doc_list" && t.read_only));
    // Tokens only in their own keychain entry: not in the state, not in the connector list.
    let grant = crate::mcp_auth::load(engine.ctx(), &id).unwrap();
    assert_eq!((grant.client_id.as_str(), grant.tokens.access_token.as_str()), ("dcr-1", "AT1"));
    let list = engine.ctx().0.secrets.get("connectors").unwrap().unwrap();
    // The keychain value is never printed, not even in a failing test.
    assert!(!list.contains("AT1") && !list.contains("Authorization"), "the connector list holds a token");
    assert!(!serde_json::to_string(&*engine.state()).unwrap().contains("AT1"));
    let doc_list = tool_name(&engine, &id, "doc_list");
    let r = engine.call("connector.insert", json!({"tool": doc_list})).unwrap();
    assert!(r["text"].as_str().unwrap().contains("Arbeitsblatt Brüche"), "{r}");

    // The server no longer takes the token: one refresh, the new refresh token is kept.
    shared.lock().unwrap().reject_first = true;
    engine.call("connector.refresh", json!({"id": id})).unwrap();
    assert!(
        shared.lock().unwrap().seen.iter().any(|s| s.starts_with("POST /token") && s.contains("grant_type=refresh_token") && s.contains("refresh_token=RT1"))
    );
    let grant = crate::mcp_auth::load(engine.ctx(), &id).unwrap();
    assert_eq!((grant.tokens.access_token.as_str(), grant.tokens.refresh_token.as_deref()), ("AT2", Some("RT2")));
    assert!(shared.lock().unwrap().seen.iter().any(|s| s.starts_with("POST /mcp") && s.contains("Bearer AT2")));

    // A refresh token that no longer works: the connector says to sign in again, and can.
    let mut g = crate::mcp_auth::load(engine.ctx(), &id).unwrap();
    g.tokens.refresh_token = Some("ALT".into());
    g.tokens.access_token = "AT1".into();
    engine.ctx().0.secrets.set(&format!("mcp-oauth:{id}"), Some(&serde_json::to_string(&g).unwrap())).unwrap();
    let e = engine.call("connector.refresh", json!({"id": id})).unwrap_err();
    assert!(e.message.contains("neu anmelden"), "{}", e.message);
    shared.lock().unwrap().reject_first = false;
    engine.call("connector.connect", json!({"id": id})).unwrap();
    assert_eq!(crate::mcp_auth::load(engine.ctx(), &id).unwrap().tokens.access_token, "AT1");
    assert_eq!(engine.state().connectors.iter().find(|k| k.id == id).unwrap().status, "connected");

    // Removed: the grant goes with it.
    engine.call("connector.remove", json!({"id": id})).unwrap();
    assert!(crate::mcp_auth::load(engine.ctx(), &id).is_none());

    // connector.add with sign_in, for any MCP server with OAuth; only with an address.
    let out = engine.call("connector.add", json!({"name": "Eigener Hub", "url": format!("{origin}/mcp"), "sign_in": true})).unwrap();
    assert!(crate::mcp_auth::signs_in(engine.ctx(), out["id"].as_str().unwrap()));
    assert!(engine.call("connector.add", json!({"name": "x", "command": "echo", "sign_in": true})).is_err());
    // Plain http elsewhere than this computer is refused before anything is sent.
    let e = engine.call("connector.connect", json!({"entry": "collabhub", "url": "http://collabhub.example"})).unwrap_err();
    assert!(e.message.contains("https://"), "{}", e.message);
}

fn revoked(shared: &Shared) -> Vec<(String, String, String)> {
    let seen = shared.lock().unwrap().seen.clone();
    seen.iter()
        .filter(|s| s.starts_with("POST /revoke"))
        .map(|s| s.rsplit(' ').next().unwrap_or("").to_string())
        .map(|b| (form_value(&b, "token"), form_value(&b, "token_type_hint"), form_value(&b, "client_id")))
        .collect()
}

#[test]
fn removing_a_connector_withdraws_the_sign_in_at_the_service() {
    let (engine, shared, _) = setup(Browser::SignsIn, Duration::from_secs(20));
    let origin = collab_server(&engine, shared.clone());
    let connect = || engine.call("connector.connect", json!({"entry": "collabhub", "url": origin})).unwrap()["id"].as_str().unwrap().to_string();
    let both = vec![("RT1".to_string(), "refresh_token".to_string(), "dcr-1".to_string()), ("AT1".into(), "access_token".into(), "dcr-1".into())];

    // Without a revocation endpoint: gone here, and the person is told it lives on there.
    let id = connect();
    let out = engine.call("connector.remove", json!({"id": id})).unwrap();
    assert_eq!(out["revocation"], "unsupported");
    assert!(out["warning"].as_str().unwrap().contains("Kontoeinstellungen"), "{out}");
    assert!(crate::mcp_auth::load(engine.ctx(), &id).is_none());
    assert!(revoked(&shared).is_empty());

    // A sign-in from before the server had one (or before #286): looked up when removed.
    let id = connect();
    assert!(crate::mcp_auth::load(engine.ctx(), &id).unwrap().revocation_endpoint.is_none());
    shared.lock().unwrap().revocation = true;
    let out = engine.call("connector.remove", json!({"id": id})).unwrap();
    assert_eq!((out["revocation"].as_str(), out["warning"].is_null()), (Some("revoked"), true), "{out}");
    assert_eq!(revoked(&shared), both, "refresh token first, then the access token");

    // The tokens go only to the authorization server that gave them.
    shared.lock().unwrap().seen.clear();
    let id = connect();
    let mut g = crate::mcp_auth::load(engine.ctx(), &id).unwrap();
    g.revocation_endpoint = None;
    g.token_endpoint = "https://anders.example/token".into();
    engine.ctx().0.secrets.set(&format!("mcp-oauth:{id}"), Some(&serde_json::to_string(&g).unwrap())).unwrap();
    assert_eq!(engine.call("connector.remove", json!({"id": id})).unwrap()["revocation"], "failed");
    assert!(revoked(&shared).is_empty());

    // Metadata that copies the token endpoint and names another server to withdraw at.
    shared.lock().unwrap().seen.clear();
    let id = connect();
    let mut g = crate::mcp_auth::load(engine.ctx(), &id).unwrap();
    g.revocation_endpoint = None;
    engine.ctx().0.secrets.set(&format!("mcp-oauth:{id}"), Some(&serde_json::to_string(&g).unwrap())).unwrap();
    shared.lock().unwrap().revocation_at = Some(format!("{}/revoke", collab_server(&engine, shared.clone())));
    assert_eq!(engine.call("connector.remove", json!({"id": id})).unwrap()["revocation"], "failed");
    assert!(revoked(&shared).is_empty());
    shared.lock().unwrap().revocation_at = None;

    // The service fails: forgotten here all the same, no token in the message.
    let id = connect();
    shared.lock().unwrap().revocation_fails = true;
    let out = engine.call("connector.remove", json!({"id": id})).unwrap();
    assert_eq!(out["revocation"], "failed");
    assert!(!out.to_string().contains("RT1") && !out.to_string().contains("AT1"), "{out}");
    assert!(crate::mcp_auth::load(engine.ctx(), &id).is_none());
    assert!(engine.state().connectors.iter().all(|k| k.id != id));

    // A connector without a sign-in has nothing to withdraw.
    let id = engine.call("connector.add", json!({"name": "Ohne", "url": "http://127.0.0.1:9/mcp"})).unwrap()["id"].as_str().unwrap().to_string();
    let out = engine.call("connector.remove", json!({"id": id})).unwrap();
    assert_eq!((out["revocation"].as_str(), out["warning"].is_null()), (Some("none"), true), "{out}");
}

/// #312 (RFC 8414 §3.3): metadata that names another issuer than the address it was asked at, or
/// none, is not used: no registration, no browser, nothing kept.
#[test]
fn a_sign_in_server_has_to_name_itself() {
    let (engine, shared, _) = setup(Browser::SignsIn, Duration::from_secs(20));
    let origin = collab_server(&engine, shared.clone());
    let connect = || engine.call("connector.connect", json!({"entry": "collabhub", "url": origin}));
    for wrong in ["https://anders.example".to_string(), format!("{origin}/anders"), format!("{origin}.anders.example"), String::new()] {
        shared.lock().unwrap().issuer = Some(wrong.clone());
        let e = connect().unwrap_err();
        assert!(e.message.contains("nicht sicher"), "{wrong}: {}", e.message);
    }
    let seen = shared.lock().unwrap().seen.clone();
    assert!(!seen.iter().any(|s| s.starts_with("POST /register") || s.starts_with("POST /token")), "{seen:?}");
    assert!(engine.state().connectors.is_empty());

    // A slash at the end is the same server; the sign-in keeps who gave it.
    shared.lock().unwrap().issuer = Some(format!("{origin}/"));
    let id = connect().unwrap()["id"].as_str().unwrap().to_string();
    let mut g = crate::mcp_auth::load(engine.ctx(), &id).unwrap();
    assert_eq!(g.issuer.as_deref(), Some(origin.as_str()));
    // The address to withdraw at is looked up only at that server.
    shared.lock().unwrap().revocation = true;
    g.issuer = Some("https://anders.example".into());
    engine.ctx().0.secrets.set(&format!("mcp-oauth:{id}"), Some(&serde_json::to_string(&g).unwrap())).unwrap();
    assert_eq!(engine.call("connector.remove", json!({"id": id})).unwrap()["revocation"], "failed");
    assert!(revoked(&shared).is_empty());
}

/// #311: the keychain refuses to delete the sign-in: said so, not "removed here", and the next
/// start deletes it.
#[test]
fn a_sign_in_the_keychain_keeps_is_reported_and_deleted_at_the_next_start() {
    let dir = std::env::temp_dir().join(format!("aiscraft-keychain-{}", crate::new_id()));
    let open = |secrets| Engine::open(Options { data_dir: Some(dir.clone()), secrets: Some(secrets) }).unwrap();
    let engine = open(crate::Secrets::Undeletable(Default::default()));
    let add = |name: &str| engine.call("connector.add", json!({"name": name, "url": "http://127.0.0.1:9/mcp"})).unwrap()["id"].as_str().unwrap().to_string();

    // Without a sign-in there is nothing to delete and nothing to say.
    let out = engine.call("connector.remove", json!({"id": add("Ohne")})).unwrap();
    assert_eq!((out["deleted_here"].as_bool(), out["warning"].is_null()), (Some(true), true), "{out}");

    let id = add("Hub");
    let key = format!("mcp-oauth:{id}");
    let grant = json!({"url": "http://127.0.0.1:9/mcp", "client_id": "c", "authorization_endpoint": "", "token_endpoint": "",
        "tokens": {"access_token": "", "refresh_token": null, "expires_at": 0, "scope": null}})
    .to_string();
    engine.ctx().0.secrets.set(&key, Some(&grant)).unwrap();
    assert!(crate::mcp_auth::signs_in(engine.ctx(), &id));
    let out = engine.call("connector.remove", json!({"id": id})).unwrap();
    let warning = out["warning"].as_str().unwrap();
    assert!(warning.contains("nicht aus dem Schlüsselbund löschen") && !warning.contains("hier entfernt"), "{out}");
    assert_eq!(out["deleted_here"], false);
    assert!(engine.state().connectors.iter().all(|k| k.id != id), "the connector itself is gone");

    // A connected app goes the same way: off the list, and its entry noted.
    let secrets = &engine.ctx().0.secrets;
    secrets.set("accounts", Some(&json!([{"id": "app-x", "entry": "outlook", "name": "Mail", "enabled": true}]).to_string())).unwrap();
    secrets.set("account:app-x", Some("{}")).unwrap();
    let out = engine.call("connector.remove", json!({"id": "app-x"})).unwrap();
    assert_eq!(out["deleted_here"], false, "{out}");
    assert_eq!(secrets.get("accounts").unwrap().as_deref(), Some("[]"));
    drop(engine);

    // The keychain works again: the start deletes the entry and forgets the note.
    let secrets = crate::Secrets::memory();
    secrets.set(&key, Some(&grant)).unwrap();
    secrets.set("account:app-x", Some("{}")).unwrap();
    let engine = open(secrets);
    let until = std::time::Instant::now() + Duration::from_secs(20);
    while engine.ctx().store(|st| st.setting("secrets_to_delete")).unwrap().is_some() {
        assert!(std::time::Instant::now() < until, "deleted at the start");
        std::thread::sleep(Duration::from_millis(20));
    }
    for k in [key.as_str(), "account:app-x"] {
        assert!(engine.ctx().0.secrets.get(k).unwrap().is_none(), "{k}");
    }
    drop(engine);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn google_is_withdrawn_with_the_last_app_and_microsoft_says_it_cannot() {
    let (engine, shared, _) = setup(Browser::SignsIn, Duration::from_secs(20));
    let connect = |entry: &str| {
        engine.call("connector.connect", json!({"entry": entry, "client_id": "cid", "client_secret": "geheim"})).unwrap()["id"].as_str().unwrap().to_string()
    };
    let (mail, drive) = (connect("gmail"), connect("google-drive"));
    // Google would withdraw both at once.
    assert_eq!(engine.call("connector.remove", json!({"id": mail})).unwrap()["revocation"], "shared");
    assert!(revoked(&shared).is_empty());
    assert_eq!(engine.call("connector.remove", json!({"id": drive})).unwrap()["revocation"], "revoked");
    assert_eq!(revoked(&shared).first().map(|r| r.0.clone()).as_deref(), Some("RT1"));
    assert!(crate::accounts::load_secret(engine.ctx(), &drive).tokens.is_none());

    let outlook = connect("outlook-mail");
    assert_eq!(engine.call("connector.remove", json!({"id": outlook})).unwrap()["revocation"], "unsupported");
}

#[test]
fn collabhub_needs_the_browser_and_a_server_that_signs_in() {
    let (engine, shared, _) = setup(Browser::Gone, Duration::from_millis(300));
    let origin = collab_server(&engine, shared.clone());
    // Nobody comes back from the browser: nothing is kept.
    let e = engine.call("connector.connect", json!({"entry": "collabhub", "url": origin})).unwrap_err();
    assert!(e.message.contains("rechtzeitig"), "{}", e.message);
    assert!(engine.state().connectors.is_empty());
    // A server without OAuth metadata.
    let other = server(&engine, shared.clone());
    let e = engine.call("connector.add", json!({"name": "Ohne", "url": format!("{other}/mcp"), "sign_in": true})).unwrap_err();
    assert!(e.message.contains("keine Anmeldung im Browser"), "{}", e.message);
    // Without a browser (tests, scripts) there is no sign-in at all.
    engine.ctx().0.accounts.set_test(None, None, Duration::from_secs(1));
    let e = engine.call("connector.connect", json!({"entry": "collabhub", "url": origin})).unwrap_err();
    assert!(e.message.contains("nur in der App"), "{}", e.message);
}
