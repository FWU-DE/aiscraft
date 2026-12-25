//! Values of a program and their conversions (language.md, sections 3.1 to 3.3). Conversions
//! follow ECMAScript, as the spec asks, except that a number is never NaN or infinite here.

use crate::parse::Expr;

/// Text longer than this (bytes) is cut, wherever it comes from.
pub const MAX_TEXT: usize = 32 * 1024;
/// Values nested deeper than this are not kept in state.
pub const MAX_VALUE_DEPTH: usize = 24;

#[derive(Debug, Clone, PartialEq, Default)]
pub enum Value {
    #[default]
    Null,
    /// Nothing at all: an unresolved reference or a dropped component. Left out of lists, null
    /// everywhere else.
    Absent,
    Bool(bool),
    Num(f64),
    Str(String),
    List(Vec<Value>),
    /// Keys in the order written; a repeated key keeps its last value.
    Obj(Vec<(String, Value)>),
    Node(Box<Node>),
    Action(Vec<Step>),
    /// A `$variable` in a bindable prop: its name (with `$`).
    Binding(String),
}

/// A component with its arguments mapped to props.
#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub kind: &'static str,
    /// The statement it was written in.
    pub statement: String,
    /// Only props that are neither null nor absent.
    pub props: Vec<(&'static str, Value)>,
}

/// One action of a plan (language.md, section 6.3).
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// The value is evaluated when the action runs; `env` holds the loop variables around it.
    Set {
        target: String,
        value: Expr,
        env: Vec<(String, Value)>,
    },
    Reset(Vec<String>),
    Run(String),
    ToAssistant {
        message: String,
        context: Option<Value>,
    },
    OpenUrl(String),
    Custom {
        name: &'static str,
        args: Vec<Value>,
    },
}

impl Node {
    pub fn prop(&self, name: &str) -> &Value {
        self.props.iter().find(|(k, _)| *k == name).map_or(&Value::Null, |(_, v)| v)
    }

    /// A prop as text; empty when it is missing.
    pub fn text(&self, name: &str) -> String {
        self.prop(name).as_text()
    }

    pub fn list(&self, name: &str) -> &[Value] {
        match self.prop(name) {
            Value::List(v) => v,
            _ => &[],
        }
    }
}

impl Value {
    pub fn str(s: impl Into<String>) -> Value {
        let mut s: String = s.into();
        cut(&mut s);
        Value::Str(s)
    }

    pub fn num(n: f64) -> Value {
        Value::Num(if n.is_finite() { n } else { 0.0 })
    }

    pub fn is_nothing(&self) -> bool {
        matches!(self, Value::Null | Value::Absent)
    }

    pub fn truthy(&self) -> bool {
        match self {
            Value::Null | Value::Absent => false,
            Value::Bool(b) => *b,
            Value::Num(n) => *n != 0.0,
            Value::Str(s) => !s.is_empty(),
            _ => true,
        }
    }

    /// `toNumber`: a number, a numeric string, `true` as 1; everything else is 0.
    pub fn number(&self) -> f64 {
        match self {
            Value::Num(n) => *n,
            Value::Bool(true) => 1.0,
            Value::Str(s) => parse_number(s).unwrap_or(0.0),
            _ => 0.0,
        }
    }

    /// The text of a value as ECMAScript joins it into a string; null is empty.
    pub fn as_text(&self) -> String {
        match self {
            Value::Null | Value::Absent | Value::Action(_) | Value::Binding(_) => String::new(),
            Value::Bool(b) => b.to_string(),
            Value::Num(n) => number_text(*n),
            Value::Str(s) => s.clone(),
            Value::List(v) => {
                let mut out = String::new();
                for (i, x) in v.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    out.push_str(&x.as_text());
                    if out.len() > MAX_TEXT {
                        break;
                    }
                }
                cut(&mut out);
                out
            }
            Value::Obj(_) | Value::Node(_) => "[object Object]".into(),
        }
    }

    /// `a.b`: a field, or the field of every element of a list (section 3.3).
    pub fn member(&self, field: &str) -> Value {
        match self {
            Value::Obj(o) => o.iter().find(|(k, _)| k == field).map_or(Value::Null, |(_, v)| v.clone()),
            Value::List(v) if field == "length" => Value::Num(v.len() as f64),
            Value::List(v) => Value::List(
                v.iter()
                    .map(|x| match x {
                        // One level: a list inside the list is read by position (`m.0`).
                        Value::List(inner) => field.parse::<usize>().ok().and_then(|i| inner.get(i)).cloned().unwrap_or_default(),
                        Value::Obj(_) => x.member(field),
                        _ => Value::Null,
                    })
                    .collect(),
            ),
            _ => Value::Null,
        }
    }

    /// `a[i]`.
    pub fn index(&self, i: &Value) -> Value {
        match (self, i) {
            (_, Value::Null | Value::Absent) => Value::Null,
            (Value::List(v), i) => {
                let n = i.number();
                if n < 0.0 || n.fract() != 0.0 { Value::Null } else { v.get(n as usize).cloned().unwrap_or_default() }
            }
            (Value::Obj(_), i) => self.member(&i.as_text()),
            _ => Value::Null,
        }
    }

    /// A dot path (`"customer.name"`); the empty path is the value itself.
    pub fn path(&self, path: &str) -> Value {
        if path.is_empty() {
            return self.clone();
        }
        path.split('.').take(16).fold(self.clone(), |v, f| v.member(f))
    }

    /// How many values this holds, texts counted by length; stops counting at `max`.
    pub fn size(&self, max: usize) -> usize {
        let sum = |it: &mut dyn Iterator<Item = &Value>| {
            let mut n = 1;
            for v in it {
                if n >= max {
                    break;
                }
                n += v.size(max - n);
            }
            n
        };
        match self {
            Value::Str(s) => 1 + s.len() / 64,
            Value::List(v) => sum(&mut v.iter()),
            Value::Obj(o) => sum(&mut o.iter().map(|(_, v)| v)),
            Value::Node(n) => sum(&mut n.props.iter().map(|(_, v)| v)),
            Value::Action(s) => 1 + s.len() * 4,
            _ => 1,
        }
    }

    /// Whether it nests no deeper than `left` levels.
    pub fn within_depth(&self, left: usize) -> bool {
        match self {
            Value::List(v) => left > 0 && v.iter().all(|x| x.within_depth(left - 1)),
            Value::Obj(o) => left > 0 && o.iter().all(|(_, x)| x.within_depth(left - 1)),
            Value::Node(n) => left > 0 && n.props.iter().all(|(_, x)| x.within_depth(left - 1)),
            _ => true,
        }
    }
}

/// Cut a text at [`MAX_TEXT`] bytes, on a character boundary.
pub fn cut(s: &mut String) {
    if s.len() > MAX_TEXT {
        let mut at = MAX_TEXT;
        while !s.is_char_boundary(at) {
            at -= 1;
        }
        s.truncate(at);
    }
}

/// ECMAScript's text-to-number for finite results; `None` where it gives NaN or infinity.
pub fn parse_number(s: &str) -> Option<f64> {
    let s = s.trim();
    if s.is_empty() {
        return Some(0.0);
    }
    for (prefix, radix) in [("0x", 16), ("0b", 2), ("0o", 8)] {
        if let Some(d) = s.strip_prefix(prefix).or_else(|| s.strip_prefix(prefix.to_uppercase().as_str())) {
            return u64::from_str_radix(d, radix).ok().filter(|_| !d.starts_with('+')).map(|n| n as f64);
        }
    }
    // Rust also reads "inf" and "nan".
    if !s.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')) {
        return None;
    }
    s.parse::<f64>().ok().filter(|n| n.is_finite())
}

/// ECMAScript's number-to-text.
pub fn number_text(n: f64) -> String {
    if n == 0.0 {
        return "0".into();
    }
    let a = n.abs();
    if (1e-6..1e21).contains(&a) {
        return n.to_string();
    }
    let s = format!("{n:e}");
    match s.split_once('e') {
        Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
        _ => s,
    }
}

/// `==` (IsLooselyEqual). Two lists or objects are equal only when they are the same one in
/// ECMAScript; values have no identity here, so they never are.
pub fn loosely_equal(a: &Value, b: &Value) -> bool {
    use Value::*;
    match (a, b) {
        (Null | Absent, Null | Absent) => true,
        (Null | Absent, _) | (_, Null | Absent) => false,
        (Num(x), Num(y)) => x == y,
        (Str(x), Str(y)) => x == y,
        (Bool(x), Bool(y)) => x == y,
        (Bool(x), y) | (y, Bool(x)) => loosely_equal(&Num(f64::from(u8::from(*x))), y),
        (Num(x), Str(y)) | (Str(y), Num(x)) => parse_number(y) == Some(*x),
        (List(_), Num(_) | Str(_)) => loosely_equal(&Str(a.as_text()), b),
        (Num(_) | Str(_), List(_)) => loosely_equal(a, &Str(b.as_text())),
        _ => false,
    }
}

/// The order `localeCompare` gives for the texts that occur here: spaces, punctuation, digits,
/// then letters without regard to accents and case; accents and then lower case first decide ties.
pub fn collation_key(s: &str) -> (Vec<(u8, u32)>, Vec<u8>, Vec<bool>) {
    let (mut base, mut accents, mut upper) = (Vec::new(), Vec::new(), Vec::new());
    for c in s.chars().take(500) {
        let low = c.to_lowercase().next().unwrap_or(c);
        let (letters, accent) = fold(low);
        for l in letters.chars() {
            let class = if l.is_whitespace() {
                0
            } else if l.is_alphabetic() {
                3
            } else if l.is_numeric() {
                2
            } else {
                1
            };
            base.push((class, l as u32));
            accents.push(accent);
            upper.push(c.is_uppercase());
        }
    }
    (base, accents, upper)
}

/// The base letters and the rank of the accent of a lower-case letter.
fn fold(c: char) -> (String, u8) {
    const TABLE: [(&str, &str); 13] = [
        ("a", "áàâäãåāăą"),
        ("c", "çćč"),
        ("d", "ď"),
        ("e", "éèêëēėęě"),
        ("g", "ğģ"),
        ("i", "íìîïīį"),
        ("l", "ĺľļ"),
        ("n", "ñńňņ"),
        ("o", "óòôöõōő"),
        ("r", "ŕř"),
        ("s", "śšşș"),
        ("u", "úùûüūůűų"),
        ("z", "źżž"),
    ];
    match c {
        'ß' => return ("ss".into(), 1),
        'æ' => return ("ae".into(), 1),
        'œ' => return ("oe".into(), 1),
        _ => {}
    }
    for (base, marked) in TABLE {
        if let Some(i) = marked.chars().position(|m| m == c) {
            return (base.into(), i as u8 + 1);
        }
    }
    (c.to_string(), 0)
}
