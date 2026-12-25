//! From the model's text to the program text: code fences (language.md, section 1.2).

/// The program in `text`: the code blocks joined when there are any, else the text itself.
pub fn extract(text: &str) -> String {
    let mut blocks: Vec<String> = Vec::new();
    let mut outside = String::new();
    // Inside a block: whether it is the program (an `openui-js` block is a script and left out).
    let mut open: Option<bool> = None;
    let mut in_string = false;
    for line in text.split_inclusive('\n') {
        if !in_string && let Some(rest) = fence(line) {
            match open {
                Some(_) => open = None,
                None => {
                    let (tag, code) = tag_and_code(rest);
                    open = Some(tag != "openui-js");
                    if tag != "openui-js" {
                        blocks.push(code.to_string());
                        in_string = ends_in_string(code, false);
                    }
                }
            }
            continue;
        }
        match open {
            Some(true) => {
                if let Some(b) = blocks.last_mut() {
                    b.push_str(line);
                }
                in_string = ends_in_string(line, in_string);
            }
            Some(false) => {}
            None => {
                outside.push_str(line);
                // A quote in prose opens nothing; one on a statement line does.
                in_string = (in_string || statement_start(line).is_some()) && ends_in_string(line, in_string);
            }
        }
    }
    if blocks.is_empty() {
        return outside;
    }
    let starts =
        |b: &String| b.lines().map(str::trim).find(|l| !l.is_empty() && !l.starts_with("//") && !l.starts_with('#')).and_then(statement_start).is_some();
    if !blocks.iter().any(starts) && outside.lines().any(|l| statement_start(l).is_some()) {
        return outside;
    }
    blocks.join("\n")
}

/// What follows the three backticks of a fence line. Backticks that close again on the same line
/// are inline code.
fn fence(line: &str) -> Option<&str> {
    line.trim_start().strip_prefix("```").map(|r| r.trim_start_matches('`')).filter(|r| !r.contains("```"))
}

fn tag_and_code(rest: &str) -> (&str, &str) {
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or(rest.len());
    let (tag, code) = rest.split_at(end);
    let code = code.trim_start_matches([' ', '\t']);
    // "```root = …": no tag, the code starts right away.
    if code.starts_with('=') { ("", rest) } else { (tag, code.trim_start_matches(['\r', '\n'])) }
}

fn ends_in_string(line: &str, mut inside: bool) -> bool {
    let mut escaped = false;
    for c in line.chars() {
        match c {
            _ if escaped => escaped = false,
            '\\' if inside => escaped = true,
            '"' => inside = !inside,
            _ => {}
        }
    }
    inside
}

/// The name a line assigns to, when it has the shape `name = …`, and where the expression starts.
pub fn statement_start(line: &str) -> Option<(&str, usize)> {
    let t = line.trim_start();
    let lead = line.len() - t.len();
    let sigil = usize::from(t.starts_with('$'));
    let name = t.get(sigil..)?;
    if !name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') {
        return None;
    }
    let end = sigil + name.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(name.len());
    let after = t.get(end..)?;
    let eq = after.trim_start_matches([' ', '\t']);
    if !eq.starts_with('=') || eq.starts_with("==") {
        return None;
    }
    Some((t.get(..end)?, lead + end + (after.len() - eq.len()) + 1))
}
