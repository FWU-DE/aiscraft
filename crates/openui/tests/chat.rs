//! Our own components: the text that teaches them, a tree as Markdown, a form that is checked.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::indexing_slicing)]

use aiscraft_openui::chat::{LIBRARY, german, markdown, prompt, with_programs_as_markdown};
use aiscraft_openui::{Event, Session, Value};

/// The example the model learns from is a program without a mistake.
#[test]
fn the_prompt_teaches_every_component_and_its_example_works() {
    let p = prompt();
    for c in LIBRARY.components {
        assert!(p.contains(&format!("{}(", c.name)), "{}", c.name);
    }
    assert!(p.contains("Slider(name: string, min: number, max: number, step?: number, value?: $binding<number>)"), "{p}");
    assert!(!p.contains("Query") && !p.contains("Mutation"), "nothing the app does not run");
    assert!(p.len() < 7000, "{}", p.len());
    let example = p.rsplit("```openui\n").next().unwrap().trim_end_matches("```");
    let mut s = Session::new(&LIBRARY, example, true);
    assert_eq!(s.tree().problems, vec![]);
    assert!(markdown(example).unwrap().contains("Bus je Kind: **20,00 €**"), "{:?}", markdown(example));
    s.set("$kinder", Value::Num(10.0));
    assert!(format!("{:?}", s.tree().root).contains("48,00 €"));
}

#[test]
fn numbers_read_the_german_way() {
    for (n, d, want) in
        [(1234.5, None, "1234,5"), (12345.0, None, "12.345"), (-1234567.891, Some(1.0), "-1.234.567,9"), (0.1 + 0.2, None, "0,3"), (2.0, Some(2.0), "2,00")]
    {
        assert_eq!(german(n, d), want);
    }
}

const PLAN: &str = "root = Card([CardHeader(\"Klasse 7b\", \"Stand *heute*\"), t, c, f])\n\
t = Table([Col(\"Fach\", [\"Mathe\", \"Kunst\"]), Col(\"Note\", [2.3, 1.7])])\n\
c = PieChart([\"ja\", \"nein\"], [3, 4])\n\
f = Form(\"wunsch\", Buttons([Button(\"Senden\", @ToAssistant(\"Plane das\"))]), [FormControl(\"Thema\", Input(\"thema\", \"z. B. Brüche\", \"text\", {required: true})), FormControl(\"Niveau\", Select(\"niveau\", [SelectItem(\"a\", \"Grundlegend\")], null, null, \"a\"))])";

#[test]
fn a_program_reads_as_markdown() {
    let text = format!("Hier:\n\n```openui\n{PLAN}\n```\nEnde\n```openui\nkaputt\n```\n```rust\nx\n```");
    let md = with_programs_as_markdown(&text);
    assert!(md.starts_with("Hier:\n\n**Klasse 7b**  \nStand \\*heute\\*"), "{md}");
    assert!(md.contains("| Fach | Note |\n|---|---|\n| Mathe | 2,3 |\n| Kunst | 1,7 |"), "{md}");
    assert!(md.contains("| nein | 4 |"), "{md}");
    assert!(md.contains("Thema: …\n\nNiveau: Grundlegend"), "{md}");
    assert!(md.contains("Ende\n```openui\nkaputt\n```\n```rust\nx\n```"), "what is no program stays: {md}");
}

#[test]
fn a_form_is_sent_only_when_its_fields_are_right() {
    let mut s = Session::new(&LIBRARY, PLAN, true);
    let node = |s: &Session, id: &str| {
        fn find(v: &Value, id: &str) -> Option<aiscraft_openui::Node> {
            match v {
                Value::Node(n) if n.text("name") == id || n.text("label") == id && n.kind == "Button" => Some((**n).clone()),
                Value::Node(n) => n.props.iter().find_map(|(_, v)| find(v, id)),
                Value::List(l) => l.iter().find_map(|v| find(v, id)),
                _ => None,
            }
        }
        find(&Value::Node(Box::new(s.tree().root.clone().unwrap())), id).unwrap()
    };
    // The form itself is found first by its name, so look inside it.
    let form = node(&s, "wunsch");
    let Value::Action(send) = node(&s, "Senden").prop("action").clone() else { panic!("an action") };
    assert_eq!(s.run(&send, Some("wunsch")), vec![]);
    assert!(s.is_checked(Some("wunsch")), "the form says what is missing");
    let thema = form
        .list("fields")
        .iter()
        .find_map(|f| {
            if let Value::Node(f) = f
                && let Value::Node(i) = f.prop("input")
            {
                Some((**i).clone())
            } else {
                None
            }
        })
        .unwrap();
    s.set_field(Some("wunsch"), &thema, Value::Str("Brüche".into()));
    let events = s.run(&send, Some("wunsch"));
    let [Event::ToAssistant { message, fields, state, .. }] = events.as_slice() else { panic!("{events:?}") };
    assert_eq!(message, "Plane das");
    let shown: Vec<_> = fields.iter().map(|f| (f.label.as_str(), f.value.as_text())).collect();
    assert_eq!(shown, [("Thema", "Brüche".to_string()), ("Niveau", "a".to_string())]);
    assert!(state.is_empty() && !s.is_checked(Some("wunsch")));
}
