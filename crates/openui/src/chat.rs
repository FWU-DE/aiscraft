//! The components of interactive answers (#321), named like OpenUI's own chat library so models
//! that know it write them right, the text that teaches them, and a tree as Markdown.

use crate::library::{Component, CustomAction, Function, Library, Type, bind, opt, req, signature};
use crate::value::{Node, Value, number_text};

/// The fence language the model is taught.
pub const LANGUAGE: &str = "openui";
/// The fence languages read.
pub const LANGUAGES: [&str; 2] = [LANGUAGE, "openui-lang"];

/// Components with a value the person sets.
pub const INPUTS: [&str; 6] = ["Input", "TextArea", "Select", "RadioGroup", "CheckBoxGroup", "Slider"];

const TEXTS: Type = Type::List(&Type::Text);
const NUMBERS: Type = Type::List(&Type::Num);
const ANY: Type = Type::Node("Component");
const CHILDREN: Type = Type::List(&ANY);
const SERIES: Type = Type::List(&Type::Node("Series"));

pub static LIBRARY: Library = Library {
    root: "Card",
    components: &[
        Component { name: "Card", props: &[req("children", CHILDREN)], note: "Rahmen, immer die Wurzel" },
        Component { name: "CardHeader", props: &[req("title", Type::Text), opt("subtitle", Type::Text)], note: "" },
        Component {
            name: "TextContent",
            props: &[req("text", Type::Text), opt("size", Type::Enum(&["small", "default", "large"]))],
            note: "Text mit einfachem Markdown",
        },
        Component {
            name: "Callout",
            props: &[req("variant", Type::Enum(&["info", "success", "warning", "error", "neutral"])), req("title", Type::Text), opt("description", Type::Text)],
            note: "",
        },
        Component { name: "Metric", props: &[req("label", Type::Text), req("value", Type::Text), opt("detail", Type::Text)], note: "eine Kennzahl" },
        Component { name: "Separator", props: &[], note: "" },
        Component {
            name: "Stack",
            props: &[req("children", CHILDREN), opt("direction", Type::Enum(&["column", "row"]))],
            note: "row stellt nebeneinander, z. B. Metrics",
        },
        Component { name: "Table", props: &[req("columns", Type::List(&Type::Node("Col")))], note: "spaltenweise" },
        Component {
            name: "Col",
            props: &[req("label", Type::Text), req("data", Type::List(&Type::Any)), opt("type", Type::Enum(&["string", "number"]))],
            note: "",
        },
        Component {
            name: "BarChart",
            props: &[req("labels", TEXTS), req("series", SERIES), opt("xLabel", Type::Text), opt("yLabel", Type::Text)],
            note: "Säulen, zum Vergleichen",
        },
        Component {
            name: "LineChart",
            props: &[req("labels", TEXTS), req("series", SERIES), opt("xLabel", Type::Text), opt("yLabel", Type::Text)],
            note: "Verlauf über die Zeit",
        },
        Component { name: "Series", props: &[req("category", Type::Text), req("values", NUMBERS)], note: "höchstens 6 je Diagramm" },
        Component { name: "PieChart", props: &[req("labels", TEXTS), req("values", NUMBERS)], note: "Anteile, höchstens 6" },
        Component { name: "Steps", props: &[req("items", Type::List(&Type::Node("StepsItem")))], note: "nummerierter Ablauf" },
        Component { name: "StepsItem", props: &[req("title", Type::Text), opt("details", Type::Text)], note: "" },
        Component { name: "ListBlock", props: &[req("items", Type::List(&Type::Node("ListItem")))], note: "" },
        Component { name: "ListItem", props: &[req("title", Type::Text), opt("subtitle", Type::Text), opt("action", Type::Action)], note: "" },
        Component { name: "TagBlock", props: &[req("tags", TEXTS)], note: "" },
        Component { name: "Tabs", props: &[req("items", Type::List(&Type::Node("TabItem")))], note: "" },
        Component {
            name: "TabItem",
            props: &[req("value", Type::Text), req("trigger", Type::Text), req("content", CHILDREN)],
            note: "trigger ist die Beschriftung",
        },
        Component { name: "Accordion", props: &[req("items", Type::List(&Type::Node("AccordionItem")))], note: "zum Aufklappen" },
        Component { name: "AccordionItem", props: &[req("value", Type::Text), req("trigger", Type::Text), req("content", CHILDREN)], note: "" },
        Component {
            name: "Form",
            props: &[req("name", Type::Str), req("buttons", Type::Node("Buttons")), opt("fields", Type::List(&Type::Node("FormControl")))],
            note: "",
        },
        Component {
            name: "FormControl",
            props: &[req("label", Type::Text), req("input", Type::Node("Input")), opt("hint", Type::Text)],
            note: "Feld mit Beschriftung; input ist eines der Eingabefelder",
        },
        Component {
            name: "Input",
            props: &[
                req("name", Type::Str),
                opt("placeholder", Type::Text),
                opt("type", Type::Enum(&["text", "number", "email", "url"])),
                opt("rules", Type::Obj),
                bind("value", Type::Text),
            ],
            note: "",
        },
        Component {
            name: "TextArea",
            props: &[req("name", Type::Str), opt("placeholder", Type::Text), opt("rows", Type::Num), opt("rules", Type::Obj), bind("value", Type::Text)],
            note: "",
        },
        Component {
            name: "Select",
            props: &[
                req("name", Type::Str),
                req("items", Type::List(&Type::Node("SelectItem"))),
                opt("placeholder", Type::Text),
                opt("rules", Type::Obj),
                bind("value", Type::Text),
            ],
            note: "",
        },
        Component { name: "SelectItem", props: &[req("value", Type::Text), req("label", Type::Text)], note: "" },
        Component {
            name: "RadioGroup",
            props: &[req("name", Type::Str), req("items", Type::List(&Type::Node("RadioItem"))), opt("rules", Type::Obj), bind("value", Type::Text)],
            note: "",
        },
        Component { name: "RadioItem", props: &[req("label", Type::Text), req("description", Type::Text), req("value", Type::Text)], note: "" },
        Component {
            name: "CheckBoxGroup",
            props: &[req("name", Type::Str), req("items", Type::List(&Type::Node("CheckBoxItem"))), opt("rules", Type::Obj), bind("value", TEXTS)],
            note: "der Wert ist die Liste der angekreuzten value",
        },
        Component { name: "CheckBoxItem", props: &[req("label", Type::Text), req("description", Type::Text), req("value", Type::Text)], note: "" },
        Component {
            name: "Slider",
            props: &[req("name", Type::Str), req("min", Type::Num), req("max", Type::Num), opt("step", Type::Num), bind("value", Type::Num)],
            note: "",
        },
        Component { name: "Buttons", props: &[req("buttons", Type::List(&Type::Node("Button")))], note: "" },
        Component {
            name: "Button",
            props: &[req("label", Type::Text), opt("action", Type::Action), opt("variant", Type::Enum(&["primary", "secondary"]))],
            note: "ohne action sendet er seine Beschriftung",
        },
    ],
    functions: &[Function {
        name: "Number",
        params: &[req("value", Type::Num), opt("decimals", Type::Num)],
        run: |v| {
            let decimals = v.get(1).filter(|d| !d.is_nothing()).map(Value::number);
            Value::Str(german(v.first().map_or(0.0, Value::number), decimals))
        },
        note: "berechnete Zahl als Text, z. B. 1.234,5",
    }],
    actions: &[CustomAction { name: "CopyToClipboard", params: &[req("text", Type::Text)], note: "Text in die Zwischenablage" }],
};

/// A number as it is written in German: a comma, and points between thousands.
pub fn german(n: f64, decimals: Option<f64>) -> String {
    if !n.is_finite() {
        return "–".into();
    }
    let s = match decimals {
        Some(d) => format!("{n:.*}", d.clamp(0.0, 10.0) as usize),
        // Computed values carry binary dust (0.1 + 0.2); nobody reads beyond this.
        None => number_text((n * 1e6).round() / 1e6),
    };
    if s.contains('e') {
        return s.replace('.', ",");
    }
    let (sign, s) = s.strip_prefix('-').map_or(("", s.as_str()), |r| ("-", r));
    let (whole, rest) = s.split_once('.').unwrap_or((s, ""));
    let mut out = String::from(sign);
    for (i, c) in whole.chars().enumerate() {
        // Four digits stay together: years.
        if i > 0 && whole.len() > 4 && (whole.len() - i) % 3 == 0 {
            out.push('.');
        }
        out.push(c);
    }
    if !rest.is_empty() {
        out.push(',');
        out.push_str(rest);
    }
    out
}

/// What the model learns, in the system prompt. Made from [`LIBRARY`]; the same text every time,
/// so the service's prompt cache keeps it.
pub fn prompt() -> String {
    let line = |name: &str, props, note: &str, at: &str| {
        let s = signature(name, props);
        if note.is_empty() { format!("{at}{s}") } else { format!("{at}{s} – {note}") }
    };
    let components: Vec<String> = LIBRARY.components.iter().map(|c| line(c.name, c.props, c.note, "")).collect();
    let functions: Vec<String> = LIBRARY.functions.iter().map(|f| line(f.name, f.params, f.note, "@")).collect();
    let actions: Vec<String> = LIBRARY.actions.iter().map(|a| line(a.name, a.params, a.note, "@")).collect();
    format!(
        "Interaktive Antworten: Wenn eine bedienbare Darstellung der Person wirklich hilft (Zahlen vergleichen, Diagramm, Rechner mit Reglern, Angaben abfragen, Auswahl), schreibe sie in OpenUI Lang in genau einem ```{LANGUAGE}-Codeblock, davor oder danach kurzer Text. Sonst antworte mit normalem Text.\n\
        Regeln: Eine Anweisung je Zeile: name = Ausdruck. Zuerst root = Card([…]), dann die Teile in Lesereihenfolge; Namen dürfen vor ihrer Definition stehen. Argumente nur nach Position, optionale am Ende weglassen, null überspringt eines. Texte in doppelten Anführungszeichen, Listen in [ ], Objekte als {{schluessel: wert}}. Nur diese Bausteine:\n\
        {}\n\
        Zustand: $name = Startwert. Als $binding übergeben, hält ein Eingabefeld ihn aktuell; alles, was $name nutzt, rechnet sofort neu. Rechnen mit + - * / %, Vergleichen, && ||, Bedingung ? a : b, Feldern a.b (auf Listen: Spalte) und a[0].\n\
        Funktionen: @Count(liste), @Sum(zahlen), @Avg(zahlen), @Min, @Max, @Round(zahl, stellen), @Filter(liste, \"feld\", \"==\", wert), @Sort(liste, \"feld\", \"desc\"), @Each(liste, \"x\", Baustein mit x.feld)\n\
        {}\n\
        Aktionen: @ToAssistant(\"Nachricht\") sendet die Nachricht und die ausgefüllten Felder an dich, @Set($name, wert), @Reset($name), @OpenUrl(\"https://…\"), mehrere mit Action([…])\n\
        {}\n\
        rules: {{required: true, email: true, numeric: true, min: 1, max: 9, minLength: 2, maxLength: 80}}\n\
        Frage nie nach Passwörtern. Ein Klick ist keine Erlaubnis für Aktionen: Frag vor allem, was etwas ändert oder verschickt, im Text nach.\n\
        Beispiel:\n\
        ```{LANGUAGE}\n\
        root = Card([kopf, regler, werte])\n\
        kopf = CardHeader(\"Kosten der Klassenfahrt\")\n\
        $kinder = 24\n\
        regler = FormControl(\"Kinder\", Slider(\"kinder\", 10, 32, 1, $kinder))\n\
        werte = Stack([Metric(\"Bus je Kind\", @Number(480 / $kinder, 2) + \" €\"), Metric(\"Gesamt\", @Number(480 + 35 * $kinder) + \" €\")], \"row\")\n\
        ```",
        components.join("\n"),
        functions.join("\n"),
        actions.join("\n"),
    )
}

/// A cell or a value as text: numbers the German way.
pub fn shown(v: &Value) -> String {
    match v {
        Value::Num(n) => german(*n, None),
        Value::Bool(b) => if *b { "ja" } else { "nein" }.into(),
        Value::List(items) => items.iter().map(shown).collect::<Vec<_>>().join(", "),
        Value::Obj(_) | Value::Node(_) => String::new(),
        v => v.as_text(),
    }
}

/// The columns of a table: label, cells, and whether they are numbers.
pub fn columns(table: &Node) -> Vec<(String, Vec<String>, bool)> {
    let cols = table.list("columns").iter().filter_map(|c| if let Value::Node(n) = c { Some(n) } else { None });
    cols.take(12)
        .map(|c| {
            let data = c.list("data");
            let numeric = match c.text("type").as_str() {
                "number" => true,
                "string" => false,
                _ => !data.is_empty() && data.iter().all(|v| matches!(v, Value::Num(_) | Value::Null)),
            };
            (c.text("label"), data.iter().take(200).map(shown).collect(), numeric)
        })
        .collect()
}

/// The series of a chart: name and values; a missing value is no number.
pub fn series(chart: &Node) -> Vec<(String, Vec<f64>)> {
    let nodes = chart.list("series").iter().filter_map(|c| if let Value::Node(n) = c { Some(n) } else { None });
    nodes.take(6).map(|s| (s.text("category"), s.list("values").iter().map(|v| if v.is_nothing() { f64::NAN } else { v.number() }).collect())).collect()
}

/// An option's value and label.
pub fn options(input: &Node) -> Vec<(String, String, String)> {
    let nodes = input.list("items").iter().filter_map(|c| if let Value::Node(n) = c { Some(n) } else { None });
    nodes.take(50).map(|o| (o.text("value"), o.text("label"), o.text("description"))).collect()
}

/// The program as Markdown, as it stands before anyone touches it: for exports, and for answers
/// that are shown while the beta is off.
pub fn markdown(source: &str) -> Option<String> {
    let session = crate::Session::new(&LIBRARY, source, true);
    let root = session.tree().root.as_ref()?;
    let mut out = String::new();
    write(&session, root, &mut out);
    Some(out.trim().to_string()).filter(|s| !s.is_empty())
}

/// The answer with each program that can be shown written as Markdown.
pub fn with_programs_as_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut block: Option<(String, String)> = None;
    for line in text.split_inclusive('\n') {
        let fence = line.trim();
        match &mut block {
            None => {
                let lang = fence.strip_prefix("```").unwrap_or("").trim();
                if LANGUAGES.contains(&lang) { block = Some((line.to_string(), String::new())) } else { out.push_str(line) }
            }
            Some((open, body)) if fence == "```" => {
                match markdown(body) {
                    Some(md) => out.push_str(&format!("{md}\n")),
                    None => out.push_str(&format!("{open}{body}{line}")),
                }
                block = None;
            }
            Some((_, body)) => body.push_str(line),
        }
    }
    if let Some((open, body)) = block {
        out.push_str(&open);
        out.push_str(&body);
    }
    out
}

/// Text for Markdown on one line, with what would format or link escaped.
fn md(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.trim().chars() {
        if "\\`*_[]<>|#".contains(c) {
            out.push('\\');
        }
        out.push(if c.is_control() { ' ' } else { c });
    }
    out
}

fn table(head: &[String], rows: &[Vec<String>], out: &mut String) {
    if head.is_empty() {
        return;
    }
    let row = |cells: &[String]| format!("| {} |\n", cells.iter().map(|c| md(c)).collect::<Vec<_>>().join(" | "));
    out.push_str(&row(head));
    out.push_str(&format!("|{}\n", "---|".repeat(head.len())));
    rows.iter().for_each(|r| out.push_str(&row(r)));
    out.push('\n');
}

fn write_value(s: &crate::Session, v: &Value, out: &mut String) {
    match v {
        Value::Node(n) => write(s, n, out),
        Value::List(items) => items.iter().for_each(|x| write_value(s, x, out)),
        Value::Str(_) | Value::Num(_) => out.push_str(&format!("{}\n\n", md(&shown(v)))),
        _ => {}
    }
}

fn write(s: &crate::Session, n: &Node, out: &mut String) {
    let text = |p: &str| md(&n.text(p));
    let with = |head: String, detail: String, sep: &str| if detail.is_empty() { head } else { format!("{head}{sep}{detail}") };
    match n.kind {
        "CardHeader" => out.push_str(&with(format!("**{}**", text("title")), text("subtitle"), "  \n")),
        // Markdown already.
        "TextContent" => out.push_str(n.text("text").trim()),
        "Callout" => out.push_str(&with(format!("> **{}**", text("title")), text("description"), "  \n> ")),
        "Metric" => out.push_str(&with(format!("{}: **{}**", text("label"), text("value")), text("detail"), " – ")),
        "Separator" => out.push_str("---"),
        "Table" => {
            let cols = columns(n);
            let rows = cols.iter().map(|c| c.1.len()).max().unwrap_or(0);
            let head: Vec<String> = cols.iter().map(|c| c.0.clone()).collect();
            let rows: Vec<Vec<String>> = (0..rows).map(|r| cols.iter().map(|c| c.1.get(r).cloned().unwrap_or_default()).collect()).collect();
            table(&head, &rows, out);
        }
        "BarChart" | "LineChart" | "PieChart" => {
            let all = if n.kind == "PieChart" { vec![("Wert".to_string(), n.list("values").iter().map(Value::number).collect())] } else { series(n) };
            let head: Vec<String> = std::iter::once(n.text("xLabel")).chain(all.iter().map(|x| x.0.clone())).collect();
            let row = |(i, l): (usize, &Value)| -> Vec<String> {
                std::iter::once(shown(l)).chain(all.iter().map(|x| x.1.get(i).map(|v| german(*v, None)).unwrap_or_default())).collect()
            };
            let rows: Vec<Vec<String>> = n.list("labels").iter().take(200).enumerate().map(row).collect();
            table(&head, &rows, out);
        }
        "StepsItem" => out.push_str(&with(format!("1. **{}**", text("title")), text("details"), " – ")),
        "ListItem" => out.push_str(&with(format!("- **{}**", text("title")), text("subtitle"), " – ")),
        "TagBlock" => out.push_str(&md(&shown(n.prop("tags")))),
        "TabItem" | "AccordionItem" => {
            out.push_str(&format!("**{}**\n\n", text("trigger")));
            write_value(s, n.prop("content"), out);
        }
        "Form" => {
            write_value(s, n.prop("fields"), out);
            return;
        }
        "FormControl" => {
            let value = if let Value::Node(i) = n.prop("input") { field_text(i, &s.field(None, i)) } else { String::new() };
            out.push_str(&format!("{}: {}", text("label"), if value.is_empty() { "…".into() } else { md(&value) }));
        }
        // Nothing to read in a field or a button of a document.
        k if INPUTS.contains(&k) => return,
        "Button" | "Buttons" => return,
        _ => {
            n.props.iter().for_each(|(_, v)| write_value(s, v, out));
            return;
        }
    }
    let tight = matches!(n.kind, "StepsItem" | "ListItem");
    out.truncate(out.trim_end().len());
    out.push_str(if tight { "\n" } else { "\n\n" });
}

/// A field's value as the person reads it: the labels of picked options.
pub fn field_text(input: &Node, value: &Value) -> String {
    let options = options(input);
    let label = |v: &Value| {
        let v = v.as_text();
        options.iter().find(|o| o.0 == v).map_or(v, |o| o.1.clone())
    };
    match value {
        Value::List(items) => items.iter().map(label).collect::<Vec<_>>().join(", "),
        Value::Num(_) if options.is_empty() => shown(value),
        v if options.is_empty() => v.as_text(),
        v => label(v),
    }
}
