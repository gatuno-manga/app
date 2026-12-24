//! The manifests `content` stored, for the reader of a downloaded chapter.

use std::sync::Arc;

use gatuno_content::{Content, Manifest};
use gatuno_core::ChapterId;

use crate::domain::{StoreFailure, StoredManifests};

/// The stored manifests of the content object.
#[derive(Debug, Clone)]
pub struct ContentStored {
    content: Arc<Content>,
}

impl ContentStored {
    /// The manifests over the content object.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }
}

impl StoredManifests for ContentStored {
    fn get(&self, chapter: &ChapterId) -> Result<Option<Manifest>, StoreFailure> {
        self.content
            .stored_manifest(chapter)
            .map_err(|_| StoreFailure)
    }
}
