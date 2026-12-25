//! Statements and expressions (language.md, sections 1.3 to 1.6). Parsing never fails as a whole:
//! a line without the shape `name = …` and a statement whose expression does not parse are left
//! out. Unclosed strings and brackets at the end are closed (section 4), so an answer that is
//! still coming in gives a program at every point.

use crate::source::statement_start;
use crate::value::Value;

/// Program text longer than this (bytes) is cut.
pub const MAX_SOURCE: usize = 64 * 1024;
/// Most statements of a program.
pub const MAX_STATEMENTS: usize = 1000;
/// Expressions nested deeper than this are left out: everything that walks them is recursive.
const MAX_DEPTH: usize = 48;

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Lit(Value),
    Ref(String),
    /// `$name`, with the `$`.
    State(String),
    List(Vec<Expr>),
    Obj(Vec<(String, Expr)>),
    /// `Name(…)`.
    Component(String, Vec<Expr>),
    /// `@Name(…)`, without the `@`.
    Call(String, Vec<Expr>),
    Member(Box<Expr>, String),
    Index(Box<Expr>, Box<Expr>),
    Not(Box<Expr>),
    Neg(Box<Expr>),
    Binary(Op, Box<Expr>, Box<Expr>),
    Cond(Box<Expr>, Box<Expr>, Box<Expr>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Or,
    And,
    Eq,
    Ne,
    Gt,
    Lt,
    Ge,
    Le,
    Add,
    Sub,
    Mul,
    Div,
    Rem,
}

impl Op {
    /// Binding strength; higher binds tighter.
    fn level(self) -> u8 {
        match self {
            Op::Or => 1,
            Op::And => 2,
            Op::Eq | Op::Ne => 3,
            Op::Gt | Op::Lt | Op::Ge | Op::Le => 4,
            Op::Add | Op::Sub => 5,
            Op::Mul | Op::Div | Op::Rem => 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Statement {
    /// With the `$` for a state variable.
    pub name: String,
    pub expr: Expr,
}

/// The statements in order, each name once (the last definition wins, at its first place), and
/// whether the text ended inside a string or a bracket.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parsed {
    pub statements: Vec<Statement>,
    pub incomplete: bool,
    /// The text held something besides comments and blank lines.
    pub has_text: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Name(String),
    State(String),
    Func(String),
    Str(String),
    /// The value and the text as written (a field after a `.` is its text).
    Num(f64, String),
    Op(Op),
    /// `=`, `!`, `?`, `:`, `.`, `,` and brackets.
    Sign(char),
}

/// Parse the program text (after [`crate::source::extract`]). `complete`: the text is all there;
/// otherwise its last statement never replaces an earlier one of the same name while it is cut off.
pub fn parse(src: &str, complete: bool) -> Parsed {
    let mut end = src.len().min(MAX_SOURCE);
    while !src.is_char_boundary(end) {
        end -= 1;
    }
    let src = src.get(..end).unwrap_or("");
    let mut out = Parsed::default();
    let mut pos = 0;
    while let Some(rest) = src.get(pos..).filter(|r| !r.is_empty()) {
        let line_len = rest.find('\n').map_or(rest.len(), |i| i + 1);
        let line = rest.get(..line_len).unwrap_or("");
        let Some((name, at)) = statement_start(line) else {
            let l = line.trim();
            out.has_text |= !l.is_empty() && !l.starts_with("//") && !l.starts_with('#');
            pos += line_len;
            continue;
        };
        out.has_text = true;
        let mut lexer = Lexer { src: rest, pos: at, toks: Vec::new(), brackets: Vec::new(), cut: false };
        lexer.statement();
        pos += lexer.pos.max(1);
        let cut = lexer.cut || !lexer.brackets.is_empty();
        out.incomplete |= cut;
        let mut parser = Parser { toks: &lexer.toks, i: 0, nesting: 0 };
        let Some((expr, _)) = parser.expr() else { continue };
        let full = out.statements.len() >= MAX_STATEMENTS;
        match out.statements.iter_mut().find(|s| s.name == name) {
            Some(_) if cut && !complete => {}
            Some(s) => s.expr = expr,
            None if full => break,
            None => out.statements.push(Statement { name: name.to_string(), expr }),
        }
    }
    out
}

struct Lexer<'a> {
    src: &'a str,
    pos: usize,
    toks: Vec<Tok>,
    brackets: Vec<char>,
    /// The text ended inside a string.
    cut: bool,
}

impl Lexer<'_> {
    fn peek(&self) -> Option<char> {
        self.src.get(self.pos..).and_then(|r| r.chars().next())
    }

    fn rest(&self) -> &str {
        self.src.get(self.pos..).unwrap_or("")
    }

    /// Read the tokens of one statement, up to and with the newline that ends it.
    fn statement(&mut self) {
        while let Some(c) = self.peek() {
            if c == '\n' {
                self.pos += 1;
                if self.brackets.is_empty() && !self.goes_on() {
                    return;
                }
                continue;
            }
            if c == '#' || self.rest().starts_with("//") {
                self.pos += self.rest().find('\n').unwrap_or(self.rest().len());
                continue;
            }
            self.token(c);
        }
    }

    /// Whether a statement goes on after a newline outside brackets: a ternary is open, or the
    /// next line starts with `?` (section 1.4).
    fn goes_on(&self) -> bool {
        let mut depth = 0i32;
        let mut open = 0i32;
        let mut operand = true;
        for t in &self.toks {
            match t {
                Tok::Sign('(' | '[' | '{') => depth += 1,
                Tok::Sign(')' | ']' | '}') => {
                    depth -= 1;
                    operand = true;
                }
                _ if depth > 0 => {}
                Tok::Sign('?') => {
                    open += 1;
                    operand = false;
                }
                Tok::Sign(':') => {
                    open -= 1;
                    operand = false;
                }
                Tok::Sign('!') | Tok::Op(_) => {}
                _ => operand = true,
            }
        }
        if open > 0 || !operand {
            return true;
        }
        let mut rest = self.rest();
        loop {
            rest = rest.trim_start();
            if rest.starts_with('#') || rest.starts_with("//") {
                rest = rest.find('\n').and_then(|i| rest.get(i..)).unwrap_or("");
            } else {
                return rest.starts_with('?');
            }
        }
    }

    fn word(&mut self) -> String {
        let r = self.rest();
        let n = r.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(r.len());
        let w = r.get(..n).unwrap_or("").to_string();
        self.pos += n;
        w
    }

    fn token(&mut self, c: char) {
        let second = self.rest().chars().nth(1);
        let word_next = second.is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
        // After a value a `-` subtracts, else it belongs to the number.
        let after_value = matches!(self.toks.last(), Some(Tok::Name(_) | Tok::State(_) | Tok::Str(_) | Tok::Num(..) | Tok::Sign(')' | ']')));
        let two = |s: &str| self.rest().starts_with(s);
        let op = match c {
            '=' if two("==") => Some((Op::Eq, 2)),
            '!' if two("!=") => Some((Op::Ne, 2)),
            '>' => Some(if two(">=") { (Op::Ge, 2) } else { (Op::Gt, 1) }),
            '<' => Some(if two("<=") { (Op::Le, 2) } else { (Op::Lt, 1) }),
            '&' => Some((Op::And, if two("&&") { 2 } else { 1 })),
            '|' => Some((Op::Or, if two("||") { 2 } else { 1 })),
            '+' => Some((Op::Add, 1)),
            '*' => Some((Op::Mul, 1)),
            '/' => Some((Op::Div, 1)),
            '%' => Some((Op::Rem, 1)),
            '-' if after_value || !second.is_some_and(|d| d.is_ascii_digit()) => Some((Op::Sub, 1)),
            _ => None,
        };
        if let Some((op, len)) = op {
            self.toks.push(Tok::Op(op));
            self.pos += len;
            return;
        }
        match c {
            '"' | '\'' => self.string(c),
            '-' | '0'..='9' => self.number(),
            'a'..='z' | 'A'..='Z' | '_' => {
                let w = self.word();
                self.toks.push(Tok::Name(w));
            }
            '$' | '@' if word_next => {
                self.pos += 1;
                let w = self.word();
                self.toks.push(if c == '$' { Tok::State(format!("${w}")) } else { Tok::Func(w) });
            }
            '(' | '[' | '{' => {
                self.brackets.push(c);
                self.sign(c);
            }
            ')' | ']' | '}' => {
                let opener = match c {
                    ')' => '(',
                    ']' => '[',
                    _ => '{',
                };
                // A closing bracket that matches nothing is skipped.
                if self.brackets.last() == Some(&opener) {
                    self.brackets.pop();
                    self.sign(c);
                } else {
                    self.pos += 1;
                }
            }
            '=' | '!' | '?' | ':' | '.' | ',' => self.sign(c),
            // Spaces and characters without a meaning.
            _ => self.pos += c.len_utf8(),
        }
    }

    fn sign(&mut self, c: char) {
        self.toks.push(Tok::Sign(c));
        self.pos += 1;
    }

    fn number(&mut self) {
        let b = self.src.as_bytes();
        let digits = |mut i: usize| {
            while b.get(i).is_some_and(u8::is_ascii_digit) {
                i += 1;
            }
            i
        };
        let start = self.pos;
        let mut i = digits(start + usize::from(b.get(start) == Some(&b'-')));
        if b.get(i) == Some(&b'.') && b.get(i + 1).is_some_and(u8::is_ascii_digit) {
            i = digits(i + 1);
        }
        if matches!(b.get(i), Some(b'e' | b'E')) {
            i += 1;
            if matches!(b.get(i), Some(b'+' | b'-')) {
                i += 1;
            }
            i = digits(i);
        }
        let text = self.src.get(start..i).unwrap_or("0");
        self.toks.push(Tok::Num(crate::value::parse_number(text).unwrap_or(0.0), text.to_string()));
        self.pos = i;
    }

    fn string(&mut self, quote: char) {
        self.pos += 1;
        let mut out = String::new();
        let mut chars = self.src.get(self.pos..).unwrap_or("").char_indices();
        let mut used = None;
        while let Some((i, c)) = chars.next() {
            if c == quote {
                used = Some(i + 1);
                break;
            }
            if c != '\\' {
                out.push(c);
                continue;
            }
            match chars.next() {
                None => out.push('\\'),
                Some((_, 'n')) => out.push('\n'),
                Some((_, 't')) => out.push('\t'),
                Some((_, 'r')) if quote == '"' => out.push('\r'),
                Some((_, 'b' | 'f')) if quote == '"' => {}
                Some((at, 'u')) if quote == '"' => {
                    let from = self.pos + at + 1;
                    let (ch, len) = self.unicode(from);
                    out.push(ch);
                    for _ in 0..len {
                        chars.next();
                    }
                }
                Some((_, c)) => out.push(c),
            }
        }
        self.cut |= used.is_none();
        self.pos = used.map_or(self.src.len(), |n| self.pos + n);
        crate::value::cut(&mut out);
        self.toks.push(Tok::Str(out));
    }

    /// The character of the hex digits at `from` (after `\u`), a surrogate pair joined, and how
    /// many characters it took.
    fn unicode(&self, from: usize) -> (char, usize) {
        let hex = |at: usize| self.src.get(at..at + 4).filter(|h| h.chars().all(|c| c.is_ascii_hexdigit())).and_then(|h| u32::from_str_radix(h, 16).ok());
        let Some(first) = hex(from) else { return ('\u{fffd}', 0) };
        if (0xd800..0xdc00).contains(&first)
            && self.src.get(from + 4..from + 6) == Some("\\u")
            && let Some(second) = hex(from + 6).filter(|s| (0xdc00..0xe000).contains(s))
        {
            let c = 0x10000 + ((first - 0xd800) << 10) + (second - 0xdc00);
            return (char::from_u32(c).unwrap_or('\u{fffd}'), 10);
        }
        (char::from_u32(first).unwrap_or('\u{fffd}'), 4)
    }
}

struct Parser<'a> {
    toks: &'a [Tok],
    i: usize,
    nesting: usize,
}

/// An expression and how deep it nests.
type Sub = Option<(Expr, usize)>;

fn node(depth: usize, e: Expr) -> Sub {
    (depth < MAX_DEPTH).then_some((e, depth + 1))
}

impl Parser<'_> {
    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.i)
    }

    fn is(&self, c: char) -> bool {
        self.peek() == Some(&Tok::Sign(c))
    }

    fn eat(&mut self, c: char) -> bool {
        let hit = self.is(c);
        self.i += usize::from(hit);
        hit
    }

    fn expr(&mut self) -> Sub {
        if self.nesting >= MAX_DEPTH {
            return None;
        }
        self.nesting += 1;
        let out = self.ternary();
        self.nesting -= 1;
        out
    }

    fn ternary(&mut self) -> Sub {
        let (cond, d) = self.binary(1)?;
        if !self.eat('?') {
            return Some((cond, d));
        }
        let (a, da) = self.expr()?;
        // Still coming in: the other branch is nothing yet.
        let (b, db) = if self.eat(':') { self.expr()? } else { (Expr::Lit(Value::Null), 0) };
        node(d.max(da).max(db), Expr::Cond(Box::new(cond), Box::new(a), Box::new(b)))
    }

    fn binary(&mut self, min: u8) -> Sub {
        let (mut left, mut d) = self.unary()?;
        while let Some(Tok::Op(op)) = self.peek().cloned()
            && op.level() >= min
        {
            self.i += 1;
            let (right, dr) = self.binary(op.level() + 1)?;
            (left, d) = node(d.max(dr), Expr::Binary(op, Box::new(left), Box::new(right)))?;
        }
        Some((left, d))
    }

    fn unary(&mut self) -> Sub {
        let mut signs = Vec::new();
        loop {
            match self.peek() {
                Some(Tok::Sign('!')) => signs.push(true),
                Some(Tok::Op(Op::Sub)) => signs.push(false),
                _ => break,
            }
            self.i += 1;
        }
        let (mut e, mut d) = self.postfix()?;
        for not in signs.into_iter().rev() {
            let inner = Box::new(e);
            (e, d) = node(d, if not { Expr::Not(inner) } else { Expr::Neg(inner) })?;
        }
        Some((e, d))
    }

    fn postfix(&mut self) -> Sub {
        let (mut e, mut d) = self.primary()?;
        loop {
            if self.eat('.') {
                let Some(field) = self.key() else { return Some((e, d)) };
                (e, d) = node(d, Expr::Member(Box::new(e), field))?;
                // `foo.bar(x)` is no call.
                self.skip_arguments();
            } else if self.eat('[') {
                let (i, di) = if self.is(']') || self.peek().is_none() { (Expr::Lit(Value::Null), 0) } else { self.expr()? };
                self.close(']');
                (e, d) = node(d.max(di), Expr::Index(Box::new(e), Box::new(i)))?;
            } else {
                return Some((e, d));
            }
        }
    }

    fn primary(&mut self) -> Sub {
        let t = self.peek().cloned()?;
        self.i += 1;
        let leaf = |e| Some((e, 1));
        match t {
            Tok::Str(s) => leaf(Expr::Lit(Value::Str(s))),
            Tok::Num(n, _) => leaf(Expr::Lit(Value::Num(n))),
            Tok::State(s) => {
                // `$x = value` inside an expression: the binding; the value is not used.
                if self.eat('=') {
                    self.expr()?;
                }
                leaf(Expr::State(s))
            }
            Tok::Func(name) => {
                let (args, d) = self.arguments()?;
                node(d, Expr::Call(name, args))
            }
            Tok::Name(n) => match n.as_str() {
                "true" => leaf(Expr::Lit(Value::Bool(true))),
                "false" => leaf(Expr::Lit(Value::Bool(false))),
                "null" => leaf(Expr::Lit(Value::Null)),
                _ if n.starts_with(|c: char| c.is_ascii_uppercase()) && self.is('(') && !crate::eval::is_reserved_function(&n) => {
                    let (args, d) = self.arguments()?;
                    node(d, Expr::Component(n, args))
                }
                _ => {
                    self.skip_arguments();
                    leaf(Expr::Ref(n))
                }
            },
            Tok::Sign('(') => {
                let inner = self.expr();
                self.close(')');
                inner
            }
            Tok::Sign('[') => {
                let (items, d) = self.items(']')?;
                node(d, Expr::List(items))
            }
            Tok::Sign('{') => self.object(),
            _ => None,
        }
    }

    fn object(&mut self) -> Sub {
        let mut out: Vec<(String, Expr)> = Vec::new();
        let mut depth = 0;
        while !self.eat('}') {
            if self.eat(',') {
                continue;
            }
            if self.peek().is_none() {
                break;
            }
            let Some(key) = self.key() else { continue };
            if !self.eat(':') || self.peek().is_none() || self.is('}') {
                continue;
            }
            let (v, d) = self.expr()?;
            depth = depth.max(d);
            match out.iter_mut().find(|(k, _)| *k == key) {
                Some(e) => e.1 = v,
                None => out.push((key, v)),
            }
        }
        node(depth, Expr::Obj(out))
    }

    /// An object key or a field after `.`; always moves on unless the statement is over.
    fn key(&mut self) -> Option<String> {
        let t = self.peek().cloned()?;
        self.i += 1;
        Some(match t {
            Tok::Name(s) | Tok::Str(s) | Tok::Num(_, s) | Tok::Func(s) => s,
            Tok::State(s) => s.trim_start_matches('$').to_string(),
            _ => "?".into(),
        })
    }

    fn arguments(&mut self) -> Option<(Vec<Expr>, usize)> {
        if self.eat('(') { self.items(')') } else { Some((Vec::new(), 0)) }
    }

    /// Expressions up to `close`; commas are optional.
    fn items(&mut self, close: char) -> Option<(Vec<Expr>, usize)> {
        let mut out = Vec::new();
        let mut depth = 0;
        while !self.eat(close) {
            if self.eat(',') {
                continue;
            }
            if self.peek().is_none() {
                break;
            }
            let (e, d) = self.expr()?;
            depth = depth.max(d);
            out.push(e);
        }
        Some((out, depth))
    }

    /// Up to and with `c`: anything left before it is dropped.
    fn close(&mut self, c: char) {
        let mut depth = 0usize;
        while let Some(t) = self.peek() {
            match t {
                Tok::Sign(x) if *x == c && depth == 0 => {
                    self.i += 1;
                    return;
                }
                Tok::Sign('(' | '[' | '{') => depth += 1,
                Tok::Sign(')' | ']' | '}') => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.i += 1;
        }
    }

    fn skip_arguments(&mut self) {
        if self.eat('(') {
            self.close(')');
        }
    }
}
