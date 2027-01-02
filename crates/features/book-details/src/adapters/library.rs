//! The port over `content`.

use std::sync::Arc;

use gatuno_content::{Book, Chapter, ChapterPage, ChapterQuery, Content, ContentError, Loaded};
use gatuno_core::{Ask, BookId, ChapterId, RequestScope};

use crate::domain::{Library, PortFuture};

/// Reads the book and its chapters through [`Content`].
#[derive(Debug, Clone)]
pub struct ContentLibrary {
    content: Arc<Content>,
}

impl ContentLibrary {
    /// The port over `content`.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }
}

impl Library for ContentLibrary {
    fn book<'port>(
        &'port self,
        book: &'port BookId,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>> {
        Box::pin(self.content.book_details_asking(book, ask))
    }

    fn chapters<'port>(
        &'port self,
        query: &'port ChapterQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<ChapterPage>, ContentError>> {
        Box::pin(self.content.chapters_asking(query, ask))
    }

    fn chapter<'port>(
        &'port self,
        chapter: &'port ChapterId,
    ) -> PortFuture<'port, Result<Loaded<Chapter>, ContentError>> {
        Box::pin(chapter_in(&self.content, chapter))
    }

    fn chapters_by_ids<'port>(
        &'port self,
        ids: &'port [ChapterId],
    ) -> PortFuture<'port, Result<Vec<Chapter>, ContentError>> {
        Box::pin(many_in(&self.content, ids))
    }

    fn cached_chapter(&self, chapter: &ChapterId) -> Option<Chapter> {
        // A cache that cannot be read counts as nothing cached.
        self.content.chapter(chapter).unwrap_or(None)
    }

    fn chosen_language(&self, book: &BookId) -> Option<String> {
        self.content.chosen_language(book).unwrap_or_default()
    }

    fn choose_language(&self, scope: &RequestScope, choice: (&BookId, Option<&str>)) {
        // The cache logs why; the screen shows what was chosen until it is left.
        self.content
            .choose_language(scope, choice)
            .unwrap_or_default();
    }
}

async fn chapter_in(
    content: &Content,
    chapter: &ChapterId,
) -> Result<Loaded<Chapter>, ContentError> {
    let found = content.chapter_manifest(chapter).await?;
    Ok(Loaded {
        value: found.value.chapter,
        origin: found.origin,
    })
}

/// The most chapters one request asks for.
const BATCH: usize = 100;

async fn many_in(content: &Content, ids: &[ChapterId]) -> Result<Vec<Chapter>, ContentError> {
    let mut found = Vec::new();
    for some in ids.chunks(BATCH) {
        found.extend(content.chapters_by_ids(some).await?);
    }
    Ok(found)
}
