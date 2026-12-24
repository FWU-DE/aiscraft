//! The words of a text that say what it is about (#290, as Nod v0.11.3): for recall from earlier
//! chats, fitting skills and notes on the same subject. Short words count when they carry
//! meaning („7b“, „AG“, „Eva“), and in a long message the question and the last sentence come
//! first, so a word limit never cuts what was asked.

/// Words that say nothing about the subject.
const STOP: &[&str] = &[
    "aber", "alle", "alles", "als", "also", "am", "an", "auch", "auf", "aus", "bei", "beim", "bin", "bis", "bist", "bitte", "da", "dann", "das", "dass",
    "dein", "deine", "dem", "den", "denn", "der", "des", "dich", "die", "dies", "diese", "dir", "doch", "du", "ein", "eine", "einem", "einen", "einer",
    "einmal", "er", "es", "etwa", "euch", "euer", "für", "gab", "gib", "gibt", "gut", "hab", "habe", "haben", "hat", "hier", "ich", "ihm", "ihn", "ihr",
    "ihre", "im", "immer", "in", "ins", "ist", "ja", "jetzt", "kann", "kein", "keine", "mache", "machen", "macht", "mag", "mal", "man", "mehr", "mein",
    "meine", "mich", "mir", "mit", "nach", "nein", "neu", "nicht", "noch", "nun", "nur", "ob", "oder", "ohne", "per", "pro", "schon", "sehr", "sein", "sich",
    "sie", "sind", "so", "tun", "über", "um", "und", "uns", "unser", "vom", "von", "vor", "war", "was", "wem", "wen", "wenn", "wer", "wie", "wir", "wird",
    "wo", "zu", "zum", "zur", "all", "and", "any", "are", "but", "can", "did", "for", "from", "had", "has", "her", "him", "his", "how", "its", "may", "not",
    "ok", "our", "out", "please", "she", "the", "too", "usw", "bzw", "was", "who", "why", "with", "you",
];

/// At most this many words of a message are looked for.
pub const MAX_KEYWORDS: usize = 24;

fn keyword(word: &str) -> Option<String> {
    let lower = word.to_lowercase();
    if STOP.contains(&lower.as_str()) {
        return None;
    }
    let keep = match word.chars().count() {
        0 | 1 => false,
        // Two letters only as a class („7b“) or an abbreviation („AG“).
        2 => {
            word.chars().any(char::is_alphabetic)
                && word.chars().all(|c| c.is_ascii_digit() || c.is_uppercase() || word.starts_with(|d: char| d.is_ascii_digit()))
        }
        // „100“ alone says little; „10a“ and „Eva“ do.
        3 => !word.chars().all(|c| c.is_ascii_digit()),
        _ => true,
    };
    keep.then_some(lower)
}

/// The subject words of `text`, lowercase and each once: those of its questions and of its last
/// sentence first, then the others as they come.
pub fn keywords(text: &str) -> Vec<String> {
    let mut sentences: Vec<&str> = text.split_inclusive(['.', '!', '?', '\n', '。', '？', '！']).filter(|s| s.chars().any(char::is_alphanumeric)).collect();
    let last = sentences.pop();
    let (asked, rest): (Vec<&str>, Vec<&str>) = sentences.into_iter().partition(|s| s.ends_with(['?', '？']));
    let mut seen = std::collections::HashSet::new();
    last.into_iter()
        .chain(asked)
        .chain(rest)
        .flat_map(|s| s.split(|c: char| !c.is_alphanumeric()))
        .filter_map(keyword)
        .filter(|w| seen.insert(w.clone()))
        .collect()
}

/// Whether two subject words mean the same: one starts with the other („Klausur“, „Klausuren“);
/// short words only when they are equal („Eva“ is not „Evaluation“).
pub fn same_subject(a: &str, b: &str) -> bool {
    if a.chars().count() < 4 || b.chars().count() < 4 { a == b } else { a.starts_with(b) || b.starts_with(a) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_words_with_meaning_count() {
        assert_eq!(keywords("Was macht Eva in der 7b und in der AG?"), ["eva", "7b", "ag"]);
        assert_eq!(keywords("die 10a hat um 10 Uhr 100 Punkte"), ["10a", "uhr", "punkte"]);
        assert!(keywords("Wie ist das so, ok?").is_empty());
        assert!(same_subject("klausur", "klausuren") && same_subject("eva", "eva"));
        assert!(!same_subject("eva", "evaluation") && !same_subject("agentur", "ag"));
    }

    #[test]
    fn a_long_message_keeps_its_question() {
        let filler: String = (0..400).map(|i| format!("Absatz{i} handelt von Verwaltung{i}. ")).collect();
        let end = keywords(&format!("{filler}\nWann ist das Kastanienfest?"));
        assert_eq!(end.first().map(String::as_str), Some("wann"));
        assert!(end.iter().take(MAX_KEYWORDS).any(|w| w == "kastanienfest"));
        let start = keywords(&format!("Wann ist das Kastanienfest? {filler}"));
        assert!(start.iter().take(MAX_KEYWORDS).any(|w| w == "kastanienfest"));
    }

    #[test]
    fn odd_text_never_panics() {
        for s in ["", "?", "İİ 😀 ß", "。。？", "7", "a\u{0}b"] {
            let _ = keywords(s);
        }
    }
}
