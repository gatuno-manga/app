//! The chapters of `content`, paged for a whole-book download.

use std::sync::Arc;

use gatuno_content::{Chapter, ChapterQuery, Content, ContentError, ScrapingStatus};
use gatuno_core::{Ask, BookId, ChapterId};

use crate::domain::{
    Catalog, CatalogError, CatalogPage, Listed, PortFuture, Readiness, StoreFailure,
};

/// The chapter list and the chapter cache of `content`.
#[derive(Debug, Clone)]
pub struct ContentCatalog {
    content: Arc<Content>,
}

impl ContentCatalog {
    /// The catalog over the content object.
    #[must_use]
    pub const fn new(content: Arc<Content>) -> Self {
        Self { content }
    }

    async fn read(&self, book: &BookId, cursor: Option<&str>) -> Result<CatalogPage, CatalogError> {
        let mut query = ChapterQuery::new(book.clone());
        query.cursor = cursor.map(str::to_owned);
        // A saved list can be a part of the book, so it is not asked for.
        let asked = self.content.chapters_asking(&query, Ask::ServerOnly);
        Ok(page_of(asked.await.map_err(refused)?.value))
    }

    async fn count(&self, book: &BookId) -> Option<u32> {
        let asked = self.content.book_details_asking(book, Ask::ServerOnly);
        asked.await.ok()?.value.total_chapters
    }
}

fn page_of(page: gatuno_content::ChapterPage) -> CatalogPage {
    CatalogPage {
        chapters: page.chapters.into_iter().map(entry).collect(),
        next: page.next_cursor,
    }
}

fn entry(chapter: Chapter) -> Listed {
    Listed {
        readiness: match chapter.status {
            // The list says nothing of a chapter that was never scraped: its content is there.
            Some(ScrapingStatus::Ready) | None => Readiness::Ready,
            Some(ScrapingStatus::Processing | ScrapingStatus::Failed) => Readiness::Pending,
        },
        chapter: chapter.chapter_id,
        language: Some(chapter.language_code),
    }
}

const fn refused(error: ContentError) -> CatalogError {
    match error {
        ContentError::Offline => CatalogError::NeedsConnection,
        ContentError::Failed(code) => CatalogError::Failed(code),
    }
}

impl Catalog for ContentCatalog {
    fn book_of(&self, chapter: &ChapterId) -> Result<Option<BookId>, StoreFailure> {
        let found = self.content.chapter(chapter).map_err(|_| StoreFailure)?;
        Ok(found.map(|each| each.book_id))
    }

    fn chosen_language(&self, book: &BookId) -> Result<Option<String>, StoreFailure> {
        self.content.chosen_language(book).map_err(|_| StoreFailure)
    }

    fn language_of(&self, chapter: &ChapterId) -> Result<Option<String>, StoreFailure> {
        let found = self.content.chapter(chapter).map_err(|_| StoreFailure)?;
        Ok(found.map(|each| each.language_code))
    }

    fn knows_book(&self, book: &BookId) -> Result<bool, StoreFailure> {
        let found = self.content.book(book).map_err(|_| StoreFailure)?;
        Ok(found.is_some())
    }

    fn page<'port>(
        &'port self,
        book: &'port BookId,
        cursor: Option<&'port str>,
    ) -> PortFuture<'port, Result<CatalogPage, CatalogError>> {
        Box::pin(self.read(book, cursor))
    }

    fn stated<'port>(&'port self, book: &'port BookId) -> PortFuture<'port, Option<u32>> {
        Box::pin(self.count(book))
    }
}
