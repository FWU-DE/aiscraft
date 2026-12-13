//! Pictures in connector results (#144). A connector (MCP) may answer with `{"type": "image"}`
//! blocks. They are checked (base64, at most [`MAX_IMAGE_BYTES`] each, at most [`MAX_IMAGES`] per
//! result, only PNG, JPEG, GIF and WebP by their first bytes, whatever the server calls them),
//! kept as files next to the attachments (never in the database, rule 2.6) and hung on the tool
//! message. For each request they are read back: a model that sees pictures gets them as
//! pictures, any other a short note instead of base64 text. „Namen schützen“ does not look into
//! pictures; they go out as they are, like pictures the person attaches.

use std::collections::HashMap;
use std::path::Path;
use std::sync::PoisonError;

use aiscraft_core::{Attachment, Message, Role};
use aiscraft_mcp::Content;
use base64::Engine as _;

use crate::Ctx;

/// The largest picture a connector may hand the model (decoded bytes).
pub(crate) const MAX_IMAGE_BYTES: usize = 5 * 1024 * 1024;
/// Most pictures of one result.
pub(crate) const MAX_IMAGES: usize = 4;
/// Most connector pictures in one request; older ones get a note.
pub(crate) const MAX_SENT: usize = 8;
/// What a model without vision reads in place of a picture.
pub(crate) const NO_VISION: &str = "[Bild vom Konnektor, dieses Modell kann keine Bilder sehen]";
/// The name of the picture files on the tool message.
pub(crate) const NAME: &str = "Konnektor-Bild";
/// Results waiting for the chat loop or the bridge; more are dropped (views' calls are never taken).
const MAX_WAITING: usize = 20;

/// A checked picture, until it is saved or handed over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolImage {
    pub mime: &'static str,
    pub bytes: Vec<u8>,
}

impl ToolImage {
    fn ext(&self) -> &'static str {
        match self.mime {
            "image/jpeg" => "jpg",
            "image/gif" => "gif",
            "image/webp" => "webp",
            _ => "png",
        }
    }
}

/// The type of a picture by its first bytes; `None` for anything else (SVG, text, executables).
fn sniff(b: &[u8]) -> Option<&'static str> {
    if b.starts_with(&[0x89, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n']) {
        Some("image/png")
    } else if b.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("image/jpeg")
    } else if b.starts_with(b"GIF87a") || b.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP".as_slice()) {
        Some("image/webp")
    } else {
        None
    }
}

fn too_big() -> String {
    format!("größer als {} MB", MAX_IMAGE_BYTES / (1024 * 1024))
}

/// Decode and check one picture. The error says why, for the note the model reads.
fn decode(data: &str) -> Result<ToolImage, String> {
    // A base64 text longer than this cannot be a picture under the limit: no decoding at all.
    if data.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 + 64 * 1024 {
        return Err(too_big());
    }
    let clean: String = data.chars().filter(|c| !c.is_ascii_whitespace()).collect();
    if clean.is_empty() {
        return Err("leer".into());
    }
    if clean.len() > MAX_IMAGE_BYTES.div_ceil(3) * 4 {
        return Err(too_big());
    }
    let bytes = base64::engine::general_purpose::STANDARD.decode(clean.as_bytes()).map_err(|_| "kein gültiges Base64".to_string())?;
    if bytes.len() > MAX_IMAGE_BYTES {
        return Err(too_big());
    }
    let mime = sniff(&bytes).ok_or_else(|| "kein PNG-, JPEG-, GIF- oder WebP-Bild".to_string())?;
    Ok(ToolImage { mime, bytes })
}

/// The pictures of a result that may go to the model, and a note for each one that may not.
pub(crate) fn extract(content: &[Content]) -> (Vec<ToolImage>, Vec<String>) {
    let mut images = Vec::new();
    let mut notes = Vec::new();
    let mut over = 0usize;
    for c in content {
        let Content::Image { data, .. } = c else { continue };
        if images.len() >= MAX_IMAGES {
            over += 1;
            continue;
        }
        match decode(data) {
            Ok(img) => images.push(img),
            Err(why) => notes.push(format!("[Bild vom Konnektor nicht weitergegeben: {why}]")),
        }
    }
    if over > 0 {
        notes.push(format!("[{over} weitere(s) Bild(er) vom Konnektor nicht weitergegeben: höchstens {MAX_IMAGES} je Ergebnis]"));
    }
    (images, notes)
}

/// Keep a call's pictures until the chat loop or the bridge takes them.
pub(crate) fn remember(c: &Ctx, call_id: &str, images: Vec<ToolImage>) {
    if images.is_empty() {
        return;
    }
    let mut w = c.0.tools.images.lock().unwrap_or_else(PoisonError::into_inner);
    if w.len() >= MAX_WAITING {
        w.clear();
    }
    w.insert(call_id.to_string(), images);
}

/// The pictures of a call that just ran (once).
pub(crate) fn take(c: &Ctx, call_id: &str) -> Vec<ToolImage> {
    c.0.tools.images.lock().unwrap_or_else(PoisonError::into_inner).remove(call_id).unwrap_or_default()
}

/// Save the pictures as files for the tool message: attachments with a path, never the bytes.
/// A picture that cannot be saved becomes a note.
pub(crate) fn attach(c: &Ctx, conv: &str, images: Vec<ToolImage>) -> (Vec<Attachment>, Vec<String>) {
    if images.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let dir = if c.state().conversation(conv).is_some_and(|x| x.temporary) { crate::temporary::attachments_dir(c) } else { c.0.attachments_dir.clone() };
    let mut out = Vec::new();
    let mut notes = Vec::new();
    for (i, img) in images.into_iter().enumerate() {
        let name = format!("{NAME} {}.{}", i + 1, img.ext());
        match crate::files::keep_copy(&dir, Path::new(&name), &img.bytes) {
            Ok(path) => out.push(Attachment {
                name,
                mime: img.mime.to_string(),
                size: img.bytes.len() as u64,
                local_path: Some(path.display().to_string()),
                ..Default::default()
            }),
            Err(e) => notes.push(format!("[Bild vom Konnektor nicht gespeichert: {}]", e.message)),
        }
    }
    (out, notes)
}

/// Whether this model gets pictures: the backend takes them and the model is not known to be
/// without vision.
pub(crate) fn sees(c: &Ctx, backend_id: &str, model_id: &str) -> bool {
    let s = c.state();
    let Some(b) = s.backend(backend_id) else { return false };
    b.capabilities.vision && b.models.iter().find(|m| m.id == model_id).is_none_or(|m| m.vision)
}

fn push_notes(content: &mut String, notes: &[String]) {
    for n in notes {
        if !content.is_empty() {
            content.push('\n');
        }
        // A note can carry a connector's error text: it must not open or close a marked block.
        content.push_str(&crate::tools::defang(n));
    }
}

/// Before a request: the pictures on tool messages are read back for a model that sees them
/// (the newest [`MAX_SENT`]), or become [`NO_VISION`] notes for one that does not.
pub(crate) fn prepare(history: &mut [Message], sees: bool) {
    let mut budget = MAX_SENT;
    for m in history.iter_mut().rev().filter(|m| m.role == Role::Tool) {
        if !m.attachments.iter().any(|a| crate::files::is_image(&a.mime)) {
            continue;
        }
        let mut notes = Vec::new();
        let mut kept = Vec::new();
        for mut a in std::mem::take(&mut m.attachments) {
            if !crate::files::is_image(&a.mime) {
                kept.push(a);
                continue;
            }
            if !sees {
                notes.push(NO_VISION.to_string());
                continue;
            }
            if budget == 0 {
                notes.push("[Älteres Bild vom Konnektor, nicht noch einmal mitgeschickt]".to_string());
                continue;
            }
            match read(&a) {
                Some(data) => {
                    a.data_base64 = Some(data);
                    budget -= 1;
                    kept.push(a);
                }
                None => notes.push("[Bild vom Konnektor nicht mehr vorhanden]".to_string()),
            }
        }
        m.attachments = kept;
        push_notes(&mut m.content, &notes);
    }
}

/// A saved picture as base64, if it is still there, still small enough and still a picture.
fn read(a: &Attachment) -> Option<String> {
    let path = a.local_path.as_deref()?;
    if std::fs::metadata(path).ok()?.len() > MAX_IMAGE_BYTES as u64 {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    sniff(&bytes)?;
    Some(base64::engine::general_purpose::STANDARD.encode(&bytes))
}

/// For the tool bridge (Claude CLI): the call's pictures as MCP content blocks for a model that
/// sees them, notes for one that does not.
pub(crate) fn bridge_blocks(images: Vec<ToolImage>, sees: bool) -> (Vec<serde_json::Value>, Vec<String>) {
    if !sees {
        return (Vec::new(), images.iter().map(|_| NO_VISION.to_string()).collect());
    }
    let blocks = images
        .iter()
        .map(|i| serde_json::json!({"type": "image", "data": base64::engine::general_purpose::STANDARD.encode(&i.bytes), "mimeType": i.mime}))
        .collect();
    (blocks, Vec::new())
}

/// Append notes to a tool result's text.
pub(crate) fn with_notes(mut text: String, notes: &[String]) -> String {
    push_notes(&mut text, notes);
    text
}

/// Waiting pictures, by call id.
pub(crate) type Waiting = std::sync::Mutex<HashMap<String, Vec<ToolImage>>>;

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;

    fn image(data: &str, mime: &str) -> Content {
        Content::Image { data: data.into(), mime_type: mime.into() }
    }

    const PNG: &str = "iVBORw0KGgo=";

    #[test]
    fn pictures_are_checked_capped_and_hostile_data_becomes_a_note() {
        let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
        // Just over the limit: refused, without a panic; exactly at it: taken.
        let mut big = vec![0x89u8, b'P', b'N', b'G', b'\r', b'\n', 0x1a, b'\n'];
        big.resize(MAX_IMAGE_BYTES + 1, 0);
        let (imgs, notes) = extract(&[image(&b64(&big), "image/png")]);
        assert!(imgs.is_empty() && notes[0].contains("größer als 5 MB"), "{notes:?}");
        big.truncate(MAX_IMAGE_BYTES);
        let (imgs, _) = extract(&[image(&b64(&big), "image/png")]);
        assert_eq!(imgs.len(), 1);
        // Far over the limit: refused before decoding.
        let (imgs, notes) = extract(&[image(&"A".repeat(40 * 1024 * 1024), "image/png")]);
        assert!(imgs.is_empty() && notes[0].contains("größer"), "{notes:?}");
        // Hostile: not base64, text that calls itself a PNG, an SVG, nothing; the type comes from
        // the bytes, not from the server.
        let (imgs, notes) = extract(&[
            image("@@@", "image/png"),
            image(&b64(b"Hallo Welt"), "image/png"),
            image(&b64(b"<svg></svg>"), "image/svg+xml"),
            image("", "image/png"),
            image(&b64(&[0xff, 0xd8, 0xff, 0xe0, 1, 2]), "image/png"),
            image(&format!("{}\n", &PNG[..4]), "image/png"),
        ]);
        assert_eq!(imgs.len(), 1, "{notes:?}");
        assert_eq!(imgs[0].mime, "image/jpeg");
        assert_eq!(notes.len(), 5, "{notes:?}");
        assert!(notes[0].contains("Base64") && notes[1].contains("kein PNG") && notes[3].contains("leer"), "{notes:?}");
        // At most four per result; the rest are counted in one note.
        let many: Vec<Content> = (0..7).map(|_| image(PNG, "image/png")).collect();
        let (imgs, notes) = extract(&many);
        assert_eq!(imgs.len(), MAX_IMAGES);
        assert_eq!(notes, vec!["[3 weitere(s) Bild(er) vom Konnektor nicht weitergegeben: höchstens 4 je Ergebnis]".to_string()]);
    }

    #[test]
    fn requests_carry_the_newest_pictures_or_a_note() {
        let dir = std::env::temp_dir().join(format!("aiscraft-tool-images-{}", std::process::id()));
        let png = base64::engine::general_purpose::STANDARD.decode(PNG).unwrap();
        let path = crate::files::keep_copy(&dir, Path::new("Konnektor-Bild 1.png"), &png).unwrap();
        let tool = |n: usize| Message {
            id: format!("t{n}"),
            conversation_id: "c".into(),
            role: Role::Tool,
            content: "Ergebnis".into(),
            created_at: 0,
            model: None,
            attachments: (0..n)
                .map(|_| Attachment {
                    name: "Konnektor-Bild 1.png".into(),
                    mime: "image/png".into(),
                    local_path: Some(path.display().to_string()),
                    ..Default::default()
                })
                .collect(),
            activity: vec![],
            error: None,
            usage: None,
            tool_calls: vec![],
            tool_result: None,
            thinking: String::new(),
            citations: Vec::new(),
            retry: false,
            error_info: None,
        };
        let mut h = vec![tool(4), tool(4), tool(4)];
        prepare(&mut h, true);
        let sent: Vec<usize> = h.iter().map(|m| m.attachments.iter().filter(|a| a.data_base64.as_deref() == Some(PNG)).count()).collect();
        assert_eq!(sent, vec![0, 4, 4], "the newest eight");
        assert!(h[0].content.contains("Älteres Bild"), "{}", h[0].content);
        let mut h = vec![tool(2)];
        prepare(&mut h, false);
        assert!(h[0].attachments.is_empty());
        assert_eq!(h[0].content, format!("Ergebnis\n{NO_VISION}\n{NO_VISION}"));
        // A file that is gone is named, not sent.
        let _ = std::fs::remove_dir_all(&dir);
        let mut h = vec![tool(1)];
        prepare(&mut h, true);
        assert!(h[0].attachments.is_empty() && h[0].content.contains("nicht mehr vorhanden"));
    }
}
