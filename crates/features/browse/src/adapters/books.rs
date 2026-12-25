//! The book list port over `content`.

use std::sync::Arc;

use gatuno_content::{BookPage, Content, ContentError, ListQuery, Loaded, SensitiveContent, Watch};
use gatuno_core::Ask;

use crate::domain::{Books, PortFuture, Watcher, Watching};

/// The book list of [`Content`].
#[derive(Debug, Clone)]
pub struct ContentBooks {
    content: Arc<Content>,
}

impl ContentBooks {
    /// The port over `content`.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }
}

impl Books for ContentBooks {
    fn page<'port>(
        &'port self,
        query: &'port ListQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<BookPage>, ContentError>> {
        Box::pin(self.content.books_asking(query, ask))
    }

    fn sensitive_content(&self) -> Watcher<SensitiveContent> {
        Box::new(SensitiveWatch {
            inner: self.content.sensitive_content(),
        })
    }

    fn sensitive_content_now(&self) -> SensitiveContent {
        self.content.sensitive_content().current()
    }
}

#[derive(Debug)]
struct SensitiveWatch {
    inner: Watch<SensitiveContent>,
}

impl Watching<SensitiveContent> for SensitiveWatch {
    fn changed(&mut self) -> PortFuture<'_, Option<SensitiveContent>> {
        Box::pin(self.inner.changed())
    }
}
