//! The history of `progress` and what `content` has of its books and chapters.

use std::sync::Arc;

use gatuno_content::{BookFace, Chapter, Content, ContentError, Loaded};
use gatuno_core::{Ask, BookId, ChapterId};
use gatuno_progress::{HistoryPage, HistoryQuery, Progress, ProgressError, UserKey, Zone};

use super::positions::SaveWatch;
use crate::domain::{Covers, Face, Facts, Found, History, Missing, PortFuture, Span, Watcher};

/// The history port over [`Progress`].
#[derive(Debug, Clone)]
pub struct StoredHistory {
    progress: Arc<Progress>,
}

impl StoredHistory {
    /// The port over `progress`.
    #[must_use]
    pub const fn new(progress: Arc<Progress>) -> Self {
        Self { progress }
    }
}

/// Reads the store off the async threads.
async fn page(
    progress: Arc<Progress>,
    user: UserKey,
    query: HistoryQuery,
) -> Result<HistoryPage, ProgressError> {
    let read = tokio::task::spawn_blocking(move || progress.history(&user, query));
    read.await.unwrap_or(Err(ProgressError))
}

impl History for StoredHistory {
    fn read<'port>(
        &'port self,
        user: &'port UserKey,
        span: Span,
    ) -> PortFuture<'port, Result<HistoryPage, ProgressError>> {
        let query = HistoryQuery {
            before: span.before,
            wanted: span.wanted,
            zone: Zone::Device,
        };
        Box::pin(page(Arc::clone(&self.progress), user.clone(), query))
    }

    fn watch(&self) -> Watcher<()> {
        Box::new(SaveWatch(self.progress.changes()))
    }
}

/// The covers port over [`Content`].
#[derive(Debug, Clone)]
pub struct ContentCovers {
    content: Arc<Content>,
}

impl ContentCovers {
    /// The port over `content`.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }

    async fn books(&self, ids: &[BookId]) -> Result<Loaded<Found>, ContentError> {
        let loaded = self.content.books_by_ids(ids, Ask::Saved).await?;
        let faces = loaded.value.into_iter().map(BookFace::from);
        Ok(Loaded {
            value: Found {
                books: faces.map(face).collect(),
                ..Found::default()
            },
            origin: loaded.origin,
        })
    }

    async fn chapters(&self, ids: &[ChapterId]) -> Result<Found, ContentError> {
        let chapters = self.content.chapters_by_ids(ids).await?;
        Ok(Found {
            chapters: chapters.iter().map(facts).collect(),
            ..Found::default()
        })
    }
}

fn face(book: BookFace) -> (BookId, Face) {
    let face = Face {
        title: book.title,
        cover: book.cover,
    };
    (book.book_id, face)
}

fn facts(chapter: &Chapter) -> (ChapterId, Facts) {
    let facts = Facts {
        number: chapter.index,
        kind: chapter.kind,
    };
    (chapter.chapter_id.clone(), facts)
}

/// Reads the store off the async threads.
async fn off_thread(content: Arc<Content>, ids: Missing) -> Found {
    let read = tokio::task::spawn_blocking(move || stored(&content, &ids));
    read.await.unwrap_or_default()
}

/// A store that cannot be read counts as nothing saved.
fn stored(content: &Content, ids: &Missing) -> Found {
    let books = content.faces(&ids.books).unwrap_or_default();
    let chapters = ids
        .chapters
        .iter()
        .filter_map(|each| content.chapter(each).ok().flatten());
    Found {
        books: books.into_iter().map(face).collect(),
        chapters: chapters.map(|each| facts(&each)).collect(),
    }
}

impl Covers for ContentCovers {
    fn stored(&self, ids: Missing) -> PortFuture<'_, Found> {
        Box::pin(off_thread(Arc::clone(&self.content), ids))
    }

    fn ask_books<'port>(
        &'port self,
        ids: &'port [BookId],
    ) -> PortFuture<'port, Result<Loaded<Found>, ContentError>> {
        Box::pin(self.books(ids))
    }

    fn ask_chapters<'port>(
        &'port self,
        ids: &'port [ChapterId],
    ) -> PortFuture<'port, Result<Found, ContentError>> {
        Box::pin(self.chapters(ids))
    }
}
