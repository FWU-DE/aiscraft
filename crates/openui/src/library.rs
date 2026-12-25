//! What a program may use: the components with their props in positional order, custom functions
//! and custom actions (prompt.md, section 2). The signatures the model learns come from here, so
//! the prompt and the check of its answers cannot drift apart.

use crate::value::Value;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Type {
    Str,
    /// A text or a number, shown as text.
    Text,
    Num,
    Bool,
    Any,
    Enum(&'static [&'static str]),
    List(&'static Type),
    Obj,
    /// A component; the names are for the signature only (section 8.4: any component is taken).
    Node(&'static str),
    Action,
}

#[derive(Debug, Clone, Copy)]
pub struct Prop {
    pub name: &'static str,
    pub ty: Type,
    pub required: bool,
    /// A `$variable` here is bound both ways.
    pub bindable: bool,
}

pub const fn req(name: &'static str, ty: Type) -> Prop {
    Prop { name, ty, required: true, bindable: false }
}

pub const fn opt(name: &'static str, ty: Type) -> Prop {
    Prop { name, ty, required: false, bindable: false }
}

pub const fn bind(name: &'static str, ty: Type) -> Prop {
    Prop { name, ty, required: false, bindable: true }
}

#[derive(Debug, Clone, Copy)]
pub struct Component {
    pub name: &'static str,
    pub props: &'static [Prop],
    /// For the model; may be empty.
    pub note: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct Function {
    pub name: &'static str,
    pub params: &'static [Prop],
    pub run: fn(&[Value]) -> Value,
    pub note: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct CustomAction {
    pub name: &'static str,
    pub params: &'static [Prop],
    pub note: &'static str,
}

#[derive(Debug, Clone, Copy)]
pub struct Library {
    pub root: &'static str,
    pub components: &'static [Component],
    pub functions: &'static [Function],
    pub actions: &'static [CustomAction],
}

impl Type {
    fn signature(self) -> String {
        match self {
            Type::Str => "string".into(),
            Type::Text => "string | number".into(),
            Type::Num => "number".into(),
            Type::Bool => "boolean".into(),
            Type::Any => "any".into(),
            Type::Enum(v) => v.iter().map(|x| format!("\"{x}\"")).collect::<Vec<_>>().join(" | "),
            Type::List(t) => {
                let t = t.signature();
                if t.contains(" | ") { format!("({t})[]") } else { format!("{t}[]") }
            }
            Type::Obj => "{}".into(),
            Type::Node(name) => name.into(),
            Type::Action => "ActionExpression".into(),
        }
    }
}

/// `Name(prop: type, prop?: type)`, as OpenUI prints it.
pub fn signature(name: &str, props: &[Prop]) -> String {
    let args: Vec<String> = props
        .iter()
        .map(|p| {
            let ty = p.ty.signature();
            let ty = if p.bindable { format!("$binding<{ty}>") } else { ty };
            format!("{}{}: {ty}", p.name, if p.required { "" } else { "?" })
        })
        .collect();
    format!("{name}({})", args.join(", "))
}
