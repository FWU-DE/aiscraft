//! The error log: when an answer fails, what went wrong is kept (without anything personal) so a
//! person can look at it, copy it into an issue or send it to support. Nothing leaves the computer
//! on its own; the person sees the whole text first.
//!
//! What goes in: time, app version, system, the kind of service (not its address), the model, the
//! kind of error and its message with everything identifying taken out ([`anonymize`]): web
//! addresses shrink to the host of well-known providers, other hosts, IP addresses, e-mail
//! addresses, paths, user names, keys and long quoted texts are replaced by placeholders, and the
//! message is capped. Chat texts, titles, names and file contents are never recorded.

use aiscraft_core::{Error, ErrorKind, Result};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Ctx, now_ms};

const KEY: &str = "error_log";
/// The newest entries kept.
const MAX_ENTRIES: usize = 50;
const MAX_MESSAGE: usize = 600;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub(crate) struct Entry {
    pub at: i64,
    /// `ErrorKind` as snake_case text.
    pub kind: String,
    /// Kind of service („AIS.chat“, „Claude (API)“ …), never its address.
    pub service: String,
    pub model: String,
    /// Where it happened: „Antwort“, „Bild“.
    pub phase: String,
    pub message: String,
}

/// Hosts of well-known providers stay readable: they say where it broke and name no person.
const KNOWN_HOSTS: &[&str] = &[
    "ais-chat.schule",
    "ais.chat",
    "openai.com",
    "anthropic.com",
    "claude.ai",
    "googleapis.com",
    "google.com",
    "openrouter.ai",
    "vercel.ai",
    "microsoftonline.com",
    "github.com",
];

const TLDS: &[&str] = &[
    "de", "com", "org", "net", "schule", "chat", "ai", "io", "eu", "at", "ch", "dev", "app", "cloud", "edu", "local", "lan", "internal", "home", "gov", "info",
    "online",
];

fn host_label(host: &str) -> String {
    let h = host.trim().trim_end_matches('.').to_ascii_lowercase();
    if aiscraft_core::is_loopback_host(&h) {
        return "<lokaler Rechner>".into();
    }
    if KNOWN_HOSTS.iter().any(|k| h == *k || h.ends_with(&format!(".{k}"))) { h } else { "<Server>".into() }
}

fn is_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
}

fn is_ipv6(s: &str) -> bool {
    s.matches(':').count() >= 2 && s.chars().all(|c| c.is_ascii_hexdigit() || c == ':' || c == '.') && s.chars().any(|c| c.is_ascii_hexdigit())
}

fn looks_like_host(s: &str) -> bool {
    let labels: Vec<&str> = s.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        && labels.last().is_some_and(|t| TLDS.contains(&t.to_ascii_lowercase().as_str()))
}

fn is_path(s: &str) -> bool {
    let mut it = s.chars();
    let drive = matches!((it.next(), it.next(), it.next()), (Some(d), Some(':'), Some('\\' | '/')) if d.is_ascii_alphabetic());
    let rooted = s.strip_prefix('/').is_some_and(|rest| rest.contains('/'));
    drive || s.starts_with("\\\\") || s.starts_with("~/") || rooted || s.starts_with("./") || s.starts_with("../")
}

/// A long run of letters and digits that is a key, token or id, not a word.
fn is_secret_like(s: &str) -> bool {
    let n = s.chars().count();
    let digits = s.chars().filter(char::is_ascii_digit).count();
    let word = s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '+' | '/' | '=' | '.'));
    word && ((n >= 24 && digits >= 2) || (n >= 16 && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-') && digits >= 2) || s.starts_with("sk-"))
}

fn token(core: &str) -> String {
    let lower = core.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("wss://") || lower.starts_with("ws://") {
        let rest = core.split_once("://").map(|x| x.1).unwrap_or("");
        let auth = rest.split(['/', '?', '#']).next().unwrap_or("");
        let host_port = auth.rsplit('@').next().unwrap_or("");
        let host =
            if let Some(inner) = host_port.strip_prefix('[') { inner.split(']').next().unwrap_or("") } else { host_port.split(':').next().unwrap_or("") };
        let label = if is_ipv4(host) || is_ipv6(host) { "<IP>".to_string() } else { host_label(host) };
        return format!("{label}/…");
    }
    if core.contains('@') && core.split('@').next_back().is_some_and(|d| d.contains('.')) {
        return "<E-Mail>".into();
    }
    if is_ipv4(core.split(':').next().unwrap_or("")) || is_ipv6(core) {
        return "<IP>".into();
    }
    if is_path(core) {
        return "<Pfad>".into();
    }
    if is_secret_like(core) {
        return "<Schlüssel>".into();
    }
    if looks_like_host(core.split(':').next().unwrap_or(core)) {
        return host_label(core.split(':').next().unwrap_or(core));
    }
    core.to_string()
}

/// Quoted passages longer than `limit` (a server often repeats what was sent) become `<Text>`.
fn cut_quotes(s: &str, limit: usize) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        let close = match c {
            '"' => Some('"'),
            '\'' => Some('\''),
            '„' => Some('“'),
            '“' => Some('”'),
            '»' => Some('«'),
            _ => None,
        };
        // An apostrophe inside a word (don't) opens nothing.
        let in_word = c == '\'' && out.chars().next_back().is_some_and(char::is_alphanumeric) && chars.peek().is_some_and(|n| n.is_alphabetic());
        match close {
            Some(close) if !in_word => {
                let mut inner = String::new();
                let mut closed = false;
                for d in chars.by_ref() {
                    if d == close {
                        closed = true;
                        break;
                    }
                    inner.push(d);
                    if inner.chars().count() > 2000 {
                        break;
                    }
                }
                if closed && inner.chars().count() <= limit {
                    out.push(c);
                    out.push_str(&inner);
                    out.push(close);
                } else {
                    out.push(c);
                    out.push_str("<Text>");
                    if closed {
                        out.push(close);
                    }
                }
            }
            _ => out.push(c),
        }
    }
    out
}

/// Take everything identifying out of an error text (see the module text) and cap it.
pub(crate) fn anonymize(text: &str) -> String {
    let flat: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    let flat = cut_quotes(&flat, 30);
    let edge = |c: char| matches!(c, '(' | ')' | '[' | ']' | '{' | '}' | '"' | '\'' | ',' | ';' | '„' | '“' | '”' | '<' | '>' | '`' | '→');
    let mut words: Vec<String> = Vec::new();
    for w in flat.split_whitespace() {
        let start = w.len() - w.trim_start_matches(edge).len();
        let trimmed = w.trim_end_matches(edge);
        let tail_start = trimmed.len();
        let core_full = trimmed.get(start..).unwrap_or("");
        // A trailing full stop or colon belongs to the sentence, not to the address.
        let core = core_full.trim_end_matches(['.', ':']);
        let (lead, trail) = (w.get(..start).unwrap_or(""), format!("{}{}", core_full.get(core.len()..).unwrap_or(""), w.get(tail_start..).unwrap_or("")));
        // Not placeholders already written by us.
        let body = if core.starts_with("<") { core.to_string() } else { token(core) };
        words.push(format!("{lead}{body}{trail}"));
    }
    let out = words.join(" ");
    if out.chars().count() > MAX_MESSAGE { format!("{}…", out.chars().take(MAX_MESSAGE).collect::<String>()) } else { out }
}

fn kind_name(k: ErrorKind) -> &'static str {
    match k {
        ErrorKind::Auth => "Anmeldung",
        ErrorKind::Network => "Netzwerk",
        ErrorKind::Protocol => "Antwort des Dienstes",
        ErrorKind::Refused => "Vom Dienst abgelehnt",
        ErrorKind::Busy => "Dienst ausgelastet",
        ErrorKind::Quota => "Kontingent aufgebraucht",
        ErrorKind::NotFound => "Nicht gefunden",
        ErrorKind::Invalid => "Anfrage ungültig",
        ErrorKind::Unsupported => "Nicht unterstützt",
        ErrorKind::Storage => "Speichern",
        ErrorKind::Cancelled => "Abgebrochen",
    }
}

/// Keep a failed answer for the error log. Never fails and never blocks a chat.
pub(crate) fn record(c: &Ctx, backend_id: &str, model: &str, phase: &str, e: &Error) {
    if e.kind == ErrorKind::Cancelled {
        return;
    }
    let service = c.state().backend(backend_id).map(|b| b.config.kind.label().to_string()).unwrap_or_else(|| "unbekannt".into());
    let entry = Entry {
        at: now_ms(),
        kind: kind_name(e.kind).into(),
        service,
        model: model.chars().filter(|c| c.is_ascii_graphic()).take(80).collect(),
        phase: phase.into(),
        message: anonymize(&e.message),
    };
    let _ = c.store(|st| {
        let mut list = load(st);
        // The same error again and again (a retry loop) takes one line.
        if list.first().is_some_and(|f| f.kind == entry.kind && f.service == entry.service && f.message == entry.message && f.model == entry.model) {
            list.remove(0);
        }
        list.insert(0, entry);
        list.truncate(MAX_ENTRIES);
        st.set_setting(KEY, &serde_json::to_value(&list).unwrap_or(Value::Null))
    });
}

fn load(st: &aiscraft_store::Store) -> Vec<Entry> {
    st.setting(KEY).ok().flatten().and_then(|v| serde_json::from_value::<Vec<Entry>>(v).ok()).unwrap_or_default().into_iter().take(MAX_ENTRIES).collect()
}

/// Where the app runs, without anything personal: system, architecture, desktop and how it was
/// installed (the usual causes of „only on Ubuntu“).
fn system_line() -> String {
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.trim().is_empty()).map(|v| v.chars().filter(|c| c.is_ascii_graphic()).take(40).collect::<String>());
    let mut parts = vec![format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)];
    if let Some(d) = env("XDG_CURRENT_DESKTOP") {
        parts.push(format!("Desktop {d}"));
    }
    if let Some(s) = env("XDG_SESSION_TYPE") {
        parts.push(format!("Sitzung {s}"));
    }
    let install = if std::env::var_os("FLATPAK_ID").is_some() {
        "Flatpak"
    } else if std::env::var_os("SNAP").is_some() {
        "Snap"
    } else if std::env::var_os("APPIMAGE").is_some() {
        "AppImage"
    } else {
        "Paket oder selbst gebaut"
    };
    parts.push(format!("Installation {install}"));
    let proxy = ["HTTPS_PROXY", "https_proxy", "HTTP_PROXY", "http_proxy", "ALL_PROXY"].iter().any(|k| std::env::var_os(k).is_some());
    if proxy {
        parts.push("Proxy-Umgebungsvariable gesetzt".into());
    }
    parts.join(" · ")
}

pub(crate) fn render(entries: &[Entry]) -> String {
    let mut out = String::from("AIS.ChatCraft Fehlerbericht (anonymisiert)\n");
    out.push_str(&format!("Version: {}\n", env!("CARGO_PKG_VERSION")));
    out.push_str(&format!("System: {}\n", system_line()));
    if entries.is_empty() {
        out.push_str("\nKeine Fehler aufgezeichnet.\n");
        return out;
    }
    out.push_str("\nFehler, neueste zuerst:\n");
    for (i, e) in entries.iter().enumerate() {
        let model = if e.model.is_empty() { String::new() } else { format!(" · Modell {}", e.model) };
        out.push_str(&format!("\n{}. {} · {} · {}{model} · {}\n   {}\n", i + 1, crate::format_local(e.at), e.kind, e.service, e.phase, e.message));
    }
    out
}

pub(crate) async fn show(c: Ctx, _p: Value) -> Result<Value> {
    let entries = c.store(|st| Ok(load(st)))?;
    Ok(json!({"text": render(&entries), "entries": entries.len()}))
}

pub(crate) async fn export(c: Ctx, p: Value) -> Result<Value> {
    let path = crate::commands::req_str(&p, "path")?;
    if path.trim().is_empty() {
        return Err(Error::invalid("Pfad fehlt"));
    }
    let entries = c.store(|st| Ok(load(st)))?;
    crate::disk::write(std::path::Path::new(&path), render(&entries).as_bytes())?;
    Ok(json!({"path": path, "entries": entries.len()}))
}

pub(crate) async fn clear(c: Ctx, _p: Value) -> Result<Value> {
    c.store(|st| st.delete_setting(KEY))?;
    Ok(json!({"cleared": true}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anonymize_takes_out_what_identifies() {
        let m = "Server nicht erreichbar: schule-musterstadt.de, https://ki.rathaus-xy.de:8443/v1/chat?key=abc, \
                 von anna.beispiel@schule.de unter 192.168.1.20 und /home/anna/Dokumente/Zeugnis.docx oder C:\\Users\\Anna\\Brief.docx; \
                 Schlüssel sk-abcdef0123456789abcdef0123 und Token 0123456789abcdef0123456789abcdef; \
                 Eingabe „Liebe Frau Müller, hier ist das Zeugnis von Max Mustermann“ ungültig";
        let a = anonymize(m);
        for leak in ["musterstadt", "rathaus", "anna", "192.168", "Zeugnis", "Anna", "abcdef0123", "0123456789abcdef", "Müller", "Mustermann"] {
            assert!(!a.contains(leak), "{leak} in {a}");
        }
        assert!(
            a.contains("<Server>") && a.contains("<E-Mail>") && a.contains("<IP>") && a.contains("<Pfad>") && a.contains("<Schlüssel>") && a.contains("<Text>"),
            "{a}"
        );
        // Well-known providers and the story of the error stay readable.
        let k = anonymize("Zertifikat von api.anthropic.com abgelehnt (invalid peer certificate: UnknownIssuer) auf http://localhost:11434/api");
        assert!(k.contains("api.anthropic.com") && k.contains("UnknownIssuer") && k.contains("<lokaler Rechner>"), "{k}");
        assert!(anonymize(&"wort ".repeat(500)).chars().count() <= MAX_MESSAGE + 1);
    }

    #[test]
    fn the_report_names_version_system_and_every_error_once() {
        let e = |m: &str| Entry {
            at: 1_700_000_000_000,
            kind: "Netzwerk".into(),
            service: "AIS.chat".into(),
            model: "m".into(),
            phase: "Antwort".into(),
            message: m.into(),
        };
        let r = render(&[e("eins"), e("zwei")]);
        assert!(r.contains(env!("CARGO_PKG_VERSION")) && r.contains("1. ") && r.contains("2. ") && r.contains("eins") && r.contains("zwei"), "{r}");
        assert!(render(&[]).contains("Keine Fehler aufgezeichnet"));
    }
}
