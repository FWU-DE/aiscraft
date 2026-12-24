//! AIS.ChatCraft data model (layer 0). Pure data: no I/O, no async runtime, compiles for wasm.

pub mod attribution;
pub mod cards;
mod error;
pub mod explore;
pub mod h5p;
mod memory;
mod model;
pub mod net;
pub mod notice;
pub mod web_sandbox;
mod words;
pub mod worksheet;

pub use attribution::attribution_headers;
pub use error::{CHANGE_REQUEST_HINT, DISK_FULL, Error, ErrorKind, Result, is_connection_lost, is_disk_full, is_loopback_host};
pub use explore::{ExploreFilter, ExploreSort, ExploreSource, FilterGroup};
pub use memory::{
    MemoryArea, MemoryNote, extract_explicit_memory, is_writing_request, memory_prompt, open_question, replace_candidates, search_notes, style_prompt,
};
pub use model::*;
pub use notice::{ErrorAction, ErrorInfo};
pub use words::{MAX_KEYWORDS, keywords, same_subject};

/// Milliseconds since the Unix epoch, as stored everywhere in AIS.ChatCraft.
pub type Millis = i64;
