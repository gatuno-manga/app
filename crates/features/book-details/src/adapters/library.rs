//! The port over `content`.

use std::sync::Arc;

use gatuno_content::{
    Book, Chapter, ChapterPage, ChapterQuery, Content, ContentError, Loaded, Neighbours,
};
use gatuno_core::{BookId, ChapterId};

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
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>> {
        Box::pin(self.content.book_details(book))
    }

    fn chapters<'port>(
        &'port self,
        query: &'port ChapterQuery,
    ) -> PortFuture<'port, Result<Loaded<ChapterPage>, ContentError>> {
        Box::pin(self.content.chapters(query))
    }

    fn neighbours<'port>(
        &'port self,
        chapter: &'port ChapterId,
    ) -> PortFuture<'port, Result<Option<Neighbours>, ContentError>> {
        Box::pin(neighbours_in(&self.content, chapter))
    }

    fn cached_chapter(&self, chapter: &ChapterId) -> Option<Chapter> {
        // A cache that cannot be read counts as nothing cached.
        self.content.chapter(chapter).unwrap_or(None)
    }
}

async fn neighbours_in(
    content: &Content,
    chapter: &ChapterId,
) -> Result<Option<Neighbours>, ContentError> {
    let found = content.chapter_manifest(chapter).await?;
    Ok(found.value.chapter.neighbours)
}
