//! Stands in for a service whose stored address is plain http on another computer (#315): it stays
//! in the list and can be changed or removed, and nothing ever connects.

use std::sync::Arc;

use aiscraft_core::{AccountInfo, BackendConfig, Capabilities, ChatRequest, ModelInfo, Result};
use futures::future::BoxFuture;

use crate::{Backend, EventStream, oauth};

struct Refused(BackendConfig);

/// A backend that answers everything with the reason, if `config` has such an address.
pub fn refused(config: &BackendConfig) -> Option<Arc<dyn Backend>> {
    oauth::open_address(&config.base_url).then(|| Arc::new(Refused(config.clone())) as Arc<dyn Backend>)
}

impl Refused {
    fn answer<T: Send + 'static>(&self) -> BoxFuture<'_, Result<T>> {
        Box::pin(async { Err(oauth::require_encrypted(&self.0.base_url).err().unwrap_or_else(|| aiscraft_core::Error::invalid("Adresse abgelehnt"))) })
    }
}

impl Backend for Refused {
    fn config(&self) -> &BackendConfig {
        &self.0
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    fn check(&self) -> BoxFuture<'_, Result<AccountInfo>> {
        self.answer()
    }
    fn models(&self) -> BoxFuture<'_, Result<Vec<ModelInfo>>> {
        self.answer()
    }
    fn chat(&self, _req: ChatRequest) -> BoxFuture<'_, Result<EventStream>> {
        self.answer()
    }
}
