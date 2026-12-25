//! Validation rules of input fields (language.md, section 5.4).

use crate::value::{Value, parse_number};

/// Why `value` breaks the first of `rules` it breaks, for the person; `None` when it is fine.
pub fn check(rules: &Value, value: &Value) -> Option<String> {
    let rule = |name: &str| Some(rules.member(name)).filter(|v| !v.is_nothing() && *v != Value::Bool(false));
    let empty = match value {
        Value::Null | Value::Absent => true,
        Value::Str(s) => s.is_empty(),
        Value::List(v) => v.is_empty(),
        Value::Obj(o) => o.is_empty(),
        _ => false,
    };
    if empty {
        return rule("required").map(|_| "Bitte ausfüllen".to_string());
    }
    let text = value.as_text();
    let length = match value {
        Value::List(v) => v.len(),
        _ => text.chars().count(),
    } as f64;
    let number = leading_number(&text);
    let limit = |name: &str| rule(name).map(|v| v.number());
    let shown = |n: f64| crate::value::number_text(n).replace('.', ",");
    if rule("email").is_some() && !is_email(&text) {
        return Some("Das ist keine E-Mail-Adresse".into());
    }
    if rule("url").is_some() && !is_url(&text) {
        return Some("Das ist keine Webadresse (mit https://)".into());
    }
    if rule("numeric").is_some() && number.is_none() {
        return Some("Bitte eine Zahl eingeben".into());
    }
    if let Some(n) = limit("minLength").filter(|n| length < *n) {
        return Some(format!("Mindestens {} Zeichen", shown(n)));
    }
    if let Some(n) = limit("maxLength").filter(|n| length > *n) {
        return Some(format!("Höchstens {} Zeichen", shown(n)));
    }
    if let Some(n) = limit("min").filter(|n| number.unwrap_or(0.0) < *n) {
        return Some(format!("Mindestens {}", shown(n)));
    }
    if let Some(n) = limit("max").filter(|n| number.unwrap_or(0.0) > *n) {
        return Some(format!("Höchstens {}", shown(n)));
    }
    // The regex crate runs in linear time; one it cannot read checks nothing.
    if let Some(Value::Str(p)) = rule("pattern")
        && p.len() <= 500
        && let Ok(re) = regex::RegexBuilder::new(&p).size_limit(1 << 18).build()
        && !re.is_match(&text)
    {
        return Some("Das passt nicht zum erwarteten Format".into());
    }
    None
}

/// ECMAScript's `parseFloat`: the number a text starts with.
fn leading_number(s: &str) -> Option<f64> {
    let s = s.trim_start();
    let end = s.find(|c: char| !(c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E'))).unwrap_or(s.len()).min(400);
    (1..=end).rev().find_map(|n| s.get(..n).and_then(parse_number))
}

fn is_email(s: &str) -> bool {
    let Some((local, domain)) = s.split_once('@') else { return false };
    let inner_dot = domain.char_indices().any(|(i, c)| c == '.' && i > 0 && i + 1 < domain.len());
    !local.is_empty() && !domain.contains('@') && inner_dot && !s.contains(char::is_whitespace)
}

fn is_url(s: &str) -> bool {
    let Some((scheme, rest)) = s.split_once("://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    scheme.starts_with(|c: char| c.is_ascii_alphabetic())
        && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
        && !host.is_empty()
        && !s.contains(char::is_whitespace)
}
