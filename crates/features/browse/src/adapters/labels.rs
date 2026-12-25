//! The tag and author lists over `content`.

use std::sync::Arc;

use gatuno_content::{Content, ContentError, Loaded, Named};

use crate::domain::{LabelKind, Labels, PortFuture};

/// The lists of [`Content`].
#[derive(Debug, Clone)]
pub struct ContentLabels {
    content: Arc<Content>,
}

impl ContentLabels {
    /// The port over `content`.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }
}

impl Labels for ContentLabels {
    fn list(&self, kind: LabelKind) -> PortFuture<'_, Result<Loaded<Vec<Named>>, ContentError>> {
        match kind {
            LabelKind::Tags => Box::pin(self.content.tags()),
            LabelKind::Authors => Box::pin(self.content.authors()),
        }
    }
}
