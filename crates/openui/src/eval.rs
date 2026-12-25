//! From statements to a tree of components (language.md, sections 2, 3 and 8).
//!
//! A mistake removes the smallest possible part and is reported; the rest is shown. Programs are
//! written by a model, so evaluation is bounded: a budget over all steps and copied values, a
//! nesting limit, and no endless references. When a limit is hit the rest is empty and
//! [`Evaluation::cut`] says so.

use std::collections::{BTreeMap, HashMap, HashSet};

use crate::library::{Library, Prop, Type};
use crate::parse::{Expr, Op, Parsed, Statement};
use crate::value::{MAX_VALUE_DEPTH, Node, Step, Value, collation_key, loosely_equal, parse_number};

/// Steps of one evaluation, copied values counted by size.
const BUDGET: usize = 200_000;
/// Expressions and references inside each other.
const MAX_DEPTH: usize = 96;
/// Most errors kept.
const MAX_ERRORS: usize = 50;

const BUILTINS: [&str; 14] = ["Count", "First", "Last", "Sum", "Avg", "Min", "Max", "Filter", "Sort", "Round", "Abs", "Floor", "Ceil", "Each"];
const ACTIONS: [&str; 5] = ["Set", "Reset", "Run", "ToAssistant", "OpenUrl"];

/// Names that are functions only with an `@`; without it they read as a reference.
pub(crate) fn is_reserved_function(name: &str) -> bool {
    BUILTINS.contains(&name) || ACTIONS.contains(&name)
}

pub type State = BTreeMap<String, Value>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub code: &'static str,
    /// Empty for problems of the whole program.
    pub statement: String,
    pub component: String,
    pub path: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Evaluation {
    pub root: Option<Node>,
    pub problems: Vec<Problem>,
    /// A size limit was hit: not everything is there.
    pub cut: bool,
}

fn is_data(expr: &Expr) -> bool {
    matches!(expr, Expr::Component(n, _) if n == "Query" || n == "Mutation")
}

/// The entry statement (section 2.2) and whether it is the fallback.
fn entry<'a>(lib: &Library, parsed: &'a Parsed) -> Option<(&'a Statement, bool)> {
    if let Some(s) = parsed.statements.iter().find(|s| s.name == "root") {
        return Some((s, false));
    }
    let calls_root = |s: &&Statement| !s.name.starts_with('$') && matches!(&s.expr, Expr::Component(n, _) if n == lib.root);
    parsed.statements.iter().find(calls_root).map(|s| (s, true))
}

/// The defaults of the declared `$variables`, and null for the others used (section 5.1).
pub fn defaults(lib: &Library, parsed: &Parsed) -> State {
    let mut state = State::new();
    for s in parsed.statements.iter().filter(|s| s.name.starts_with('$') && !is_data(&s.expr)) {
        let value = {
            let mut e = Eval::new(lib, parsed, &state, true);
            e.defaults = true;
            e.eval(&s.expr)
        };
        let keep = !matches!(value, Value::Absent | Value::Action(_) | Value::Node(_)) && value.within_depth(MAX_VALUE_DEPTH);
        state.insert(s.name.clone(), if keep { value } else { Value::Null });
    }
    for s in &parsed.statements {
        each_expr(&s.expr, &mut |e| {
            if let Expr::State(n) = e
                && !state.contains_key(n)
            {
                state.insert(n.clone(), Value::Null);
            }
        });
    }
    state
}

fn children(e: &Expr) -> Vec<&Expr> {
    match e {
        Expr::Lit(_) | Expr::Ref(_) | Expr::State(_) => vec![],
        Expr::List(v) | Expr::Component(_, v) | Expr::Call(_, v) => v.iter().collect(),
        Expr::Obj(o) => o.iter().map(|(_, v)| v).collect(),
        Expr::Member(a, _) | Expr::Not(a) | Expr::Neg(a) => vec![a],
        Expr::Index(a, b) | Expr::Binary(_, a, b) => vec![a, b],
        Expr::Cond(a, b, c) => vec![a, b, c],
    }
}

fn each_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    for c in children(e) {
        each_expr(c, f);
    }
}

/// Names used but not defined, and value statements the entry does not reach (section 2.3).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct References {
    pub unresolved: Vec<String>,
    pub orphans: Vec<String>,
}

pub fn references(lib: &Library, parsed: &Parsed) -> References {
    struct Walk<'a> {
        by_name: HashMap<&'a str, &'a Expr>,
        seen: HashSet<&'a str>,
        open: Vec<&'a str>,
        loops: Vec<&'a str>,
        unresolved: Vec<String>,
    }
    impl<'a> Walk<'a> {
        fn visit(&mut self, name: &'a str) {
            let missing = !self.by_name.contains_key(name);
            if missing || self.open.contains(&name) {
                if !self.unresolved.iter().any(|u| u == name) {
                    self.unresolved.push(name.to_string());
                }
            } else if self.open.len() < MAX_DEPTH
                && self.seen.insert(name)
                && let Some(e) = self.by_name.get(name).copied()
            {
                self.open.push(name);
                self.walk(e);
                self.open.pop();
            }
        }
        fn walk(&mut self, e: &'a Expr) {
            match e {
                Expr::Ref(n) if !self.loops.contains(&n.as_str()) => self.visit(n),
                Expr::Call(f, args) if f == "Each" => {
                    if let Some(a) = args.first() {
                        self.walk(a);
                    }
                    let var = match args.get(1) {
                        Some(Expr::Lit(Value::Str(s))) => s.as_str(),
                        _ => "",
                    };
                    self.loops.push(var);
                    if let Some(t) = args.get(2) {
                        self.walk(t);
                    }
                    self.loops.pop();
                }
                _ => children(e).into_iter().for_each(|c| self.walk(c)),
            }
        }
    }
    let Some((root, _)) = entry(lib, parsed) else { return References::default() };
    let mut w = Walk {
        by_name: parsed.statements.iter().filter(|s| !s.name.starts_with('$')).map(|s| (s.name.as_str(), &s.expr)).collect(),
        seen: HashSet::new(),
        open: Vec::new(),
        loops: Vec::new(),
        unresolved: Vec::new(),
    };
    w.visit(&root.name);
    for s in parsed.statements.iter().filter(|s| is_data(&s.expr)) {
        w.walk(&s.expr);
    }
    let orphan = |s: &&Statement| !s.name.starts_with('$') && !is_data(&s.expr) && !w.seen.contains(s.name.as_str());
    References { orphans: parsed.statements.iter().filter(orphan).map(|s| s.name.clone()).collect(), unresolved: w.unresolved }
}

/// The tree with this state. `complete`: the text is all there; before that nothing missing is a
/// problem.
pub fn evaluate(lib: &Library, parsed: &Parsed, state: &State, complete: bool) -> Evaluation {
    let mut e = Eval::new(lib, parsed, state, complete);
    let mut out = Evaluation::default();
    let found = entry(lib, parsed);
    if let Some((s, _)) = found
        && let Value::Node(n) = e.reference(&s.name)
    {
        out.root = Some(*n);
    }
    if complete {
        let whole = |code| Problem { code, statement: String::new(), component: String::new(), path: String::new() };
        if parsed.statements.is_empty() {
            if parsed.has_text {
                e.problems.push(whole("parse-failed"));
            }
        } else if out.root.is_none() || found.is_some_and(|(_, fallback)| fallback) {
            e.problems.push(whole("no-root"));
        }
    }
    out.problems = if complete { e.problems } else { Vec::new() };
    out.cut = e.cut;
    out
}

/// One expression with this state, for an action that runs now.
pub fn evaluate_expr(lib: &Library, parsed: &Parsed, state: &State, env: &[(String, Value)], expr: &Expr) -> Value {
    let mut e = Eval::new(lib, parsed, state, true);
    e.env = env.to_vec();
    e.eval(expr)
}

/// The value does not fit the type.
struct Mismatch;

struct Eval<'a> {
    lib: &'a Library,
    by_name: HashMap<&'a str, &'a Expr>,
    state: &'a State,
    complete: bool,
    /// Evaluating a state default: queries, library functions and actions are null.
    defaults: bool,
    /// Loop variables, innermost last.
    env: Vec<(String, Value)>,
    /// The statements being evaluated, innermost last.
    open: Vec<&'a str>,
    depth: usize,
    budget: usize,
    cut: bool,
    problems: Vec<Problem>,
}

impl<'a> Eval<'a> {
    fn new(lib: &'a Library, parsed: &'a Parsed, state: &'a State, complete: bool) -> Self {
        let by_name = parsed.statements.iter().filter(|s| !s.name.starts_with('$')).map(|s| (s.name.as_str(), &s.expr)).collect();
        Self { lib, by_name, state, complete, defaults: false, env: Vec::new(), open: Vec::new(), depth: 0, budget: BUDGET, cut: false, problems: Vec::new() }
    }

    fn statement(&self) -> String {
        self.open.last().copied().unwrap_or("").to_string()
    }

    fn problem(&mut self, code: &'static str, component: &str, path: &str) {
        let p = Problem { code, statement: self.statement(), component: component.into(), path: path.into() };
        if self.problems.len() < MAX_ERRORS && !self.problems.contains(&p) {
            self.problems.push(p);
        }
    }

    /// Take from the budget; false when it is used up.
    fn charge(&mut self, n: usize) -> bool {
        if n > self.budget {
            self.budget = 0;
            self.cut = true;
            return false;
        }
        self.budget -= n;
        true
    }

    fn copy(&mut self, v: &Value) -> Value {
        if self.charge(v.size(self.budget + 1)) { v.clone() } else { Value::Null }
    }

    /// Run `f` inside statement `name`; `Absent` for a missing one and one that is already open.
    fn enter<T>(&mut self, name: &str, missing: T, f: impl FnOnce(&mut Self, &'a Expr) -> T) -> T {
        let Some((key, expr)) = self.by_name.get_key_value(name).map(|(k, e)| (*k, *e)) else { return missing };
        if self.open.contains(&key) {
            return missing;
        }
        self.open.push(key);
        let out = f(self, expr);
        self.open.pop();
        out
    }

    fn reference(&mut self, name: &str) -> Value {
        if let Some(i) = self.env.iter().rposition(|(k, _)| k == name) {
            let v = self.env.get(i).map(|(_, v)| v.clone()).unwrap_or_default();
            return self.copy(&v);
        }
        self.enter(name, Value::Absent, |me, e| match e {
            // No tool runs here: a query shows its defaults, a mutation has not run.
            Expr::Component(k, args) if k == "Query" => match args.get(2) {
                Some(d) if !me.defaults => me.eval(d),
                _ => Value::Null,
            },
            Expr::Component(k, _) if k == "Mutation" => {
                Value::Obj(vec![("status".into(), Value::Str("idle".into())), ("data".into(), Value::Null), ("error".into(), Value::Null)])
            }
            e => me.eval(e),
        })
    }

    fn eval(&mut self, e: &Expr) -> Value {
        if self.depth >= MAX_DEPTH {
            self.cut = true;
            return Value::Null;
        }
        if !self.charge(1) {
            return Value::Null;
        }
        self.depth += 1;
        let out = self.eval_inner(e);
        self.depth -= 1;
        out
    }

    fn eval_inner(&mut self, e: &Expr) -> Value {
        match e {
            Expr::Lit(v) => self.copy(v),
            Expr::Ref(n) => self.reference(n),
            Expr::State(n) => match self.state.get(n) {
                Some(v) => self.copy(v),
                None => Value::Null,
            },
            Expr::List(items) => self.list(items),
            Expr::Obj(o) => Value::Obj(o.iter().map(|(k, v)| (k.clone(), self.plain(v))).collect()),
            Expr::Component(n, args) => self.component(n, args),
            Expr::Call(n, args) => self.call(n, args),
            Expr::Member(a, f) => {
                let a = self.eval(a);
                if self.charge(a.size(self.budget + 1)) { a.member(f) } else { Value::Null }
            }
            Expr::Index(a, i) => {
                let a = self.eval(a);
                let i = self.eval(i);
                a.index(&i)
            }
            Expr::Not(a) => Value::Bool(!self.eval(a).truthy()),
            Expr::Neg(a) => Value::num(-self.eval(a).number()),
            Expr::Binary(op, a, b) => self.binary(*op, a, b),
            Expr::Cond(c, a, b) => {
                if self.eval(c).truthy() {
                    self.eval(a)
                } else {
                    self.eval(b)
                }
            }
        }
    }

    /// A value where nothing counts as null.
    fn plain(&mut self, e: &Expr) -> Value {
        match self.eval(e) {
            Value::Absent => Value::Null,
            v => v,
        }
    }

    fn list(&mut self, items: &[Expr]) -> Value {
        let mut out = Vec::with_capacity(items.len());
        for (i, x) in items.iter().enumerate() {
            if is_data(x) {
                self.problem("inline-reserved", "", &format!("/{i}"));
                continue;
            }
            match self.eval(x) {
                Value::Absent => {}
                v => out.push(v),
            }
        }
        Value::List(out)
    }

    fn binary(&mut self, op: Op, a: &Expr, b: &Expr) -> Value {
        let a = self.plain(a);
        match op {
            Op::And if !a.truthy() => return a,
            Op::Or if a.truthy() => return a,
            Op::And | Op::Or => return self.plain(b),
            _ => {}
        }
        let b = self.plain(b);
        let (x, y) = (a.number(), b.number());
        match op {
            Op::Add if matches!(a, Value::Str(_)) || matches!(b, Value::Str(_)) => {
                let mut s = a.as_text();
                s.push_str(&b.as_text());
                let v = Value::str(s);
                if self.charge(v.size(usize::MAX)) { v } else { Value::Null }
            }
            Op::Add => Value::num(x + y),
            Op::Sub => Value::num(x - y),
            Op::Mul => Value::num(x * y),
            Op::Div => Value::num(if y == 0.0 { 0.0 } else { x / y }),
            Op::Rem => Value::num(if y == 0.0 { 0.0 } else { x % y }),
            Op::Eq => Value::Bool(loosely_equal(&a, &b)),
            Op::Ne => Value::Bool(!loosely_equal(&a, &b)),
            Op::Gt => Value::Bool(x > y),
            Op::Lt => Value::Bool(x < y),
            Op::Ge => Value::Bool(x >= y),
            Op::Le => Value::Bool(x <= y),
            Op::And | Op::Or => Value::Null,
        }
    }

    fn component(&mut self, name: &str, args: &[Expr]) -> Value {
        match name {
            // Only the whole right side of a statement; inside an expression they are null.
            "Query" | "Mutation" => return Value::Null,
            "Action" => return self.plan(args),
            _ => {}
        }
        let lib = self.lib;
        let Some(c) = lib.components.iter().find(|c| c.name == name) else {
            self.problem("unknown-component", name, "");
            return Value::Absent;
        };
        match self.arguments(name, c.props, args, true) {
            Some(values) => {
                let props = c.props.iter().map(|p| p.name).zip(values).filter(|(_, v)| !v.is_nothing()).collect();
                Value::Node(Box::new(Node { kind: c.name, statement: self.statement(), props }))
            }
            None => Value::Absent,
        }
    }

    /// The arguments in the order of the props, each checked (section 8.4). `None`: a required one
    /// is missing or wrong, so the call is dropped.
    fn arguments(&mut self, name: &str, props: &[Prop], args: &[Expr], component: bool) -> Option<Vec<Value>> {
        let mut out = Vec::with_capacity(props.len());
        for (i, p) in props.iter().enumerate() {
            let path = format!("/{}", p.name);
            let Some(arg) = args.get(i) else {
                if p.required && self.complete {
                    self.problem("missing-required", name, &path);
                    return None;
                }
                out.push(Value::Null);
                continue;
            };
            if p.bindable
                && let Expr::State(s) = arg
            {
                out.push(Value::Binding(s.clone()));
                continue;
            }
            match self.typed(arg, p.ty, name, &path) {
                // A function without its value gives null (section 4.2); only a component is dropped.
                Ok(Value::Absent) if p.required && !component => out.push(Value::Null),
                Ok(Value::Absent) if p.required && self.complete => {
                    self.problem("missing-required", name, &path);
                    return None;
                }
                Ok(Value::Null) if p.required && matches!(arg, Expr::Lit(Value::Null)) => {
                    self.problem("null-required", name, &path);
                    return None;
                }
                Ok(v) => out.push(v),
                Err(Mismatch) => {
                    self.problem("type-mismatch", name, &path);
                    if p.required {
                        return None;
                    }
                    out.push(Value::Null);
                }
            }
        }
        if args.len() > props.len() {
            self.problem("excess-args", name, "");
        }
        Some(out)
    }

    /// An argument for a prop of type `ty`. What the program states outright must fit; a computed
    /// value is converted where that makes sense and left out otherwise.
    fn typed(&mut self, e: &Expr, ty: Type, component: &str, path: &str) -> Result<Value, Mismatch> {
        if is_data(e) {
            self.problem("inline-reserved", component, path);
            return Ok(Value::Absent);
        }
        match (e, ty) {
            (Expr::Ref(n), _) if !self.env.iter().any(|(k, _)| k == n) && self.by_name.get(n.as_str()).is_some_and(|x| !is_data(x)) => {
                if self.depth >= MAX_DEPTH {
                    self.cut = true;
                    return Ok(Value::Null);
                }
                self.depth += 1;
                let out = self.enter(n, Ok(Value::Absent), |me, x| me.typed(x, ty, component, path));
                self.depth -= 1;
                out
            }
            (Expr::List(items), Type::List(inner)) => {
                let mut out = Vec::with_capacity(items.len());
                for (i, x) in items.iter().enumerate() {
                    let path = format!("{path}/{i}");
                    match self.typed(x, *inner, component, &path) {
                        Ok(Value::Absent) => {}
                        // A list from `@Each` among the children: its elements are children, too.
                        Ok(Value::List(v)) if matches!(inner, Type::Node(_)) => out.extend(v),
                        Ok(v) => out.push(v),
                        Err(Mismatch) => self.problem("type-mismatch", component, &path),
                    }
                }
                Ok(Value::List(out))
            }
            _ => {
                let stated = matches!(e, Expr::Lit(_) | Expr::List(_) | Expr::Obj(_) | Expr::Component(..));
                let v = self.eval(e);
                fit(v, ty, stated)
            }
        }
    }

    /// `Action([…])`: the actions of its list in one plan.
    fn plan(&mut self, args: &[Expr]) -> Value {
        let mut steps = Vec::new();
        let items = match args.first() {
            Some(Expr::List(items)) => items.as_slice(),
            _ => args,
        };
        for x in items {
            if let Value::Action(s) = self.eval(x) {
                steps.extend(s);
            }
        }
        Value::Action(steps)
    }

    fn call(&mut self, name: &str, args: &[Expr]) -> Value {
        if name == "Action" {
            return self.plan(args);
        }
        if name == "Each" {
            return self.each(args);
        }
        if BUILTINS.contains(&name) {
            let args: Vec<Value> = args.iter().take(4).map(|a| self.plain(a)).collect();
            let cost = args.iter().map(|a| a.size(self.budget + 1)).sum();
            return if self.charge(cost) { builtin(name, &args) } else { Value::Null };
        }
        if ACTIONS.contains(&name) {
            return if self.defaults { Value::Null } else { self.action(name, args) };
        }
        let lib = self.lib;
        if let Some(f) = lib.functions.iter().find(|f| f.name == name) {
            if self.defaults {
                return Value::Null;
            }
            let Some(v) = self.arguments(name, f.params, args, false) else { return Value::Null };
            let missing = f.params.iter().zip(&v).any(|(p, v)| p.required && v.is_nothing());
            return if missing { Value::Null } else { (f.run)(&v) };
        }
        if let Some(a) = lib.actions.iter().find(|a| a.name == name) {
            if self.defaults {
                return Value::Null;
            }
            let Some(v) = self.arguments(name, a.params, args, false) else { return Value::Action(vec![]) };
            let missing = a.params.iter().zip(&v).any(|(p, v)| p.required && v.is_nothing());
            return Value::Action(if missing { vec![] } else { vec![Step::Custom { name: a.name, args: v }] });
        }
        self.problem("unknown-function", name, "");
        Value::Null
    }

    fn action(&mut self, name: &str, args: &[Expr]) -> Value {
        let target = |e: Option<&Expr>| match e {
            Some(Expr::State(n)) => Some(n.clone()),
            _ => None,
        };
        let step = match name {
            "Set" => match target(args.first()) {
                Some(target) => {
                    let env = self.env.clone();
                    if !self.charge(env.iter().map(|(_, v)| v.size(BUDGET)).sum()) {
                        return Value::Null;
                    }
                    Some(Step::Set { target, value: args.get(1).cloned().unwrap_or(Expr::Lit(Value::Null)), env })
                }
                None => None,
            },
            "Reset" => Some(Step::Reset(args.iter().filter_map(|a| target(Some(a))).collect())),
            "Run" => match args.first() {
                Some(Expr::Ref(n) | Expr::State(n)) => Some(Step::Run(n.clone())),
                _ => None,
            },
            "ToAssistant" => {
                let message = args.first().map(|a| self.plain(a).as_text()).unwrap_or_default();
                let context = args.get(1).map(|a| self.plain(a)).filter(|v| !v.is_nothing());
                Some(Step::ToAssistant { message, context })
            }
            _ => args.first().map(|a| Step::OpenUrl(self.plain(a).as_text())),
        };
        Value::Action(step.into_iter().collect())
    }

    fn each(&mut self, args: &[Expr]) -> Value {
        let Some(Value::List(items)) = args.first().map(|a| self.eval(a)) else { return Value::List(vec![]) };
        let var = args.get(1).map(|a| self.eval(a).as_text()).unwrap_or_default();
        let Some(template) = args.get(2) else { return Value::List(vec![]) };
        let mut out = Vec::new();
        for x in items {
            if self.budget == 0 {
                break;
            }
            self.env.push((var.clone(), x));
            let v = self.eval(template);
            self.env.pop();
            if v != Value::Absent {
                out.push(v);
            }
        }
        Value::List(out)
    }
}

/// Check a value against a type. `stated`: written in the program, so a wrong one is a mistake;
/// a computed one is converted or left out.
fn fit(v: Value, ty: Type, stated: bool) -> Result<Value, Mismatch> {
    if v.is_nothing() {
        return Ok(v);
    }
    let wrong = || if stated { Err(Mismatch) } else { Ok(Value::Null) };
    let scalar = matches!(v, Value::Str(_) | Value::Num(_) | Value::Bool(_));
    match ty {
        Type::Any => Ok(v),
        Type::Str | Type::Text => match v {
            Value::Str(_) => Ok(v),
            Value::Num(_) if ty == Type::Text => Ok(Value::Str(v.as_text())),
            v if scalar && !stated => Ok(Value::Str(v.as_text())),
            _ => wrong(),
        },
        Type::Num => match &v {
            Value::Num(_) => Ok(v),
            Value::Str(s) if !stated && !s.trim().is_empty() => Ok(parse_number(s).map_or(Value::Null, Value::Num)),
            _ => wrong(),
        },
        Type::Bool => match v {
            Value::Bool(_) => Ok(v),
            v if scalar && !stated => Ok(Value::Bool(v.truthy())),
            _ => wrong(),
        },
        Type::Enum(options) => match &v {
            Value::Str(s) if options.contains(&s.as_str()) => Ok(v),
            _ => wrong(),
        },
        Type::Obj => {
            if matches!(v, Value::Obj(_)) {
                Ok(v)
            } else {
                wrong()
            }
        }
        Type::List(inner) => match v {
            Value::List(items) => Ok(Value::List(
                items
                    .into_iter()
                    .filter_map(|x| match x {
                        Value::Null => Some(Value::Null),
                        x => fit(x, *inner, false).ok(),
                    })
                    .collect(),
            )),
            _ => wrong(),
        },
        Type::Node(_) => match v {
            Value::Node(_) => Ok(v),
            // Computed: a list from `@Each`, or a scalar shown as text (section 3.2).
            Value::List(items) if !stated => {
                Ok(Value::List(items.into_iter().filter(|x| matches!(x, Value::Node(_) | Value::Str(_) | Value::Num(_))).collect()))
            }
            v if scalar && !stated => Ok(v),
            _ => wrong(),
        },
        // A plain list of actions is data and stays what it is (section 6.3); it does nothing.
        Type::Action => {
            if matches!(v, Value::Action(_) | Value::List(_)) {
                Ok(v)
            } else {
                wrong()
            }
        }
    }
}

fn builtin(name: &str, args: &[Value]) -> Value {
    let null = Value::Null;
    let first = args.first().unwrap_or(&null);
    let arg = |i: usize| args.get(i).unwrap_or(&null);
    let list: Option<&[Value]> = match first {
        Value::List(v) => Some(v),
        _ => None,
    };
    let items = list.unwrap_or(&[]);
    let sum = || items.iter().map(Value::number).sum::<f64>();
    match name {
        "Count" => Value::Num(items.len() as f64),
        "First" => items.first().cloned().unwrap_or_default(),
        "Last" => items.last().cloned().unwrap_or_default(),
        "Sum" => Value::num(sum()),
        "Avg" => Value::num(if items.is_empty() { 0.0 } else { sum() / items.len() as f64 }),
        "Min" => Value::num(items.iter().map(Value::number).reduce(f64::min).unwrap_or(0.0)),
        "Max" => Value::num(items.iter().map(Value::number).reduce(f64::max).unwrap_or(0.0)),
        "Filter" => {
            let (field, op) = (arg(1).as_text(), arg(2).as_text());
            Value::List(items.iter().filter(|x| keeps(&x.path(&field), &op, arg(3))).cloned().collect())
        }
        "Sort" => match list {
            Some(v) => sorted(v, &arg(1).as_text(), arg(2) == &Value::Str("desc".into())),
            None => first.clone(),
        },
        "Round" => {
            let f = 10f64.powi(arg(1).number().clamp(-15.0, 15.0) as i32);
            // Half rounds up, as `Math.round`.
            each_number(first, &|n| if (n * f).is_finite() { (n * f + 0.5).floor() / f } else { n })
        }
        "Abs" => each_number(first, &f64::abs),
        "Floor" => each_number(first, &f64::floor),
        "Ceil" => each_number(first, &f64::ceil),
        _ => Value::Null,
    }
}

fn each_number(v: &Value, f: &dyn Fn(f64) -> f64) -> Value {
    match v {
        Value::List(items) => Value::List(items.iter().map(|x| each_number(x, f)).collect()),
        v => Value::num(f(v.number())),
    }
}

fn keeps(x: &Value, op: &str, y: &Value) -> bool {
    match op {
        "" | "==" => loosely_equal(x, y),
        "!=" => !loosely_equal(x, y),
        ">" => x.number() > y.number(),
        "<" => x.number() < y.number(),
        ">=" => x.number() >= y.number(),
        "<=" => x.number() <= y.number(),
        "contains" => x.as_text().contains(&y.as_text()),
        _ => false,
    }
}

fn sorted(items: &[Value], field: &str, desc: bool) -> Value {
    let numeric = |v: &Value| match v {
        Value::Num(n) => Some(*n),
        Value::Str(s) if !s.trim().is_empty() => parse_number(s),
        _ => None,
    };
    let mut keyed: Vec<_> = items
        .iter()
        .map(|x| {
            let k = x.path(field);
            (numeric(&k), collation_key(&k.as_text()), x)
        })
        .collect();
    // Empty, numbers, texts: ECMAScript compares each pair on its own, which is no order for a
    // mix, and sorting by something that is no order may panic.
    let rank = |k: &(Option<f64>, (Vec<_>, _, _), &Value)| if k.0.is_some() { 1 } else { u8::from(!k.1.0.is_empty()) * 2 };
    keyed.sort_by(|a, b| {
        let o = match (a.0, b.0) {
            (Some(x), Some(y)) => x.total_cmp(&y),
            _ => rank(a).cmp(&rank(b)).then_with(|| a.1.cmp(&b.1)),
        };
        if desc { o.reverse() } else { o }
    });
    Value::List(keyed.into_iter().map(|(_, _, x)| x.clone()).collect())
}
