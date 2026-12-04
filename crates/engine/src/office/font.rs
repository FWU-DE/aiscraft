//! TrueType faces embedded in the PDFs AIS.ChatCraft writes (#112): Barlow (the font of
//! AIS.chat, `crates/ui/assets/fonts`) with Noto Sans, Noto Sans Math and Noto Sans Symbols 2 as
//! fallbacks for the characters Barlow lacks (Greek, Cyrillic, arrows, ✓). All OFL-1.1; sources
//! in `assets/fonts/QUELLEN.txt`.
//!
//! A face is read once (cmap, advances, metrics). For a PDF it becomes a Type0 font with a
//! CIDFontType2 descendant (Identity-H, CID = glyph id), a `/W` array, a ToUnicode CMap (so the
//! text can be copied and searched) and a subset of the font program: the glyphs a document
//! does not use are emptied (`glyf` and `loca` rebuilt, glyph ids unchanged), the layout tables
//! dropped. Everything read here comes from files in the binary, but it is still read with
//! bounds checks: a broken face is `None`, never a panic.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fmt::Write as _;
use std::sync::LazyLock;

/// The faces a PDF can use. Primary faces first, then the fallbacks in the order they are asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum FontId {
    Regular,
    SemiBold,
    Bold,
    Noto,
    Math,
    Symbols,
}

impl FontId {
    pub const ALL: [FontId; 6] = [FontId::Regular, FontId::SemiBold, FontId::Bold, FontId::Noto, FontId::Math, FontId::Symbols];
    const FALLBACKS: [FontId; 3] = [FontId::Noto, FontId::Math, FontId::Symbols];

    fn bytes(self) -> &'static [u8] {
        match self {
            FontId::Regular => include_bytes!("../../../ui/assets/fonts/Barlow-Regular.ttf"),
            FontId::SemiBold => include_bytes!("../../../ui/assets/fonts/Barlow-SemiBold.ttf"),
            FontId::Bold => include_bytes!("../../../ui/assets/fonts/Barlow-Bold.ttf"),
            FontId::Noto => include_bytes!("../../assets/fonts/NotoSans-Regular-Teil.ttf"),
            FontId::Math => include_bytes!("../../assets/fonts/NotoSansMath-Regular-Teil.ttf"),
            FontId::Symbols => include_bytes!("../../assets/fonts/NotoSansSymbols2-Regular-Teil.ttf"),
        }
    }

    /// The PostScript name in the PDF (after the subset tag).
    pub fn ps_name(self) -> &'static str {
        match self {
            FontId::Regular => "Barlow-Regular",
            FontId::SemiBold => "Barlow-SemiBold",
            FontId::Bold => "Barlow-Bold",
            FontId::Noto => "NotoSans-Regular",
            FontId::Math => "NotoSansMath-Regular",
            FontId::Symbols => "NotoSansSymbols2-Regular",
        }
    }

    /// The face, read on first use; `None` only if the file in the binary is broken.
    pub fn face(self) -> Option<&'static Face> {
        static FACES: LazyLock<Vec<Option<Face>>> = LazyLock::new(|| FontId::ALL.iter().map(|f| Face::parse(f.bytes())).collect());
        FACES.get(self as usize).and_then(Option::as_ref)
    }
}

/// A run of glyphs of one face.
#[derive(Debug, Clone, PartialEq)]
pub struct Run {
    pub font: FontId,
    /// Glyph id and the text it stands for.
    pub glyphs: Vec<(u16, char)>,
    /// Advance in em.
    pub width: f64,
}

/// `text` as runs: each character in the first of `primary`, Noto Sans, Noto Sans Math, Noto
/// Sans Symbols 2 that has it; a character none has becomes the primary face's missing glyph
/// (its text still copies right). Control characters are left out, tabs become spaces.
pub fn shape(text: &str, primary: FontId) -> Vec<Run> {
    let mut out: Vec<Run> = Vec::new();
    for c in text.chars() {
        let c = match c {
            '\t' | '\u{a0}' | '\u{2009}' | '\u{202f}' => ' ',
            c if c.is_control() || c == '\u{ad}' || c == '\u{200b}' || c == '\u{feff}' => continue,
            c => c,
        };
        let pick = std::iter::once(primary).chain(FontId::FALLBACKS).find_map(|f| f.face().and_then(|face| face.glyph(c).map(|g| (f, face, g))));
        let (font, face, gid) = match pick {
            Some(p) => p,
            None => match primary.face() {
                Some(face) => (primary, face, 0),
                None => continue,
            },
        };
        let adv = face.advance(gid);
        match out.last_mut() {
            Some(run) if run.font == font => {
                run.glyphs.push((gid, c));
                run.width += adv;
            }
            _ => out.push(Run { font, glyphs: vec![(gid, c)], width: adv }),
        }
    }
    out
}

/// The width of `text` in em.
pub fn width_em(text: &str, primary: FontId) -> f64 {
    shape(text, primary).iter().map(|r| r.width).sum()
}

fn be16(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_be_bytes([*b.get(o)?, *b.get(o + 1)?]))
}
fn bei16(b: &[u8], o: usize) -> Option<i16> {
    be16(b, o).map(|v| v as i16)
}
fn be32(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes([*b.get(o)?, *b.get(o + 1)?, *b.get(o + 2)?, *b.get(o + 3)?]))
}

/// One TrueType face.
#[derive(Debug)]
pub struct Face {
    data: &'static [u8],
    tables: Vec<([u8; 4], usize, usize)>,
    upem: f64,
    pub ascent: i16,
    pub descent: i16,
    pub cap_height: i16,
    bbox: [i16; 4],
    num_glyphs: u16,
    long_loca: bool,
    advances: Vec<u16>,
    cmap: HashMap<u32, u16>,
}

impl Face {
    pub fn parse(data: &'static [u8]) -> Option<Face> {
        let n = be16(data, 4)? as usize;
        let mut tables = Vec::with_capacity(n);
        for i in 0..n.min(64) {
            let r = 12 + i * 16;
            let tag: [u8; 4] = data.get(r..r + 4)?.try_into().ok()?;
            let off = be32(data, r + 8)? as usize;
            let len = be32(data, r + 12)? as usize;
            data.get(off..off.checked_add(len)?)?;
            tables.push((tag, off, len));
        }
        let mut face = Face {
            data,
            tables,
            upem: 1000.0,
            ascent: 0,
            descent: 0,
            cap_height: 0,
            bbox: [0; 4],
            num_glyphs: 0,
            long_loca: false,
            advances: Vec::new(),
            cmap: HashMap::new(),
        };
        let head = face.table(b"head")?;
        face.upem = f64::from(be16(head, 18)?.max(16));
        face.bbox = [bei16(head, 36)?, bei16(head, 38)?, bei16(head, 40)?, bei16(head, 42)?];
        face.long_loca = bei16(head, 50)? == 1;
        face.num_glyphs = be16(face.table(b"maxp")?, 4)?;
        let hhea = face.table(b"hhea")?;
        face.ascent = bei16(hhea, 4)?;
        face.descent = bei16(hhea, 6)?;
        let metrics = usize::from(be16(hhea, 34)?.clamp(1, face.num_glyphs.max(1)));
        let hmtx = face.table(b"hmtx")?;
        let mut last = 0;
        for g in 0..usize::from(face.num_glyphs) {
            if g < metrics {
                last = be16(hmtx, g * 4)?;
            }
            face.advances.push(last);
        }
        face.cap_height =
            face.table(b"OS/2").and_then(|os2| if be16(os2, 0)? >= 2 { bei16(os2, 88) } else { None }).unwrap_or((f64::from(face.ascent) * 0.7) as i16);
        face.cmap = read_cmap(face.table(b"cmap")?)?;
        face.table(b"glyf")?;
        face.table(b"loca")?;
        Some(face)
    }

    fn table(&self, tag: &[u8; 4]) -> Option<&'static [u8]> {
        let data: &'static [u8] = self.data;
        self.tables.iter().find(|(t, _, _)| t == tag).and_then(|(_, off, len)| data.get(*off..off + len))
    }

    /// The glyph for `c`, if the face has one (never the missing glyph 0).
    pub fn glyph(&self, c: char) -> Option<u16> {
        self.cmap.get(&u32::from(c)).copied().filter(|g| *g != 0 && *g < self.num_glyphs)
    }

    /// The advance of a glyph in em.
    pub fn advance(&self, gid: u16) -> f64 {
        f64::from(self.advances.get(usize::from(gid)).copied().unwrap_or(0)) / self.upem
    }

    /// Font units to the PDF's thousandths of an em.
    fn milli(&self, v: i16) -> i64 {
        (f64::from(v) * 1000.0 / self.upem).round() as i64
    }

    fn glyph_range(&self, gid: u16) -> Option<(usize, usize)> {
        let loca = self.table(b"loca")?;
        let g = usize::from(gid);
        let (a, b) = if self.long_loca {
            (be32(loca, g * 4)? as usize, be32(loca, g * 4 + 4)? as usize)
        } else {
            (usize::from(be16(loca, g * 2)?) * 2, usize::from(be16(loca, g * 2 + 2)?) * 2)
        };
        (a <= b).then_some((a, b))
    }

    /// The glyph ids a composite glyph is built from.
    fn components(&self, gid: u16) -> Vec<u16> {
        let mut out = Vec::new();
        let Some(glyf) = self.table(b"glyf") else { return out };
        let Some((a, b)) = self.glyph_range(gid) else { return out };
        let Some(g) = glyf.get(a..b) else { return out };
        if bei16(g, 0).is_none_or(|n| n >= 0) {
            return out;
        }
        let mut o = 10;
        for _ in 0..64 {
            let (Some(flags), Some(child)) = (be16(g, o), be16(g, o + 2)) else { break };
            out.push(child);
            o += 4 + if flags & 0x0001 != 0 { 4 } else { 2 };
            o += if flags & 0x0008 != 0 {
                2
            } else if flags & 0x0040 != 0 {
                4
            } else if flags & 0x0080 != 0 {
                8
            } else {
                0
            };
            if flags & 0x0020 == 0 {
                break;
            }
        }
        out
    }

    /// The font program with only `used` glyphs (and the parts of composite glyphs, and glyph 0)
    /// kept; glyph ids stay as they are.
    pub fn subset(&self, used: &BTreeSet<u16>) -> Option<Vec<u8>> {
        let mut keep: BTreeSet<u16> = BTreeSet::new();
        let mut todo: Vec<u16> = used.iter().copied().chain([0]).filter(|g| *g < self.num_glyphs).collect();
        while let Some(g) = todo.pop() {
            if keep.insert(g) && keep.len() < 65536 {
                todo.extend(self.components(g).into_iter().filter(|c| *c < self.num_glyphs && !keep.contains(c)));
            }
        }
        let glyf_src = self.table(b"glyf")?;
        let mut glyf = Vec::new();
        let mut loca = Vec::with_capacity((usize::from(self.num_glyphs) + 1) * 4);
        for g in 0..self.num_glyphs {
            loca.extend_from_slice(&(glyf.len() as u32).to_be_bytes());
            if keep.contains(&g) {
                let (a, b) = self.glyph_range(g)?;
                glyf.extend_from_slice(glyf_src.get(a..b)?);
                while glyf.len() % 4 != 0 {
                    glyf.push(0);
                }
            }
        }
        loca.extend_from_slice(&(glyf.len() as u32).to_be_bytes());
        let mut head = self.table(b"head")?.to_vec();
        head.get_mut(8..12)?.copy_from_slice(&[0; 4]);
        head.get_mut(50..52)?.copy_from_slice(&1i16.to_be_bytes());
        let mut tables: Vec<([u8; 4], Vec<u8>)> = Vec::new();
        for tag in [b"OS/2", b"cmap", b"cvt ", b"fpgm", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp", b"prep"] {
            let body = match tag {
                b"glyf" => std::mem::take(&mut glyf),
                b"loca" => std::mem::take(&mut loca),
                b"head" => std::mem::take(&mut head),
                _ => match self.table(tag) {
                    Some(t) => t.to_vec(),
                    None => continue,
                },
            };
            tables.push((*tag, body));
        }
        Some(write_sfnt(&tables))
    }

    /// The PDF objects of this face as a Type0 font: `ids` = (Type0, CIDFont, descriptor, font
    /// file, ToUnicode); `used` = glyph id → the character it was drawn for.
    pub fn pdf_objects(&self, font: FontId, ids: [usize; 5], used: &BTreeMap<u16, char>) -> Option<Vec<(usize, Vec<u8>)>> {
        let [type0, cid, desc, file, to_unicode] = ids;
        let glyphs: BTreeSet<u16> = used.keys().copied().collect();
        let program = self.subset(&glyphs)?;
        let tag = subset_tag(font, &glyphs);
        let name = format!("{tag}+{}", font.ps_name());
        let mut w = String::new();
        for g in &glyphs {
            let _ = write!(w, "{g} [{}] ", (self.advance(*g) * 1000.0).round() as i64);
        }
        let bbox = self.bbox.map(|v| self.milli(v));
        let mut objs = vec![
            (type0, format!("<< /Type /Font /Subtype /Type0 /BaseFont /{name} /Encoding /Identity-H /DescendantFonts [{cid} 0 R] /ToUnicode {to_unicode} 0 R >>").into_bytes()),
            (
                cid,
                format!(
                    "<< /Type /Font /Subtype /CIDFontType2 /BaseFont /{name} /CIDSystemInfo << /Registry (Adobe) /Ordering (Identity) /Supplement 0 >> /FontDescriptor {desc} 0 R /DW 500 /W [{w}] /CIDToGIDMap /Identity >>"
                )
                .into_bytes(),
            ),
            (
                desc,
                format!(
                    "<< /Type /FontDescriptor /FontName /{name} /Flags 32 /FontBBox [{} {} {} {}] /ItalicAngle 0 /Ascent {} /Descent {} /CapHeight {} /StemV 80 /FontFile2 {file} 0 R >>",
                    bbox[0],
                    bbox[1],
                    bbox[2],
                    bbox[3],
                    self.milli(self.ascent),
                    self.milli(self.descent),
                    self.milli(self.cap_height)
                )
                .into_bytes(),
            ),
        ];
        let packed = deflate(&program);
        let mut body = format!("<< /Length {} /Length1 {} /Filter /FlateDecode >>\nstream\n", packed.len(), program.len()).into_bytes();
        body.extend_from_slice(&packed);
        body.extend_from_slice(b"\nendstream");
        objs.push((file, body));
        let cmap = to_unicode_cmap(used);
        let packed = deflate(cmap.as_bytes());
        let mut body = format!("<< /Length {} /Filter /FlateDecode >>\nstream\n", packed.len()).into_bytes();
        body.extend_from_slice(&packed);
        body.extend_from_slice(b"\nendstream");
        objs.push((to_unicode, body));
        Some(objs)
    }
}

/// Zlib-compressed bytes for a `/FlateDecode` stream.
pub fn deflate(data: &[u8]) -> Vec<u8> {
    use std::io::Write as _;
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
    // Writing into a Vec cannot fail; if it ever did, the stream would be short, not a crash.
    let _ = z.write_all(data);
    z.finish().unwrap_or_default()
}

/// Six capital letters naming the subset, the same for the same glyphs.
fn subset_tag(font: FontId, glyphs: &BTreeSet<u16>) -> String {
    let mut h: u64 = 1469598103934665603 ^ font as u64;
    for g in glyphs {
        for b in g.to_be_bytes() {
            h = (h ^ u64::from(b)).wrapping_mul(1099511628211);
        }
    }
    (0..6)
        .map(|i| {
            let v = (h >> (i * 5)) % 26;
            char::from(b'A' + v as u8)
        })
        .collect()
}

fn utf16_hex(c: char) -> String {
    let mut buf = [0u16; 2];
    c.encode_utf16(&mut buf).iter().map(|u| format!("{u:04X}")).collect()
}

fn to_unicode_cmap(used: &BTreeMap<u16, char>) -> String {
    let mut s = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n/CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<(&u16, &char)> = used.iter().collect();
    for chunk in entries.chunks(100) {
        let _ = writeln!(s, "{} beginbfchar", chunk.len());
        for (g, c) in chunk {
            let _ = writeln!(s, "<{g:04X}> <{}>", utf16_hex(**c));
        }
        s.push_str("endbfchar\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s
}

fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, c| {
        let mut w = [0u8; 4];
        for (d, s) in w.iter_mut().zip(c) {
            *d = *s;
        }
        sum.wrapping_add(u32::from_be_bytes(w))
    })
}

/// A TrueType file from its tables (sorted by tag), with checksums and `head`'s adjustment.
fn write_sfnt(tables: &[([u8; 4], Vec<u8>)]) -> Vec<u8> {
    let mut tables: Vec<&([u8; 4], Vec<u8>)> = tables.iter().collect();
    tables.sort_by_key(|(t, _)| *t);
    let n = tables.len() as u16;
    let pow = 1u16 << (15 - n.max(1).leading_zeros().min(15));
    let mut out = Vec::new();
    out.extend_from_slice(&0x0001_0000u32.to_be_bytes());
    out.extend_from_slice(&n.to_be_bytes());
    out.extend_from_slice(&(pow * 16).to_be_bytes());
    out.extend_from_slice(&(pow.trailing_zeros() as u16).to_be_bytes());
    out.extend_from_slice(&(n * 16).saturating_sub(pow * 16).to_be_bytes());
    let mut offset = 12 + usize::from(n) * 16;
    let mut head_at = None;
    for (tag, body) in &tables {
        out.extend_from_slice(tag);
        out.extend_from_slice(&checksum(body).to_be_bytes());
        out.extend_from_slice(&(offset as u32).to_be_bytes());
        out.extend_from_slice(&(body.len() as u32).to_be_bytes());
        if tag == b"head" {
            head_at = Some(offset);
        }
        offset += body.len().div_ceil(4) * 4;
    }
    for (_, body) in &tables {
        out.extend_from_slice(body);
        while out.len() % 4 != 0 {
            out.push(0);
        }
    }
    if let Some(at) = head_at {
        let adjust = 0xB1B0_AFBAu32.wrapping_sub(checksum(&out));
        if let Some(slot) = out.get_mut(at + 8..at + 12) {
            slot.copy_from_slice(&adjust.to_be_bytes());
        }
    }
    out
}

/// Character → glyph from the best Unicode subtable (format 12, else format 4).
fn read_cmap(cmap: &[u8]) -> Option<HashMap<u32, u16>> {
    let n = usize::from(be16(cmap, 2)?);
    let mut best: Option<(u8, usize)> = None;
    for i in 0..n.min(64) {
        let r = 4 + i * 8;
        let (platform, encoding) = (be16(cmap, r)?, be16(cmap, r + 2)?);
        let off = be32(cmap, r + 4)? as usize;
        let format = be16(cmap, off)?;
        let rank = match (platform, encoding, format) {
            (3, 10, 12) | (0, 4, 12) | (0, 6, 12) => 3,
            (3, 1, 4) | (0, 3, 4) | (0, 1, 4) | (0, 0, 4) => 2,
            _ => 0,
        };
        if rank > 0 && best.is_none_or(|(r, _)| rank > r) {
            best = Some((rank, off));
        }
    }
    let (_, off) = best?;
    let sub = cmap.get(off..)?;
    let mut map = HashMap::new();
    match be16(sub, 0)? {
        12 => {
            let groups = be32(sub, 12)? as usize;
            for i in 0..groups.min(10_000) {
                let r = 16 + i * 12;
                let (start, end, gid) = (be32(sub, r)?, be32(sub, r + 4)?, be32(sub, r + 8)?);
                for (k, c) in (start..=end.min(start.saturating_add(0xFFFF))).enumerate() {
                    if let Ok(g) = u16::try_from(gid as usize + k) {
                        map.insert(c, g);
                    }
                }
            }
        }
        _ => {
            let segs = usize::from(be16(sub, 6)? / 2);
            let ends = 14;
            let starts = ends + segs * 2 + 2;
            let deltas = starts + segs * 2;
            let ranges = deltas + segs * 2;
            for s in 0..segs {
                let end = be16(sub, ends + s * 2)?;
                let start = be16(sub, starts + s * 2)?;
                let delta = be16(sub, deltas + s * 2)?;
                let range = usize::from(be16(sub, ranges + s * 2)?);
                if start > end || start == 0xFFFF {
                    continue;
                }
                for c in start..=end {
                    let g = if range == 0 {
                        c.wrapping_add(delta)
                    } else {
                        let at = ranges + s * 2 + range + usize::from(c - start) * 2;
                        match be16(sub, at) {
                            Some(0) | None => 0,
                            Some(g) => g.wrapping_add(delta),
                        }
                    };
                    if g != 0 {
                        map.insert(u32::from(c), g);
                    }
                }
            }
        }
    }
    Some(map)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    #[test]
    fn every_face_reads_and_covers_its_characters() {
        for f in FontId::ALL {
            assert!(f.face().is_some(), "{f:?}");
        }
        let barlow = FontId::Regular.face().unwrap();
        for c in "AaÄäÖöÜüß–„“€½×÷≤≥√π".chars() {
            assert!(barlow.glyph(c).is_some(), "Barlow: {c}");
        }
        // Greek from Noto Sans, arrows from Noto Sans Math, the tick from Symbols 2.
        let runs = shape("aα→✓", FontId::Regular);
        let fonts: Vec<FontId> = runs.iter().map(|r| r.font).collect();
        assert_eq!(fonts, vec![FontId::Regular, FontId::Noto, FontId::Math, FontId::Symbols]);
        assert!(runs.iter().all(|r| r.glyphs.iter().all(|(g, _)| *g != 0)));
        // A character no face has: the missing glyph, but its text is kept.
        let runs = shape("\u{10FFFD}", FontId::Regular);
        assert_eq!(runs[0].glyphs, vec![(0, '\u{10FFFD}')]);
        assert!(width_em("Hallo", FontId::Bold) > width_em("Hallo", FontId::Regular) * 0.9);
        assert_eq!(width_em("\u{7}\u{ad}", FontId::Regular), 0.0, "control characters take no room");
    }

    #[test]
    fn a_subset_keeps_the_glyphs_and_is_smaller() {
        let face = FontId::Regular.face().unwrap();
        let used: BTreeSet<u16> = "Äpfel".chars().filter_map(|c| face.glyph(c)).collect();
        let sub = face.subset(&used).unwrap();
        assert!(sub.len() < FontId::Regular.bytes().len() / 3, "{}", sub.len());
        let leaked: &'static [u8] = Box::leak(sub.into_boxed_slice());
        let again = Face::parse(leaked).unwrap();
        assert_eq!(again.num_glyphs, face.num_glyphs, "glyph ids unchanged");
        for g in &used {
            let (a, b) = again.glyph_range(*g).unwrap();
            assert!(b > a, "glyph {g} kept");
        }
        let unused = face.glyph('Z').unwrap();
        let (a, b) = again.glyph_range(unused).unwrap();
        assert_eq!(a, b, "unused glyph emptied");
        assert_eq!(checksum(leaked), 0xB1B0_AFBA, "file checksum adjusted");
        let cmap = to_unicode_cmap(&BTreeMap::from([(5, 'ä'), (6, '😀')]));
        assert!(cmap.contains("<0005> <00E4>") && cmap.contains("<0006> <D83DDE00>"));
    }
}
