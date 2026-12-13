//! Error notices (#195, Nod 0.10.11 "Clearer error notices in chat"): a failed answer or
//! scheduled run says its cause in one sentence and offers the one action that helps — sending
//! again, another model, signing in again, running the schedule now or reporting the error. The
//! full message stays under „Details“. The engine stores the kind with the failed message
//! ([`ErrorInfo`]); this module decides the sentence and the action from it, never from the
//! error's text.

use serde::{Deserialize, Serialize};

use crate::{Error, ErrorKind};

/// What a failed message knows about its error, besides the text in `Message::error`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorInfo {
    pub kind: ErrorKind,
    /// A sentence to act on (a rate limit with its wait), from [`Error::hint`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl From<&Error> for ErrorInfo {
    fn from(e: &Error) -> Self {
        Self { kind: e.kind, hint: e.hint.clone() }
    }
}

impl Error {
    /// The same error with a sentence the person can act on (#195).
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        let h = hint.into();
        self.hint = if h.trim().is_empty() { None } else { Some(h) };
        self
    }
}

/// The one action a notice offers (#195).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorAction {
    /// „Erneut versuchen“: only when nothing ran yet and the cause may pass (#147).
    Retry,
    /// „Jetzt ausführen“: in a schedule's chat, run it again (#194).
    RunNow,
    /// „Anderes Modell wählen“: the model cannot answer this (busy, gone, request too big for it).
    OtherModel,
    /// „Neu anmelden“: the sign-in expired or the key was rejected.
    SignIn,
    /// „Fehler melden“: something AIS.ChatCraft did not expect; the report helps fix it.
    Report,
}

impl ErrorAction {
    /// The button's label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Retry => "Erneut versuchen",
            Self::RunNow => "Jetzt ausführen",
            Self::OtherModel => "Anderes Modell wählen",
            Self::SignIn => "Neu anmelden",
            Self::Report => "Fehler melden",
        }
    }
}

/// The action for an error of `kind`. `retry` is the engine's decision whether sending the same
/// request again may help (`Message::retry`, #147); `schedule` whether the chat belongs to a
/// schedule (#194). `None` when no button helps: a content refusal, a cancelled request, a
/// broken connection after a tool step already ran.
pub fn action(kind: Option<ErrorKind>, retry: bool, schedule: bool) -> Option<ErrorAction> {
    let again = if schedule { ErrorAction::RunNow } else { ErrorAction::Retry };
    if retry {
        return Some(if kind == Some(ErrorKind::Auth) { ErrorAction::SignIn } else { again });
    }
    let Some(kind) = kind else {
        // A schedule's own notice (a missed or failed run, #194) carries no kind: run it now.
        return schedule.then_some(ErrorAction::RunNow);
    };
    match kind {
        ErrorKind::Auth => Some(ErrorAction::SignIn),
        ErrorKind::Network if schedule => Some(ErrorAction::RunNow),
        ErrorKind::Network | ErrorKind::Refused | ErrorKind::Cancelled | ErrorKind::Storage => None,
        ErrorKind::Busy if schedule => Some(ErrorAction::RunNow),
        ErrorKind::Busy | ErrorKind::NotFound | ErrorKind::Invalid => Some(ErrorAction::OtherModel),
        ErrorKind::Protocol | ErrorKind::Unsupported => Some(ErrorAction::Report),
        // Sending again does not help until the quota is refilled, also for a schedule (#168).
        ErrorKind::Quota => Some(ErrorAction::OtherModel),
        // Kinds added later: the model's, so another may answer (#66).
        #[allow(unreachable_patterns)]
        _ => Some(ErrorAction::OtherModel),
    }
}

/// The cause in one sentence, for an error of `kind`. `None` when the error's own text is the
/// sentence already (our own German messages about files and features).
pub fn summary(kind: ErrorKind) -> Option<&'static str> {
    Some(match kind {
        ErrorKind::Auth => "Die Anmeldung beim Dienst ist abgelaufen oder wurde abgelehnt.",
        ErrorKind::Network => "Der Dienst war nicht erreichbar oder die Verbindung brach ab.",
        ErrorKind::Protocol => "Der Dienst hat etwas geantwortet, das AIS.ChatCraft nicht versteht.",
        ErrorKind::Refused => "Der Dienst hat die Anfrage abgelehnt.",
        ErrorKind::Busy => "Das Modell kann gerade nicht antworten.",
        ErrorKind::Quota => "Das Kontingent für dieses Modell ist aufgebraucht.",
        ErrorKind::NotFound => "Das Modell oder der Chat ist beim Dienst nicht (mehr) da.",
        ErrorKind::Invalid => "Der Dienst hat die Anfrage so nicht angenommen.",
        ErrorKind::Cancelled => "Abgebrochen.",
        ErrorKind::Storage | ErrorKind::Unsupported => return None,
        #[allow(unreachable_patterns)]
        _ => "Das Modell kann gerade nicht antworten.",
    })
}

/// A rate limit as a sentence (#195, Nod 0.10.10 "Per-minute quota errors now show the limit and
/// how long to wait"), from the response's headers: `retry-after` (seconds, as the providers
/// send it) and the request or token limit (`x-ratelimit-limit-requests`,
/// `anthropic-ratelimit-requests-limit`, `…-tokens`). `None` without either.
pub fn rate_limit_hint(header: impl Fn(&str) -> Option<String>) -> Option<String> {
    let num = |name: &str| header(name).and_then(|v| v.trim().parse::<f64>().ok()).filter(|n| n.is_finite() && *n >= 0.0);
    let wait = num("retry-after").or_else(|| num("retry-after-ms").map(|ms| ms / 1000.0)).map(|s| s.ceil() as u64);
    let requests = num("x-ratelimit-limit-requests").or_else(|| num("anthropic-ratelimit-requests-limit")).map(|n| n as u64);
    let tokens = num("x-ratelimit-limit-tokens").or_else(|| num("anthropic-ratelimit-tokens-limit")).map(|n| n as u64);
    let limit = match (requests, tokens) {
        (Some(r), _) => Some(format!("{r} Anfragen pro Minute")),
        (None, Some(t)) => Some(format!("{} Token pro Minute", group(t))),
        _ => None,
    };
    let wait = wait.map(|s| match s {
        0..=1 => "einen Moment".to_string(),
        2..=90 => format!("{s} Sekunden"),
        _ => format!("{} Minuten", s.div_ceil(60)),
    });
    match (limit, wait) {
        (Some(l), Some(w)) => Some(format!("Das Limit des Dienstes ({l}) ist erreicht: bitte {w} warten oder ein anderes Modell wählen.")),
        (Some(l), None) => Some(format!("Das Limit des Dienstes ({l}) ist erreicht: bitte kurz warten oder ein anderes Modell wählen.")),
        (None, Some(w)) => Some(format!("Das Limit des Dienstes ist erreicht: bitte {w} warten oder ein anderes Modell wählen.")),
        (None, None) => None,
    }
}

/// 30000 → „30.000“.
fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_action_per_kind() {
        use ErrorAction::*;
        use ErrorKind as K;
        assert_eq!(action(Some(K::Busy), true, false), Some(Retry), "#147: nothing ran, may pass");
        assert_eq!(action(Some(K::Busy), true, true), Some(RunNow), "a schedule runs again instead");
        assert_eq!(action(Some(K::Busy), false, false), Some(OtherModel), "a tool ran: another model, not the same request");
        assert_eq!(action(Some(K::Network), false, false), None);
        assert_eq!(action(Some(K::Auth), false, false), Some(SignIn));
        assert_eq!(action(Some(K::Invalid), false, false), Some(OtherModel));
        assert_eq!(action(Some(K::NotFound), false, false), Some(OtherModel));
        assert_eq!(action(Some(K::Refused), false, false), None, "a content refusal: no other model (#66)");
        assert_eq!(action(Some(K::Protocol), false, false), Some(Report));
        assert_eq!(action(None, true, false), Some(Retry), "errors from before keep their retry");
        assert_eq!(action(None, false, false), None);
        assert_eq!(action(None, false, true), Some(RunNow), "a schedule's own notice");
        assert!(summary(K::Busy).is_some() && summary(K::Storage).is_none());
        // A used-up quota (#168): no retry, not even „Jetzt ausführen“, but another model may answer.
        assert_eq!(action(Some(K::Quota), false, false), Some(ErrorAction::OtherModel));
        assert_eq!(action(Some(K::Quota), false, true), Some(ErrorAction::OtherModel));
        assert!(summary(K::Quota).is_some_and(|s| s.contains("Kontingent")));
    }

    #[test]
    fn rate_limits_name_the_limit_and_the_wait() {
        let h = |pairs: &'static [(&'static str, &'static str)]| move |n: &str| pairs.iter().find(|(k, _)| *k == n).map(|(_, v)| v.to_string());
        assert_eq!(
            rate_limit_hint(h(&[("retry-after", "20"), ("x-ratelimit-limit-requests", "60")])).as_deref(),
            Some("Das Limit des Dienstes (60 Anfragen pro Minute) ist erreicht: bitte 20 Sekunden warten oder ein anderes Modell wählen.")
        );
        let t = rate_limit_hint(h(&[("anthropic-ratelimit-tokens-limit", "30000"), ("retry-after", "125")])).unwrap_or_default();
        assert!(t.contains("30.000 Token pro Minute") && t.contains("3 Minuten"), "{t}");
        assert!(rate_limit_hint(h(&[("retry-after-ms", "800")])).is_some_and(|t| t.contains("einen Moment")));
        assert_eq!(rate_limit_hint(h(&[("retry-after", "Wed, 21 Oct 2026 07:28:00 GMT")])), None, "a date is not guessed");
        assert_eq!(rate_limit_hint(h(&[])), None);
        assert_eq!(Error::busy("x").with_hint(" ").hint, None);
    }
}
