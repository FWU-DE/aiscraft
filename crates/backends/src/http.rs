use std::time::Duration;

use aiscraft_core::{Error, Result};
use futures::StreamExt;
use reqwest::{RequestBuilder, Response, StatusCode};

pub const USER_AGENT: &str = concat!("AIS.ChatCraft/", env!("CARGO_PKG_VERSION"));

pub fn client(follow_redirects: bool) -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .user_agent(USER_AGENT)
        .connect_timeout(Duration::from_secs(15))
        // No total timeout: answers stream for minutes. Idle connections are cut by the server.
        .redirect(if follow_redirects { encrypted_redirects() } else { reqwest::redirect::Policy::none() })
        .build()
        .map_err(|e| Error::network(format!("HTTP-Client: {e}")))
}

/// Up to five redirects, none of them to plain http on another computer (#315).
fn encrypted_redirects() -> reqwest::redirect::Policy {
    let limited = reqwest::redirect::Policy::limited(5);
    reqwest::redirect::Policy::custom(move |attempt| {
        if crate::oauth::is_open(attempt.url()) {
            return attempt.error("Weiterleitung auf eine unverschlüsselte Adresse (http://)");
        }
        limited.redirect(attempt)
    })
}

/// Adds the headers OpenRouter and the Vercel AI Gateway use to name AIS.ChatCraft, when `url`
/// points there ([`aiscraft_core::attribution_headers`]). Other providers get only the User-Agent.
pub fn attributed(rb: RequestBuilder, url: &str) -> RequestBuilder {
    aiscraft_core::attribution_headers(url).iter().fold(rb, |rb, (k, v)| rb.header(*k, *v))
}

pub fn net_err(e: reqwest::Error) -> Error {
    if e.is_timeout() {
        return Error::busy("Zeitüberschreitung beim Server");
    }
    // A server on this computer that refuses or drops the connection has stopped (Ollama, LM
    // Studio, the demo server): say which one and what to do.
    if let Some(url) = e.url()
        && let Some(host) = url.host_str()
        && aiscraft_core::is_loopback_host(host)
        && (e.is_connect() || aiscraft_core::is_connection_lost(&e))
    {
        return Error::local_service_gone(host.trim_start_matches('[').trim_end_matches(']'), url.port_or_known_default());
    }
    let host = e.url().and_then(|u| u.host_str()).unwrap_or("").to_string();
    let lost = aiscraft_core::is_connection_lost(&e);
    let body = e.is_body() || e.is_decode();
    let connect = e.is_connect();
    // The chain of causes (without the address, which says nothing a person needs): the top
    // message of reqwest alone is only „error sending request“.
    let causes = cause_chain(&e.without_url());
    Error::network(explain_network(&host, &causes, connect, lost, body))
}

/// The messages of an error and of everything below it, each once.
fn cause_chain(e: &(dyn std::error::Error + 'static)) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur: Option<&(dyn std::error::Error + 'static)> = Some(e);
    while let Some(err) = cur {
        let m = err.to_string();
        if !m.is_empty() && !out.contains(&m) && out.len() < 8 {
            out.push(m);
        }
        cur = err.source();
    }
    out
}

/// What a failed connection means for the person, in German, with the technical cause behind it
/// (the same text goes into the error log, anonymised, and into issues). The cause is guessed from
/// the error texts of the TLS and DNS libraries; the technical part always stays visible.
pub fn explain_network(host: &str, causes: &[String], connect: bool, lost: bool, body: bool) -> String {
    let all = causes.join(" | ").to_lowercase();
    let at = if host.is_empty() { "dem Server".to_string() } else { host.to_string() };
    let has = |words: &[&str]| words.iter().any(|w| all.contains(w));
    let what = if has(&["certificate", "unknownissuer", "unknown issuer", "invalid peer", "badcertificate", "not valid for name", "notvalidyet", "expired"]) {
        format!(
            "Die gesicherte Verbindung zu {at} wurde abgelehnt, weil dessen Zertifikat nicht geprüft werden kann. Mögliche Ursachen: fehlende Systemzertifikate (unter Ubuntu: „sudo apt install ca-certificates“ und „sudo update-ca-certificates“), eine Schul- oder Firmen-Firewall, die Verbindungen mitliest und ein eigenes Zertifikat nutzt, oder eine falsche Uhrzeit am Rechner."
        )
    } else if has(&[
        "dns error",
        "failed to lookup",
        "name or service not known",
        "no such host",
        "temporary failure in name resolution",
        "nodename nor servname",
        "no address associated",
    ]) {
        format!("Der Servername {at} lässt sich nicht auflösen. Bitte die Internetverbindung, einen VPN oder die DNS-Einstellungen prüfen.")
    } else if has(&["proxy", "tunnel"]) {
        format!("Die Verbindung zu {at} scheitert am Proxy. Bitte die Proxy-Einstellungen des Rechners prüfen (Umgebungsvariablen HTTPS_PROXY und HTTP_PROXY).")
    } else if has(&["handshake", "tls", "ssl", "peer closed connection without sending tls close_notify", "alert"]) {
        format!(
            "Die gesicherte Verbindung zu {at} brach beim Aufbau ab. Eine Firewall oder ein Proxy kann sie stören; auch eine falsche Uhrzeit am Rechner führt dazu."
        )
    } else if has(&["refused"]) {
        format!("{at} hat die Verbindung abgelehnt. Der Dienst läuft dort vielleicht nicht, oder eine Firewall blockt ihn.")
    } else if lost || has(&["reset", "broken pipe", "connection closed", "unexpected eof", "incomplete message"]) {
        format!(
            "Die Verbindung zu {at} wurde unterbrochen. Meist hilft es, es gleich noch einmal zu versuchen; sonst bitte das Netzwerk (WLAN, VPN, Firewall) prüfen."
        )
    } else if body {
        format!("Die Antwort von {at} kam nicht vollständig an. Bitte noch einmal versuchen.")
    } else if connect {
        format!("{at} ist nicht erreichbar. Bitte die Internetverbindung, einen VPN oder eine Firewall prüfen.")
    } else {
        format!("Die Verbindung zu {at} ist fehlgeschlagen.")
    };
    let tech: String = causes.join(" → ").chars().filter(|c| !c.is_control()).take(300).collect();
    if tech.is_empty() { what } else { format!("{what} (Technische Angabe: {tech})") }
}

/// Added to a used-up quota (#168): sending again does not help until it is refilled.
pub const QUOTA_HINT: &str =
    "Das Kontingent beim Dienst ist aufgebraucht. Noch einmal senden hilft erst, wenn es wieder aufgefüllt ist; bis dahin kann ein anderes Modell antworten.";

/// Turn a non-success response into an error a person can act on, using the body's message.
pub async fn status_error(resp: Response, what: &str) -> Error {
    // A rate limit names the limit and the wait (#195), from the headers, before the body is read.
    let hint = (resp.status() == StatusCode::TOO_MANY_REQUESTS)
        .then(|| aiscraft_core::notice::rate_limit_hint(|name| resp.headers().get(name).and_then(|v| v.to_str().ok()).map(str::to_string)))
        .flatten();
    let e = status_error_from_body(resp, what).await;
    match hint {
        Some(h) if e.kind == aiscraft_core::ErrorKind::Busy => e.with_hint(h),
        _ => e,
    }
}

/// [`status_error`] without the headers: the kind from the status, the message from the body.
async fn status_error_from_body(resp: Response, what: &str) -> Error {
    let status = resp.status();
    let body = read_capped(resp, 16 * 1024).await.unwrap_or_default();
    let detail = serde_json::from_str::<serde_json::Value>(&body)
        .ok()
        .and_then(|v| v.pointer("/error/message").or_else(|| v.get("error")).or_else(|| v.get("message")).and_then(|m| m.as_str().map(str::to_string)))
        .unwrap_or_else(|| body.chars().take(300).collect());
    let msg = if detail.trim().is_empty() { format!("{what}: HTTP {status}") } else { format!("{what}: {detail}") };
    status_kind(status, &body, msg)
}

/// The error for a status and its body. A used-up quota or credit (402, OpenAI's 429 with
/// `insufficient_quota`) is its own kind (#168): another model may answer, sending it again not.
fn status_kind(status: StatusCode, body: &str, msg: String) -> Error {
    let no_credit = status == StatusCode::PAYMENT_REQUIRED
        || (status == StatusCode::TOO_MANY_REQUESTS && (body.contains("insufficient_quota") || body.contains("TokenPointsExceededError")));
    if no_credit {
        return Error::quota(format!("{msg} {QUOTA_HINT}"));
    }
    match status {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => Error::auth(msg),
        StatusCode::NOT_FOUND => Error::not_found(msg),
        // Overloaded, rate-limited or a server error: the model's, not the content's (another
        // model may answer, #66).
        StatusCode::TOO_MANY_REQUESTS => Error::busy(msg),
        s if s.is_server_error() || s.as_u16() == 529 => Error::busy(msg),
        s if s.is_client_error() => Error::invalid(msg),
        _ => Error::protocol(msg),
    }
}

/// The error a service sends inside a stream that began with 200 (`{"error": {"message", "type",
/// "code"}}`, OpenAI-compatible). A limit or a failing server is the model's (another model may
/// answer, #66), as with the HTTP status; everything else, a content filter above all, stays a
/// refusal. The text decides only when the service names neither a code nor a type.
pub fn stream_error(err: &serde_json::Value) -> Error {
    use serde_json::Value;
    let msg = err.get("message").and_then(Value::as_str).or_else(|| err.as_str()).unwrap_or("Fehler des Servers").to_string();
    let code = err.get("code").or_else(|| err.get("status"));
    let status = code.and_then(|c| c.as_u64().or_else(|| c.as_str().and_then(|s| s.trim().parse().ok())));
    let mut names = ["code", "type", "status"].iter().filter_map(|k| err.get(*k).and_then(Value::as_str)).collect::<Vec<_>>().join(" ").to_lowercase();
    let has = |names: &str, words: &[&str]| words.iter().any(|w| names.contains(w));
    if has(&names, &["content_filter", "content_policy", "responsibleai"]) {
        return Error::refused(msg);
    }
    if status.is_none() && names.trim().is_empty() {
        names = msg.to_lowercase().replace([' ', '-'], "_");
    }
    if status == Some(402) || has(&names, &["insufficient_quota", "usage_limit", "tokenpointsexceeded"]) {
        return Error::quota(format!("{msg} {QUOTA_HINT}"));
    }
    if status.is_some_and(|s| s == 408 || s == 429 || (500..600).contains(&s))
        || has(&names, &["rate_limit", "ratelimit", "too_many_requests", "resource_exhausted", "overloaded", "server_error", "unavailable", "timeout"])
    {
        return Error::busy(msg);
    }
    Error::refused(msg)
}

/// Read at most `cap` bytes of a body as text.
pub async fn read_capped(resp: Response, cap: usize) -> Result<String> {
    let mut out = Vec::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(net_err)?;
        let room = cap.saturating_sub(out.len());
        out.extend_from_slice(chunk.get(..chunk.len().min(room)).unwrap_or_default());
        if out.len() >= cap {
            break;
        }
    }
    Ok(String::from_utf8_lossy(&out).into_owned())
}

/// Read a whole body as bytes; more than `cap` bytes is an error.
pub async fn read_bytes_capped(resp: Response, cap: usize, what: &str) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let chunk = chunk.map_err(net_err)?;
        if out.len() + chunk.len() > cap {
            return Err(Error::protocol(format!("{what} ist größer als {} MB", cap / (1024 * 1024))));
        }
        out.extend_from_slice(&chunk);
    }
    Ok(out)
}

/// Bodies we parse whole (model lists, pages) are capped so a hostile server cannot exhaust memory.
pub const PAGE_CAP: usize = 16 * 1024 * 1024;

pub async fn json(resp: Response, what: &str) -> Result<serde_json::Value> {
    let text = read_capped(resp, PAGE_CAP).await?;
    serde_json::from_str(&text).map_err(|e| Error::protocol(format!("{what}: keine gültige JSON-Antwort ({e})")))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// #315: a server cannot send a request on to plain http on another computer.
    #[tokio::test]
    async fn a_redirect_to_an_unencrypted_address_is_not_followed() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            while let Ok((mut s, _)) = listener.accept().await {
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).await.unwrap_or(0);
                let answer = match String::from_utf8_lossy(&buf[..n]).split(' ').nth(1).unwrap_or("") {
                    "/out" => "HTTP/1.1 307 X\r\nlocation: http://schule.invalid/\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                    "/here" => "HTTP/1.1 307 X\r\nlocation: /ok\r\ncontent-length: 0\r\nconnection: close\r\n\r\n",
                    _ => "HTTP/1.1 200 OK\r\ncontent-length: 2\r\nconnection: close\r\n\r\nok",
                };
                let _ = s.write_all(answer.as_bytes()).await;
            }
        });
        let http = client(true).unwrap();
        assert!(http.get(format!("http://{addr}/here")).send().await.unwrap().status().is_success());
        let e = http.get(format!("http://{addr}/out")).send().await.unwrap_err();
        assert!(e.is_redirect(), "{e:?}");
        assert!(net_err(e).message.contains("unverschlüsselte Adresse"));
    }

    #[test]
    fn errors_inside_a_stream_have_the_kind_of_their_cause() {
        use aiscraft_core::ErrorKind as K;
        use serde_json::json;
        for (err, kind) in [
            (json!({"message": "Rate limit reached", "type": "tokens", "code": "rate_limit_exceeded"}), K::Busy),
            (json!({"message": "Provider returned error", "code": 429}), K::Busy),
            (json!({"message": "Bad gateway", "code": "502"}), K::Busy),
            (json!({"message": "The server had an error", "type": "server_error", "code": null}), K::Busy),
            (json!({"message": "Quota exceeded", "code": 429, "status": "RESOURCE_EXHAUSTED"}), K::Busy),
            (json!("Too many requests"), K::Busy),
            (json!({"message": "You exceeded your current quota", "type": "insufficient_quota", "code": "insufficient_quota"}), K::Quota),
            (json!({"message": "Subscription Sharing usage limit reached"}), K::Quota),
            (json!({"message": "Insufficient credits", "code": 402}), K::Quota),
            // The content's, not the model's: no other model gets it.
            (json!({"message": "Blocked", "type": "invalid_request_error", "code": "content_filter"}), K::Refused),
            (json!({"message": "Your input was flagged", "code": 403}), K::Refused),
            (json!({"message": "The text mentions a rate limit", "type": "invalid_request_error"}), K::Refused),
            (json!({"message": "Nein"}), K::Refused),
            (json!(7), K::Refused),
        ] {
            assert_eq!(super::stream_error(&err).kind, kind, "{err}");
        }
        assert!(super::stream_error(&json!({"message": "x", "code": 402})).message.contains("Kontingent"));
    }

    /// #168: 402 and OpenAI's `insufficient_quota` are a used-up quota; a plain 429 stays busy.
    #[test]
    fn a_used_up_quota_is_its_own_kind() {
        let q = status_kind(StatusCode::PAYMENT_REQUIRED, "{}", "Modell: kein Guthaben".into());
        assert_eq!(q.kind, aiscraft_core::ErrorKind::Quota);
        assert!(q.message.contains("kein Guthaben") && q.message.contains(QUOTA_HINT), "{}", q.message);
        let openai = r#"{"error":{"message":"You exceeded your current quota","type":"insufficient_quota"}}"#;
        assert_eq!(status_kind(StatusCode::TOO_MANY_REQUESTS, openai, "x".into()).kind, aiscraft_core::ErrorKind::Quota);
        assert_eq!(status_kind(StatusCode::TOO_MANY_REQUESTS, "{}", "x".into()).kind, aiscraft_core::ErrorKind::Busy);
        assert_eq!(status_kind(StatusCode::SERVICE_UNAVAILABLE, "{}", "x".into()).kind, aiscraft_core::ErrorKind::Busy);
        assert_eq!(status_kind(StatusCode::BAD_REQUEST, "{}", "x".into()).kind, aiscraft_core::ErrorKind::Invalid);
    }

    #[test]
    fn network_failures_name_a_cause_and_keep_the_technical_part() {
        let c = |s: &str| vec!["error sending request".to_string(), s.to_string()];
        let m = explain_network("api.example.org", &c("invalid peer certificate: UnknownIssuer"), true, false, false);
        assert!(m.contains("Zertifikat") && m.contains("ca-certificates") && m.contains("UnknownIssuer"), "{m}");
        let m = explain_network("api.example.org", &c("dns error: failed to lookup address information"), true, false, false);
        assert!(m.contains("nicht auflösen") && m.contains("Technische Angabe"), "{m}");
        let m = explain_network("api.example.org", &c("connection reset by peer"), false, true, false);
        assert!(m.contains("unterbrochen"), "{m}");
        assert!(explain_network("", &[], false, false, false).starts_with("Die Verbindung zu dem Server"));
    }
}
