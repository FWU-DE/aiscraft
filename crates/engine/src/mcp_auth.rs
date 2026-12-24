//! Sign-in in the browser for remote MCP connectors (#231), as the MCP authorization spec asks:
//! the server's metadata names its authorization server (RFC 9728, RFC 8414), AIS.ChatCraft
//! registers itself as a public client for this one loopback address (RFC 7591) and signs in
//! with PKCE (`aiscraft_backends::oauth`). KI-CollabHub works this way, and so do other MCP
//! servers with OAuth.
//!
//! The grant (client ID, endpoints, tokens) lives in the keychain under `mcp-oauth:<id>`, never
//! in the connector configuration or the database. Before every connect the access token is
//! renewed when it ran out, and once more after a 401; the token goes along as an
//! `Authorization` header of that one connection only.

use std::sync::PoisonError;
use std::time::Duration;

use aiscraft_backends::oauth;
use aiscraft_core::{Error, ErrorKind, Result};
use aiscraft_mcp::{ServerConfig, Transport};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::{Ctx, NoticeLevel};

/// The sign-in of one connector.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(crate) struct Grant {
    pub url: String,
    pub client_id: String,
    /// The authorization server that gave the tokens (#312); sign-ins from before do not know it.
    #[serde(default)]
    pub issuer: Option<String>,
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    /// Where the sign-in is withdrawn (#286); sign-ins from before do not know it yet.
    #[serde(default)]
    pub revocation_endpoint: Option<String>,
    #[serde(default)]
    pub scopes: Vec<String>,
    pub tokens: oauth::Tokens,
}

fn key(id: &str) -> String {
    format!("mcp-oauth:{id}")
}

pub(crate) fn load(c: &Ctx, id: &str) -> Option<Grant> {
    c.0.secrets.get(&key(id)).ok().flatten().and_then(|s| serde_json::from_str(&s).ok())
}

fn save(c: &Ctx, id: &str, g: &Grant) -> Result<()> {
    c.0.secrets.set(&key(id), Some(&serde_json::to_string(g)?))
}

/// The longest the app waits for a service to withdraw a sign-in, everything included.
const REVOKE_TIMEOUT: Duration = Duration::from_secs(15);

/// What became of the sign-in at the service when a connector was removed (#286).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Revocation {
    /// There was no sign-in to withdraw.
    Nothing,
    Revoked,
    /// The service offers no way to withdraw it.
    Unsupported,
    Failed,
    /// Another connected app still uses the same sign-in at the service.
    Shared,
}

impl Revocation {
    /// The command's result; tells the person when the sign-in lives on at the service, or here
    /// because the keychain did not delete it (`gone`, see [`delete_secret`]).
    pub(crate) fn report(self, c: &Ctx, name: &str, gone: bool) -> Value {
        let (key, at_service) = match self {
            Self::Nothing => ("none", None),
            Self::Revoked => ("revoked", None),
            Self::Unsupported => {
                ("unsupported", Some("Den Zugang beim Dienst kann AIS.ChatCraft nicht widerrufen. Entferne ihn dort in deinen Kontoeinstellungen."))
            }
            Self::Failed => ("failed", Some("Der Dienst hat den Widerruf des Zugangs nicht bestätigt. Entferne ihn dort in deinen Kontoeinstellungen.")),
            Self::Shared => ("shared", Some("Der Zugang beim Dienst bleibt bestehen, weil eine andere verbundene App ihn noch nutzt.")),
        };
        let here = if gone {
            format!("{name} ist hier entfernt.")
        } else {
            format!(
                "{name} ist entfernt, die gespeicherte Anmeldung ließ sich aber nicht aus dem Schlüsselbund löschen. AIS.ChatCraft versucht es beim nächsten Start noch einmal."
            )
        };
        let warning = match at_service {
            Some(s) => Some(format!("{here} {s}")),
            None => (!gone).then_some(here),
        };
        if let Some(w) = &warning {
            c.notice(if gone { NoticeLevel::Info } else { NoticeLevel::Warning }, w.clone());
        }
        json!({"revocation": key, "warning": warning, "deleted_here": gone})
    }
}

/// Setting: the names of keychain entries that are still to be deleted (#311), never their values.
const TO_DELETE: &str = "secrets_to_delete";

fn to_delete(c: &Ctx) -> Vec<String> {
    c.store(|st| st.setting(TO_DELETE)).ok().flatten().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default()
}

/// Delete the keychain entry of a removed connector. When the keychain refuses, the entry is
/// noted, [`delete_leftovers`] tries again at the next start, and this returns `false`. Only for
/// entries whose id is never used again.
pub(crate) fn delete_secret(c: &Ctx, key: &str) -> bool {
    let Err(e) = c.0.secrets.set(key, None) else { return true };
    log::warn!("Anmeldung eines entfernten Konnektors löschen: {e}");
    let mut left = to_delete(c);
    if !left.iter().any(|k| k == key) {
        left.push(key.to_string());
        if let Err(e) = c.store(|st| st.set_setting(TO_DELETE, &json!(left))) {
            log::warn!("Löschen der Anmeldung vormerken: {e}");
        }
    }
    false
}

/// At the start: delete what the keychain refused to delete before (#311), in the background
/// because a keychain may ask or be slow.
pub(crate) fn delete_leftovers(c: &Ctx) {
    let due = to_delete(c);
    if due.is_empty() {
        return;
    }
    let ctx = c.clone();
    c.0.handle.spawn_blocking(move || {
        let done: Vec<String> = due.into_iter().filter(|k| ctx.0.secrets.set(k, None).is_ok()).collect();
        // Read again: a connector may have been removed meanwhile.
        let left: Vec<String> = to_delete(&ctx).into_iter().filter(|k| !done.contains(k)).collect();
        let saved = if left.is_empty() { ctx.store(|st| st.delete_setting(TO_DELETE)) } else { ctx.store(|st| st.set_setting(TO_DELETE, &json!(left))) };
        if let Err(e) = saved {
            log::warn!("Vorgemerkte Anmeldungen löschen: {e}");
        }
    });
}

/// Withdraw `tokens` at `endpoint`, within [`REVOKE_TIMEOUT`].
pub(crate) async fn revoke_at(endpoint: &str, client: &oauth::Client, tokens: &oauth::Tokens) -> Revocation {
    match tokio::time::timeout(REVOKE_TIMEOUT, oauth::revoke(endpoint, client, tokens)).await {
        Ok(Ok(())) => Revocation::Revoked,
        _ => Revocation::Failed,
    }
}

async fn withdraw(g: &Grant) -> Revocation {
    if g.tokens.access_token.is_empty() && g.tokens.refresh_token.is_none() {
        return Revocation::Nothing;
    }
    let endpoint = match &g.revocation_endpoint {
        Some(e) => e.clone(),
        // A sign-in from before #286, or a service that learned it since. The tokens go only to
        // the authorization server that gave them: the metadata found now may be someone else's
        // and copy its token endpoint, so the address to withdraw at has to be on that server.
        None => match tokio::time::timeout(REVOKE_TIMEOUT, oauth::discover(&g.url)).await {
            Ok(Ok(d)) if d.token_endpoint == g.token_endpoint && g.issuer.as_deref().is_none_or(|i| oauth::same_issuer(i, &d.issuer)) => {
                match d.revocation_endpoint {
                    Some(e) if oauth::same_origin(&e, &g.token_endpoint) => e,
                    Some(_) => return Revocation::Failed,
                    None => return Revocation::Unsupported,
                }
            }
            _ => return Revocation::Failed,
        },
    };
    revoke_at(&endpoint, &client_of(g), &g.tokens).await
}

/// Forget the sign-in of a connector here, then withdraw it at the service. The local copy goes
/// first; the second value says whether the keychain deleted it.
pub(crate) async fn forget(c: &Ctx, id: &str) -> (Revocation, bool) {
    let (grant, gone) = {
        // A renewal in flight would otherwise save the grant again after it was forgotten.
        let _one = c.0.accounts.refresh.lock().await;
        let g = load(c, id);
        // Most connectors have no entry: nothing to delete then, nothing to report.
        let gone = matches!(c.0.secrets.get(&key(id)), Ok(None)) || delete_secret(c, &key(id));
        (g, gone)
    };
    let revocation = match grant {
        Some(g) => withdraw(&g).await,
        None => Revocation::Nothing,
    };
    (revocation, gone)
}

/// Whether the connector signs in in the browser.
pub(crate) fn signs_in(c: &Ctx, id: &str) -> bool {
    load(c, id).is_some()
}

/// Whether its access token ran out (a cached connection then has to be rebuilt).
pub(crate) fn expired(c: &Ctx, id: &str) -> bool {
    load(c, id).is_some_and(|g| g.tokens.expired(crate::now_ms()))
}

fn client_of(g: &Grant) -> oauth::Client {
    oauth::Client {
        auth_url: g.authorization_endpoint.clone(),
        token_url: g.token_endpoint.clone(),
        client_id: g.client_id.clone(),
        client_secret: None,
        scopes: g.scopes.clone(),
        extra: vec![("resource".into(), g.url.clone())],
    }
}

/// Sign in in the browser for the MCP server at `url` and keep the grant under `id`.
pub(crate) async fn sign_in(c: &Ctx, id: &str, name: &str, url: &str) -> Result<()> {
    let opener = c.0.accounts.opener.lock().unwrap_or_else(PoisonError::into_inner).clone();
    let Some(opener) = opener else {
        return Err(Error::unsupported("Die Anmeldung im Browser geht nur in der App (nicht in Tests oder Skripten)."));
    };
    let found = oauth::discover(url).await?;
    let Some(registration) = found.registration_endpoint.clone() else {
        return Err(Error::unsupported(format!(
            "{name} erlaubt keine automatische Anmeldung neuer Programme. Hinterlege einen Zugangsschlüssel als Kopfzeile „Authorization: Bearer …“."
        )));
    };
    let bound = oauth::bind().await?;
    let client_id = oauth::register(&registration, bound.redirect_uri()).await?;
    let mut grant = Grant {
        url: found.resource.clone(),
        client_id,
        issuer: Some(found.issuer),
        authorization_endpoint: found.authorization_endpoint,
        token_endpoint: found.token_endpoint,
        revocation_endpoint: found.revocation_endpoint,
        scopes: found.scopes,
        tokens: oauth::Tokens { access_token: String::new(), refresh_token: None, expires_at: 0, scope: None },
    };
    let client = client_of(&grant);
    let pending = oauth::begin(bound, &client)?;
    opener(pending.url())?;
    let shown = name.to_string();
    c.update(|s| s.app_sign_in = Some(shown));
    c.notice(NoticeLevel::Info, format!("Anmeldung für {name} im Browser geöffnet …"));
    let timeout = *c.0.accounts.timeout.lock().unwrap_or_else(PoisonError::into_inner);
    let r = pending.finish(&client, timeout).await;
    c.update(|s| s.app_sign_in = None);
    grant.tokens = r?;
    save(c, id, &grant)
}

/// A valid access token of a connector that signs in in the browser; `None` for the others.
/// Renewed when it ran out or `force` (after a 401).
pub(crate) async fn token(c: &Ctx, id: &str, name: &str, force: bool) -> Result<Option<String>> {
    let _one = c.0.accounts.refresh.lock().await;
    let Some(mut g) = load(c, id) else { return Ok(None) };
    if !force && !g.tokens.access_token.is_empty() && !g.tokens.expired(crate::now_ms()) {
        return Ok(Some(g.tokens.access_token));
    }
    let Some(rt) = g.tokens.refresh_token.clone() else {
        return Err(Error::auth(format!("Die Anmeldung bei {name} ist abgelaufen. Bitte in den Einstellungen › Konnektoren neu anmelden.")));
    };
    match oauth::refresh(&client_of(&g), &rt).await {
        Ok(t) => {
            g.tokens = t;
            save(c, id, &g)?;
            Ok(Some(g.tokens.access_token))
        }
        Err(e) if e.kind == ErrorKind::Auth => {
            Err(Error::auth(format!("Die Anmeldung bei {name} ist abgelaufen. Bitte in den Einstellungen › Konnektoren neu anmelden.")))
        }
        Err(e) => Err(e),
    }
}

/// The configuration to connect with: with the access token as `Authorization` header when the
/// connector signs in in the browser.
pub(crate) async fn authorized(c: &Ctx, cfg: &ServerConfig, force: bool) -> Result<ServerConfig> {
    let Some(token) = token(c, &cfg.id, &cfg.name, force).await? else { return Ok(cfg.clone()) };
    let mut cfg = cfg.clone();
    if let Transport::Http { headers, .. } = &mut cfg.transport {
        headers.retain(|k, _| !k.eq_ignore_ascii_case("authorization"));
        headers.insert("Authorization".into(), format!("Bearer {token}"));
    }
    Ok(cfg)
}

/// `connector.connect` with the id of such a connector: sign in again.
pub(crate) async fn sign_in_again(c: &Ctx, id: &str, name: &str, url: &str) -> Result<()> {
    let old = load(c, id);
    sign_in(c, id, name, url).await?;
    // The sign-in before belongs to a client of its own (each one registers itself): it would
    // stay valid at the service unseen.
    if let Some(g) = old {
        tokio::spawn(async move { withdraw(&g).await });
    }
    c.notice(NoticeLevel::Success, format!("{name} neu angemeldet"));
    Ok(())
}

/// The address of the MCP server for an address a person typed: `https://host` becomes
/// `https://host/mcp`, as KI-CollabHub and most MCP servers serve it.
pub(crate) fn mcp_url(typed: &str) -> Result<String> {
    let t = typed.trim().trim_end_matches('/');
    let with_scheme = if t.contains("://") { t.to_string() } else { format!("https://{t}") };
    let u = reqwest::Url::parse(&with_scheme)
        .map_err(|_| Error::invalid(format!("„{}“ ist keine gültige Adresse", typed.chars().take(100).collect::<String>())))?;
    if !oauth::secure(u.as_str()) {
        return Err(Error::invalid("Die Adresse muss mit https:// beginnen"));
    }
    if u.path().trim_matches('/').is_empty() { Ok(format!("{}/mcp", u.as_str().trim_end_matches('/'))) } else { Ok(u.to_string()) }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn typed_addresses_become_mcp_addresses() {
        assert_eq!(mcp_url("collabhub.pansophia.de").unwrap(), "https://collabhub.pansophia.de/mcp");
        assert_eq!(mcp_url(" https://collabhub.pansophia.de/ ").unwrap(), "https://collabhub.pansophia.de/mcp");
        assert_eq!(mcp_url("https://x.example/api/mcp").unwrap(), "https://x.example/api/mcp");
        assert_eq!(mcp_url("http://127.0.0.1:3000").unwrap(), "http://127.0.0.1:3000/mcp");
        assert!(mcp_url("http://collabhub.example").is_err());
        assert!(mcp_url("").is_err());
    }
}
