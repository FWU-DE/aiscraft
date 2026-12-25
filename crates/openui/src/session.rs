//! One program on screen: parsed text, state, form fields, and what a click does (language.md,
//! sections 5 and 6). Nothing here acts on its own: a click returns [`Event`]s, and the app
//! decides what becomes of them.

use std::collections::BTreeSet;

use crate::eval::{Evaluation, State, defaults, evaluate, evaluate_expr};
use crate::library::Library;
use crate::parse::{Parsed, parse};
use crate::value::{MAX_VALUE_DEPTH, Node, Step, Value};

/// A field's value as it stands, for the message a click sends.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldValue {
    pub name: String,
    /// What the person reads beside the field; the name when there is none.
    pub label: String,
    pub value: Value,
    /// The value as the person sees it: labels of picked options, not their values.
    pub text: String,
}

/// What an action asks the app to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    ToAssistant { message: String, context: Option<Value>, form: Option<String>, fields: Vec<FieldValue>, state: State },
    OpenUrl(String),
    Custom { name: &'static str, args: Vec<Value> },
}

#[derive(Debug, Clone)]
pub struct Session {
    lib: &'static Library,
    source: String,
    complete: bool,
    parsed: Parsed,
    state: State,
    defaults: State,
    /// Variables a person or an action changed: a new parse keeps them.
    touched: BTreeSet<String>,
    /// (form, field, value) of fields that are not bound to a variable.
    fields: Vec<(Option<String>, String, Value)>,
    /// Forms that were sent with a mistake: their fields show what is wrong.
    checked: BTreeSet<String>,
    tree: Evaluation,
}

impl Session {
    pub fn new(lib: &'static Library, source: &str, complete: bool) -> Self {
        let mut s = Self {
            lib,
            source: String::new(),
            complete,
            parsed: Parsed::default(),
            state: State::new(),
            defaults: State::new(),
            touched: BTreeSet::new(),
            fields: Vec::new(),
            checked: BTreeSet::new(),
            tree: Evaluation::default(),
        };
        s.read(source, complete);
        s
    }

    /// The text so far; does nothing when it is the same.
    pub fn update(&mut self, source: &str, complete: bool) {
        if self.source != source || self.complete != complete {
            self.read(source, complete);
        }
    }

    fn read(&mut self, source: &str, complete: bool) {
        self.source = source.to_string();
        self.complete = complete;
        self.parsed = parse(&crate::source::extract(source), complete);
        self.defaults = defaults(self.lib, &self.parsed);
        // What a half-written name left behind goes; what someone changed stays.
        self.state.retain(|k, _| self.touched.contains(k));
        for (k, v) in &self.defaults {
            if !self.touched.contains(k) {
                self.state.insert(k.clone(), v.clone());
            }
        }
        self.evaluate();
    }

    fn evaluate(&mut self) {
        self.tree = evaluate(self.lib, &self.parsed, &self.state, self.complete);
    }

    pub fn tree(&self) -> &Evaluation {
        &self.tree
    }

    pub fn parsed(&self) -> &Parsed {
        &self.parsed
    }

    pub fn state(&self) -> &State {
        &self.state
    }

    /// Whether the person was told what is wrong in this form.
    pub fn is_checked(&self, form: Option<&str>) -> bool {
        self.checked.contains(form.unwrap_or(""))
    }

    /// Write a variable. Values nested too deep are not kept.
    pub fn set(&mut self, name: &str, value: Value) {
        self.assign(name, value);
        self.evaluate();
    }

    fn assign(&mut self, name: &str, value: Value) {
        if matches!(value, Value::Node(_) | Value::Action(_) | Value::Absent) || !value.within_depth(MAX_VALUE_DEPTH) {
            return;
        }
        self.touched.insert(name.to_string());
        self.state.insert(name.to_string(), value);
    }

    /// A field's value: of the variable it is bound to, what was entered, or what the program
    /// gives it.
    pub fn field(&self, form: Option<&str>, node: &Node) -> Value {
        let name = node.text("name");
        let value = match node.prop("value") {
            Value::Binding(var) => self.state.get(var).cloned().unwrap_or_default(),
            given => self.fields.iter().find(|(f, n, _)| f.as_deref() == form && *n == name).map_or_else(|| given.clone(), |(_, _, v)| v.clone()),
        };
        // A slider always stands somewhere.
        if node.kind == "Slider" && value.is_nothing() { node.prop("min").clone() } else { value }
    }

    pub fn set_field(&mut self, form: Option<&str>, node: &Node, value: Value) {
        if let Value::Binding(var) = node.prop("value") {
            let var = var.clone();
            self.set(&var, value);
            return;
        }
        let name = node.text("name");
        match self.fields.iter_mut().find(|(f, n, _)| f.as_deref() == form && *n == name) {
            Some(x) => x.2 = value,
            None => self.fields.push((form.map(str::to_string), name, value)),
        }
    }

    /// The fields of `form`, or those outside any form.
    pub fn fields(&self, form: Option<&str>) -> Vec<(FieldValue, Value)> {
        let mut out = Vec::new();
        if let Some(root) = &self.tree.root {
            self.collect(root, None, form, None, &mut out);
        }
        out
    }

    fn collect(&self, n: &Node, inside: Option<&str>, form: Option<&str>, label: Option<&str>, out: &mut Vec<(FieldValue, Value)>) {
        let own = n.text("name");
        if n.kind == "Form" {
            for (_, v) in &n.props {
                self.collect_value(v, Some(&own), form, None, out);
            }
            return;
        }
        if crate::chat::INPUTS.contains(&n.kind) {
            if inside == form && !out.iter().any(|(f, _)| f.name == own) {
                let label = label.map(str::to_string).filter(|l| !l.trim().is_empty()).unwrap_or_else(|| own.clone());
                let value = self.field(inside, n);
                let text = crate::chat::field_text(n, &value);
                out.push((FieldValue { name: own, label, value, text }, n.prop("rules").clone()));
            }
            return;
        }
        let label = if n.kind == "FormControl" { Some(n.text("label")) } else { None };
        for (_, v) in &n.props {
            self.collect_value(v, inside, form, label.as_deref(), out);
        }
    }

    fn collect_value(&self, v: &Value, inside: Option<&str>, form: Option<&str>, label: Option<&str>, out: &mut Vec<(FieldValue, Value)>) {
        match v {
            Value::Node(n) => self.collect(n, inside, form, label, out),
            Value::List(items) => items.iter().for_each(|x| self.collect_value(x, inside, form, label, out)),
            _ => {}
        }
    }

    /// Run the actions of a click in `form`, in order. A message to the assistant from a form with
    /// a mistake is not sent: the plan stops there and the form shows what is wrong.
    pub fn run(&mut self, steps: &[Step], form: Option<&str>) -> Vec<Event> {
        let mut events = Vec::new();
        for step in steps.iter().take(50) {
            match step {
                Step::Set { target, value, env } => {
                    let v = evaluate_expr(self.lib, &self.parsed, &self.state, env, value);
                    self.assign(target, if v == Value::Absent { Value::Null } else { v });
                }
                Step::Reset(names) => {
                    for n in names {
                        self.touched.remove(n);
                        self.state.insert(n.clone(), self.defaults.get(n).cloned().unwrap_or_default());
                    }
                }
                // No tools: a mutation fails, which stops the plan; a query is not fetched again.
                Step::Run(name) => {
                    let mutation = |s: &crate::parse::Statement| s.name == *name && matches!(&s.expr, crate::parse::Expr::Component(k, _) if k == "Mutation");
                    if self.parsed.statements.iter().any(mutation) {
                        break;
                    }
                }
                Step::ToAssistant { message, context } => {
                    self.evaluate();
                    let fields = self.fields(form);
                    let key = form.unwrap_or("").to_string();
                    if fields.iter().any(|(f, rules)| crate::rules::check(rules, &f.value).is_some()) {
                        self.checked.insert(key);
                        break;
                    }
                    self.checked.remove(&key);
                    events.push(Event::ToAssistant {
                        message: message.clone(),
                        context: context.clone(),
                        form: form.map(str::to_string),
                        fields: fields.into_iter().map(|(f, _)| f).collect(),
                        state: if form.is_none() { self.state.clone() } else { State::new() },
                    });
                }
                Step::OpenUrl(url) => events.push(Event::OpenUrl(url.clone())),
                Step::Custom { name, args } => events.push(Event::Custom { name, args: args.clone() }),
            }
        }
        self.evaluate();
        events
    }
}
