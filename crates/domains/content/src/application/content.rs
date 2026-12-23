//! The content object: the list, the details and the read API of books.

use std::sync::Arc;

use gatuno_core::BookId;

use crate::domain::{
    Book, BookPage, BookRepository, CacheError, ChapterRepository, ContentError, ListQuery, Loaded,
};

/// The cached books, read network first.
#[derive(Debug, Clone)]
pub struct Content {
    pub(super) books: Arc<dyn BookRepository>,
    pub(super) chapters: Arc<dyn ChapterRepository>,
}

impl Content {
    /// The object over the repositories.
    #[must_use]
    pub fn new(books: Arc<dyn BookRepository>, chapters: Arc<dyn ChapterRepository>) -> Self {
        Self { books, chapters }
    }

    /// One page of the list (`BOOK-C1`), fetched and cached; offline, the books this device has
    /// seen that match the query, with local totals (`BOOK-O1`).
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and no book was ever cached; [`ContentError::Failed`]
    /// for any other failure, which is never replaced by cached data.
    pub async fn books(&self, query: &ListQuery) -> Result<Loaded<BookPage>, ContentError> {
        self.books.list(query).await
    }

    /// The details of a book, fetched and cached; offline, the copy of a book this device
    /// opened.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and the book was never cached (`BOOK-O7`);
    /// [`ContentError::Failed`] for any other failure.
    pub async fn book_details(&self, book: &BookId) -> Result<Loaded<Book>, ContentError> {
        self.books.details(book).await
    }

    /// The public read API: a book by id from the cache, with no network call. `None` when this
    /// device never saw the book.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn book(&self, book: &BookId) -> Result<Option<Book>, CacheError> {
        self.books.cached(book)
    }
}
