//! The port of the crate. `adapters` implements it over the HTTP client and the store.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_core::BookId;

use crate::domain::book::Book;
use crate::domain::error::{CacheError, ContentError};
use crate::domain::page::{BookPage, Loaded};
use crate::domain::query::ListQuery;

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// The books on the server and in the cache.
pub trait BookRepository: Send + Sync + fmt::Debug {
    /// Fetches a page and caches its books; when the server cannot be reached, answers from the
    /// books this device has seen, with local totals.
    fn list<'port>(
        &'port self,
        query: &'port ListQuery,
    ) -> PortFuture<'port, Result<Loaded<BookPage>, ContentError>>;

    /// Fetches a book and caches it; when the server cannot be reached, answers the cached
    /// copy.
    fn details<'port>(
        &'port self,
        book: &'port BookId,
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>>;

    /// The cached book, with no call to the server.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn cached(&self, book: &BookId) -> Result<Option<Book>, CacheError>;
}
