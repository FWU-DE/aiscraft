//! ZIP files for tests, including hostile ones.
//!
//! craft-zip's writer refuses entry names with path traversal (`..`, absolute paths). Tests that
//! check our readers refuse such archives write a stand-in name of the same length and swap the
//! bytes afterwards (names are stored uncompressed and the checksum covers only the data).

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

/// A deflated ZIP with these entries; names may be hostile.
pub(crate) fn zip(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut w = craft_zip::Writer::new();
    let mut swaps: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
    for (i, (name, data)) in files.iter().enumerate() {
        if w.add(name, data, craft_zip::Compression::Deflated).is_ok() {
            continue;
        }
        let stand_in = stand_in(name, i);
        w.add(&stand_in, data, craft_zip::Compression::Deflated).unwrap();
        swaps.push((stand_in.into_bytes(), name.as_bytes().to_vec()));
    }
    let mut out = w.finish().unwrap();
    for (from, to) in swaps {
        let mut at = 0;
        while let Some(pos) = out[at..].windows(from.len()).position(|win| win == from.as_slice()) {
            let start = at + pos;
            out[start..start + to.len()].copy_from_slice(&to);
            at = start + to.len();
        }
    }
    out
}

/// A harmless name of the same byte length, unique per entry: `zq<i>q…`.
fn stand_in(name: &str, i: usize) -> String {
    let prefix = format!("zq{i}q");
    let len = name.len().max(prefix.len());
    assert_eq!(len, name.len(), "hostile test name too short: {name}");
    let mut s = prefix;
    while s.len() < len {
        s.push('x');
    }
    s
}

#[test]
fn hostile_names_survive_the_round_trip() {
    let bytes = zip(&[("ok.txt", b"a"), ("../evil.json", b"b"), ("/abs.json", b"c")]);
    let raw = String::from_utf8_lossy(&bytes);
    assert!(raw.contains("../evil.json"));
    assert!(raw.contains("/abs.json"));
    assert!(!raw.contains("zq1q"));
}
