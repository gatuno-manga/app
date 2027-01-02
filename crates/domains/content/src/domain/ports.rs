//! The port of the crate. `adapters` implements it over the HTTP client and the store.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_core::{Ask, BookId};

use crate::domain::book::{Book, BookFace};
use crate::domain::error::{CacheError, ContentError};
use crate::domain::page::{BookPage, Loaded};
use crate::domain::query::ListQuery;

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// The books on the server and in the cache.
pub trait BookRepository: Send + Sync + fmt::Debug {
    /// Fetches a page and caches its books; when the server does not answer, or is known not to
    /// (see [`Ask`]), answers from the books this device has seen, with local totals.
    fn list<'port>(
        &'port self,
        query: &'port ListQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<BookPage>, ContentError>>;

    /// Fetches the books of `ids`, at least one, in one request and caches them; when the server
    /// does not answer, answers the cached ones of them. Both in the order of `ids`.
    fn by_ids<'port>(
        &'port self,
        ids: &'port [BookId],
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Vec<Book>>, ContentError>>;

    /// Fetches a book and caches it; when the server does not answer, answers the cached copy.
    fn details<'port>(
        &'port self,
        book: &'port BookId,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>>;

    /// The cached book, with no call to the server.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn cached(&self, book: &BookId) -> Result<Option<Book>, CacheError>;

    /// The page of the cached books that answers `query`, with no call to the server; `None` when
    /// no book is cached.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn saved(&self, query: &ListQuery) -> Result<Option<BookPage>, CacheError>;

    /// What a list shows of the cached ones of `books`, in no order, with no call to the server.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn faces(&self, books: &[BookId]) -> Result<Vec<BookFace>, CacheError> {
        let found = books.iter().map(|book| self.cached(book));
        let found = found.collect::<Result<Vec<_>, _>>()?;
        Ok(found.into_iter().flatten().map(BookFace::from).collect())
    }
}
