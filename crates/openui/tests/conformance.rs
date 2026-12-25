//! OpenUI's conformance cases, spec 1.0 (`fixtures/`, MIT, from
//! <https://github.com/thesysdev/openui/tree/main/spec/fixtures> at 10e7c70), without the editing
//! ones: AIS.ChatCraft has no edit mode.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use std::path::Path;

use aiscraft_openui::eval::{evaluate, evaluate_expr, references};
use aiscraft_openui::library::{Component, CustomAction, Function, Library, Type, bind, opt, req};
use aiscraft_openui::{Event, Node, Session, Step, Value};
use serde_json::{Map, Value as Json, json};

const ANY: Type = Type::Node("any");
const CHILDREN: Type = Type::List(&ANY);

/// `fixtures/1.0/library.json`.
static LIB: Library = Library {
    root: "Stack",
    components: &[
        Component { name: "Stack", props: &[req("children", CHILDREN), opt("direction", Type::Enum(&["row", "column"]))], note: "" },
        Component { name: "Card", props: &[req("title", Type::Str), opt("children", CHILDREN)], note: "" },
        Component { name: "Text", props: &[req("text", Type::Str), opt("variant", Type::Enum(&["body", "heading"]))], note: "" },
        Component { name: "Tag", props: &[req("text", Type::Str), opt("color", Type::Enum(&["gray", "green", "red"]))], note: "" },
        Component { name: "Metric", props: &[req("label", Type::Str), req("value", Type::Num)], note: "" },
        Component {
            name: "Button",
            props: &[req("label", Type::Str), opt("action", Type::Action), opt("variant", Type::Enum(&["primary", "secondary"])), opt("share", Type::Action)],
            note: "",
        },
        Component { name: "Form", props: &[req("name", Type::Str), req("children", CHILDREN)], note: "" },
        Component {
            name: "Input",
            props: &[req("name", Type::Str), opt("placeholder", Type::Str), bind("value", Type::Str), opt("rules", Type::Obj)],
            note: "",
        },
        Component { name: "Select", props: &[req("name", Type::Str), req("items", CHILDREN), bind("value", Type::Str)], note: "" },
        Component { name: "SelectItem", props: &[req("value", Type::Str), req("label", Type::Str)], note: "" },
        Component { name: "Table", props: &[req("columns", CHILDREN)], note: "" },
        Component { name: "Col", props: &[req("label", Type::Str), opt("data", Type::List(&Type::Any))], note: "" },
    ],
    functions: &[Function { name: "Upper", params: &[req("text", Type::Str)], run: |v| Value::Str(v[0].as_text().to_uppercase()), note: "" }],
    actions: &[CustomAction { name: "CopyToClipboard", params: &[req("text", Type::Str)], note: "" }],
};

/// Cases that need tools, which AIS.ChatCraft does not give a program: only the clicks are left out.
const NEED_TOOLS: [&str; 2] = ["006-query-rerun-on-state", "007-mutation-run"];

fn json_of(s: &Session, v: &Value) -> Json {
    match v {
        Value::Null | Value::Absent => Json::Null,
        Value::Bool(b) => json!(b),
        Value::Num(n) if n.fract() == 0.0 => json!(*n as i64),
        Value::Num(n) => json!(n),
        Value::Str(s) => json!(s),
        Value::List(v) => v.iter().map(|x| json_of(s, x)).collect(),
        Value::Obj(o) => Json::Object(o.iter().map(|(k, v)| (k.clone(), json_of(s, v))).collect()),
        Value::Node(n) => node_json(s, n),
        Value::Binding(n) => json!({"$binding": n}),
        Value::Action(steps) => json!({"actions": steps.iter().map(|x| step_json(s, x)).collect::<Vec<_>>()}),
    }
}

fn node_json(s: &Session, n: &Node) -> Json {
    let props: Map<String, Json> = n.props.iter().map(|(k, v)| (k.to_string(), json_of(s, v))).collect();
    json!({"type": n.kind, "props": props})
}

fn step_json(s: &Session, step: &Step) -> Json {
    let (name, args) = match step {
        Step::Set { target, value, env } => ("Set", vec![json!(target), json_of(s, &evaluate_expr(&LIB, s.parsed(), s.state(), env, value))]),
        Step::Reset(names) => ("Reset", names.iter().map(|n| json!(n)).collect()),
        Step::Run(n) => ("Run", vec![json!(n)]),
        Step::ToAssistant { message, context } => ("ToAssistant", std::iter::once(json!(message)).chain(context.iter().map(|c| json_of(s, c))).collect()),
        Step::OpenUrl(u) => ("OpenUrl", vec![json!(u)]),
        Step::Custom { name, args } => (*name, args.iter().map(|a| json_of(s, a)).collect()),
    };
    json!({"action": name, "args": args})
}

fn sorted(v: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut v: Vec<String> = v.into_iter().collect();
    v.sort();
    v
}

fn strings(v: &Json) -> Vec<String> {
    sorted(v.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()))
}

fn check_program(name: &str, s: &Session, want: &Json) {
    let tree = s.tree();
    assert_eq!(tree.root.as_ref().map_or(Json::Null, |r| node_json(s, r)), want["root"], "{name}: root");
    let wanted = want["errors"].as_array().unwrap();
    let got = sorted(tree.problems.iter().map(|p| p.code.to_string()));
    assert_eq!(got, sorted(wanted.iter().map(|e| e["code"].as_str().unwrap().to_string())), "{name}: errors {:?}", tree.problems);
    for e in wanted.iter().chain(want["errorObjects"].as_array().into_iter().flatten()) {
        let fits = |key: &str, got: &str| e[key].is_null() || e[key] == got;
        let hit = |p: &aiscraft_openui::eval::Problem| {
            fits("code", p.code) && fits("statementId", &p.statement) && fits("component", &p.component) && fits("path", &p.path)
        };
        assert!(tree.problems.iter().any(hit), "{name}: {e} in {:?}", tree.problems);
    }
    let refs = references(&LIB, s.parsed());
    assert_eq!(sorted(refs.unresolved), strings(&want["unresolved"]), "{name}: unresolved");
    assert_eq!(sorted(refs.orphans), strings(&want["orphans"]), "{name}: orphans");
    assert_eq!(json!(s.parsed().incomplete), want["incomplete"], "{name}: incomplete");
    if let Some(state) = want["state"].as_object() {
        let got: Map<String, Json> = s.state().iter().map(|(k, v)| (k.clone(), json_of(s, v))).collect();
        assert_eq!(&got, state, "{name}: state");
    }
}

/// The component written in statement `id`, and the form around it.
fn find(n: &Node, id: &str, form: Option<String>) -> Option<(Node, Option<String>)> {
    if n.statement == id && matches!(n.kind, "Button" | "Input") {
        return Some((n.clone(), form));
    }
    let form = if n.kind == "Form" { Some(n.text("name")) } else { form };
    n.props.iter().flat_map(|(_, v)| if let Value::List(v) = v { v.as_slice() } else { &[] }).find_map(|v| match v {
        Value::Node(c) => find(c, id, form.clone()),
        _ => None,
    })
}

fn event_json(s: &Session, e: &Event) -> Json {
    match e {
        Event::ToAssistant { message, context, form, fields, state } => {
            let mut out = json!({"type": "continue_conversation", "humanFriendlyMessage": message, "params": {}, "formName": form});
            if let Some(c) = context {
                out["params"]["context"] = json_of(s, c);
            }
            let own: Map<String, Json> = fields.iter().map(|f| (f.name.clone(), json!({"value": json_of(s, &f.value), "componentType": "input"}))).collect();
            out["formState"] = match form {
                Some(f) => json!({ f: own }),
                None => Json::Object(state.iter().map(|(k, v)| (k.clone(), json_of(s, v))).chain(own).collect()),
            };
            out
        }
        Event::OpenUrl(url) => json!({"type": "open_url", "humanFriendlyMessage": "", "params": {"url": url}}),
        Event::Custom { name, args } => {
            let params = LIB.actions.iter().find(|a| a.name == *name).unwrap().params;
            let params: Map<String, Json> = params.iter().zip(args).map(|(p, v)| (p.name.to_string(), json_of(s, v))).collect();
            json!({"type": name, "params": params, "humanFriendlyMessage": ""})
        }
    }
}

fn check_interactions(name: &str, mut s: Session, script: &Json) {
    let mut events = Vec::new();
    for i in script["interactions"].as_array().unwrap() {
        let id = i["click"].as_str().or_else(|| i["type"][0].as_str()).unwrap();
        let (node, form) = find(s.tree().root.as_ref().unwrap(), id, None).unwrap_or_else(|| panic!("{name}: {id}"));
        if let Some(text) = i["type"][1].as_str() {
            s.set_field(form.as_deref(), &node, Value::Str(text.into()));
        } else if let Value::Action(steps) = node.prop("action") {
            let new = s.run(steps, form.as_deref());
            events.extend(new.iter().map(|e| event_json(&s, e)));
        }
    }
    let want = script["expected"]["events"].as_array().unwrap();
    assert_eq!(events.len(), want.len(), "{name}: {events:?}");
    for (got, want) in events.iter().zip(want) {
        for (k, v) in want.as_object().unwrap() {
            assert_eq!(&got[k], v, "{name}: {k}");
        }
    }
    for (k, v) in script["expected"]["state"].as_object().into_iter().flatten() {
        assert_eq!(&json_of(&s, &s.state()[k]), v, "{name}: {k}");
    }
}

#[test]
fn the_official_cases_pass() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/1.0");
    let (mut programs, mut scripts, mut rules) = (0, 0, 0);
    for area in std::fs::read_dir(&root).unwrap().flatten().filter(|d| d.path().is_dir()) {
        for case in std::fs::read_dir(area.path()).unwrap().flatten().filter(|d| d.path().is_dir()) {
            let name = case.file_name().to_string_lossy().to_string();
            // A Windows checkout may turn the line ends of a program into CRLF.
            let read = |f: &str| std::fs::read_to_string(case.path().join(f)).ok().map(|t| t.replace("\r\n", "\n"));
            let json = |f: &str| read(f).map(|t| serde_json::from_str::<Json>(&t).unwrap());
            if let Some(v) = json("validation.json") {
                for c in v["cases"].as_array().unwrap() {
                    let broken = aiscraft_openui::rules::check(&value_of(&c["rules"]), &value_of(&c["value"]));
                    assert_eq!(broken.is_none(), c["valid"] == json!(true), "{name}: {c}");
                    rules += 1;
                }
                continue;
            }
            let want = json("expected.json").unwrap();
            let chunks: Vec<String> = match json("chunks.json") {
                Some(c) => c.as_array().unwrap().iter().map(|x| x.as_str().unwrap().to_string()).collect(),
                None => vec![read("input.oui").unwrap()],
            };
            let whole = chunks.concat();
            let batch = Session::new(&LIB, &whole, true);
            check_program(&name, &batch, &want);
            // Every prefix is a program without a problem to report, and the end is the same.
            let mut live = Session::new(&LIB, "", false);
            let mut sent = String::new();
            for c in whole.chars() {
                sent.push(c);
                live.update(&sent, false);
                assert!(live.tree().problems.is_empty(), "{name}");
            }
            live.update(&sent, true);
            check_program(&name, &live, &want);
            programs += 1;
            if let Some(script) = json("interactions.json").filter(|_| !NEED_TOOLS.contains(&name.as_str())) {
                check_interactions(&name, batch, &script);
                scripts += 1;
            }
        }
    }
    assert!(programs >= 45 && scripts >= 9 && rules >= 19, "{programs} {scripts} {rules}");
}

fn value_of(j: &Json) -> Value {
    match j {
        Json::Null => Value::Null,
        Json::Bool(b) => Value::Bool(*b),
        Json::Number(n) => Value::Num(n.as_f64().unwrap()),
        Json::String(s) => Value::Str(s.clone()),
        Json::Array(v) => Value::List(v.iter().map(value_of).collect()),
        Json::Object(o) => Value::Obj(o.iter().map(|(k, v)| (k.clone(), value_of(v))).collect()),
    }
}

/// Programs made to exhaust memory, the stack or time end quickly and are marked as cut.
#[test]
fn hostile_programs_stay_small() {
    let doubling: String = (0..60).map(|i| format!("a{i} = [a{0}, a{0}]\n", i + 1)).collect();
    let text: String = (0..60).map(|i| format!("a{i} = a{0} + a{0}\n", i + 1)).collect();
    let nested = (0..30).fold("x0".to_string(), |t, i| format!("@Each([x{i} + x{i}], \"x{}\", {t})", i + 1));
    let programs = [
        format!("root = Stack([Table([Col(\"x\", a0)])])\n{doubling}a60 = 1"),
        format!("root = Stack([Text(a0)])\n{text}a60 = \"abc\""),
        format!("root = Stack([Text(\"x\" + {nested})])"),
        format!("root = {}", "Stack([".repeat(20_000)),
        format!("root = Stack([Text({}1)])", "!".repeat(50_000)),
        format!("root = Stack([Text({}1)])", "1 + ".repeat(20_000)),
        format!("root = Stack([Text(\"\" + a0)])\n{}", (0..900).map(|i| format!("a{i} = a{}\n", i + 1)).collect::<String>()),
        (0..30_000).map(|i| format!("a{i} = 1\n")).collect(),
        "root = root".into(),
        "$a = [$a, $a]\nroot = Stack([Text($a.length)])".into(),
        "root = Stack([@Each(@Each(@Each([1,2,3], \"a\", [1,2,3]), \"b\", b), \"c\", Text(c))])".into(),
        "\u{0}\"\\u12\\ud800\\udc00\\uzzzz".into(),
        "root = Stack([Text(\"\\u00e4\\ud83d\\ude00\\ud83d\")]) \u{1f600}".into(),
        "a = b[\nb = {:::}\nroot = -[!".into(),
        "root = Stack([Text(@Round(1, 999999) + @Sort([1, \"b\", null, \"10\", [], {}, true], \"\"))])".into(),
    ];
    let start = std::time::Instant::now();
    // The main thread has 1 MB on Windows.
    let run = move || {
        for p in &programs {
            let mut s = Session::new(&LIB, p, true);
            let _ = references(&LIB, s.parsed());
            s.set("$a", Value::Num(1.0));
            let _ = evaluate(&LIB, s.parsed(), s.state(), false);
        }
    };
    std::thread::Builder::new().stack_size(1 << 20).spawn(run).unwrap().join().unwrap();
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}

/// A value an action keeps doubling does not grow without end.
#[test]
fn state_does_not_grow_without_end() {
    let mut s =
        Session::new(&LIB, "$a = \"xxxxxxxxxxxxxxxx\"\n$l = [1]\nroot = Stack([b])\nb = Button(\"x\", Action([@Set($a, $a + $a), @Set($l, [$l])]))", true);
    for _ in 0..200 {
        let (b, _) = find(s.tree().root.as_ref().unwrap(), "b", None).unwrap();
        let Value::Action(steps) = b.prop("action").clone() else { panic!("an action") };
        s.run(&steps, None);
    }
    assert!(s.state()["$a"].as_text().len() <= aiscraft_openui::value::MAX_TEXT);
    assert!(s.state()["$l"].within_depth(24));
}
