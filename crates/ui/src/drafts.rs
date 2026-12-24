//! A draft per chat (#289, as n8n Nod): text, files and links waiting in the composer belong to
//! the chat they were typed in. Changing the chat puts them aside and brings back what waited in
//! the other one; the start page has a draft of its own. Drafts live in the window only, never on
//! disk.

use std::collections::HashMap;
use std::path::PathBuf;

use crate::AisCraftApp;

#[derive(Debug, Default)]
struct Draft {
    text: String,
    files: Vec<PathBuf>,
    links: Vec<String>,
}

impl Draft {
    fn is_empty(&self) -> bool {
        self.text.trim().is_empty() && self.files.is_empty() && self.links.is_empty()
    }
}

#[derive(Debug, Default)]
pub(crate) struct Drafts {
    /// The chat the composer belongs to right now.
    chat: Option<String>,
    aside: HashMap<Option<String>, Draft>,
    /// When a message was sent from the start page: the chat it creates takes over the composer.
    sent_at: Option<i64>,
}

impl Drafts {
    /// A message goes out from the composer of `chat`.
    pub(crate) fn sent(&mut self, chat: Option<&str>) {
        self.sent_at = chat.is_none().then(aiscraft_engine::now_ms);
    }
}

impl AisCraftApp {
    /// Each frame: the composer follows the chat that is open.
    pub(crate) fn follow_draft(&mut self) {
        if self.state.current == self.drafts.chat {
            return;
        }
        let now = self.state.current.clone();
        let from = std::mem::replace(&mut self.drafts.chat, now.clone());
        let sent_at = self.drafts.sent_at.take();
        // The start page became the chat of the message just sent: what was typed since is the
        // next message there.
        let created = now.as_ref().and_then(|id| self.state.conversation(id)).map(|c| c.created_at);
        if from.is_none() && sent_at.zip(created).is_some_and(|(sent, created)| created >= sent) {
            return;
        }
        let left =
            Draft { text: std::mem::take(&mut self.composer), files: std::mem::take(&mut self.pending_files), links: std::mem::take(&mut self.pending_links) };
        if !left.is_empty() {
            self.drafts.aside.insert(from, left);
        }
        let back = self.drafts.aside.remove(&now).unwrap_or_default();
        self.composer = back.text;
        self.pending_files = back.files;
        self.pending_links = back.links;
        self.link_input = None;
        // A chat deleted for good takes its draft along; one in the trash may come back.
        let state = &self.state;
        self.drafts.aside.retain(|chat, _| chat.as_ref().is_none_or(|id| state.conversation(id).is_some() || state.trash.iter().any(|c| &c.id == id)));
    }
}
