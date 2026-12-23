//! The content object: the list, the details and the read API of books.

use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_preferences::{SensitiveContent, Settings, Watch};

use super::rule;
use crate::domain::{
    Book, BookPage, BookRepository, CacheError, ChapterRepository, ContentError, ListQuery, Loaded,
};

/// The cached books, read network first. The rule on sensitive content applies to every list;
/// a book read by its id is exempt.
#[derive(Debug, Clone)]
pub struct Content {
    pub(super) books: Arc<dyn BookRepository>,
    pub(super) chapters: Arc<dyn ChapterRepository>,
    settings: Arc<Settings>,
}

impl Content {
    /// The object over the repositories, and over the settings whose sensitive-content value the
    /// list rule follows.
    #[must_use]
    pub const fn new(
        books: Arc<dyn BookRepository>,
        chapters: Arc<dyn ChapterRepository>,
        settings: Arc<Settings>,
    ) -> Self {
        Self {
            books,
            chapters,
            settings,
        }
    }

    /// One page of the list (`BOOK-C1`), fetched and cached; offline, the books this device has
    /// seen that match the query, with local totals (`BOOK-O1`).
    ///
    /// With the sensitive-content value at hidden, the query asks for `Safe` books only, whatever
    /// its own filter says, on the server and in the cache alike (`BOOK-C9`).
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and no book was ever cached; [`ContentError::Failed`]
    /// for any other failure, which is never replaced by cached data.
    pub async fn books(&self, query: &ListQuery) -> Result<Loaded<BookPage>, ContentError> {
        let ruled = rule::apply(query, self.settings.sensitive_content().get());
        self.books.list(&ruled).await
    }

    /// The sensitive-content value the list rule follows: the current one, and the next when it
    /// changes. A caller that holds a list reloads it on a change.
    #[must_use]
    pub fn sensitive_content(&self) -> Watch<SensitiveContent> {
        self.settings.sensitive_content().subscribe()
    }

    /// The details of a book (exempt from the sensitive-content rule), fetched and cached;
    /// offline, the copy of a book this device opened.
    ///
    /// # Errors
    /// [`ContentError::Offline`] when offline and the book was never cached (`BOOK-O7`);
    /// [`ContentError::Failed`] for any other failure.
    pub async fn book_details(&self, book: &BookId) -> Result<Loaded<Book>, ContentError> {
        self.books.details(book).await
    }

    /// The public read API (exempt from the sensitive-content rule, so continue reading can use
    /// it): a book by id from the cache, with no network call. `None` when this
    /// device never saw the book.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    pub fn book(&self, book: &BookId) -> Result<Option<Book>, CacheError> {
        self.books.cached(book)
    }
}
