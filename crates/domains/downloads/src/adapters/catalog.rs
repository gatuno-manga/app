//! The chapters of `content`, paged for a whole-book download.

use std::sync::Arc;

use gatuno_content::{ChapterQuery, Content, ContentError, Origin};
use gatuno_core::{BookId, ChapterId};

use crate::domain::{Catalog, CatalogError, CatalogPage, PortFuture, StoreFailure};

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
        let loaded = self.content.chapters(&query).await.map_err(refused)?;
        match loaded.origin {
            Origin::Cache => Err(CatalogError::NeedsConnection),
            Origin::Server => Ok(page_of(loaded.value)),
        }
    }
}

fn page_of(page: gatuno_content::ChapterPage) -> CatalogPage {
    CatalogPage {
        chapters: page
            .chapters
            .into_iter()
            .map(|each| each.chapter_id)
            .collect(),
        next: page.next_cursor,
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
}
