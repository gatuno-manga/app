//! The chapter port. `adapters` implements it over the HTTP client and the store.

use std::fmt;
use std::time::Duration;

use gatuno_core::{Ask, BookId, ChapterId, RequestScope};

use crate::domain::chapter::{Chapter, ChapterPage, ChapterQuery, Manifest};
use crate::domain::error::{CacheError, ContentError, ManifestFailure};
use crate::domain::page::Loaded;
use crate::domain::ports::PortFuture;

/// The chapters on the server and in the cache.
pub trait ChapterRepository: Send + Sync + fmt::Debug {
    /// Fetches a page of a book's chapter list and caches it; when the server does not answer,
    /// answers from the cached list of the book, or [`ContentError::Offline`] when the book's
    /// list was never opened. The cached list is what the device saw, possibly one page or one
    /// language of it, so its absent `next_cursor` is not the end of the book. Nothing is
    /// cached when the book is not. A chapter the server scrapes again stays ready when this
    /// device has its content, and a chapter the answer does not say the read mark of stays read
    /// when an earlier list said so.
    fn list<'port>(
        &'port self,
        query: &'port ChapterQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<ChapterPage>, ContentError>>;

    /// Fetches the manifest of a chapter and caches it; when the server does not answer,
    /// answers the cached one. Nothing is cached when the chapter's book is not, and an answer
    /// with no content does not replace a cached one that has some.
    fn manifest<'port>(
        &'port self,
        chapter: &'port ChapterId,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Manifest>, ContentError>>;

    /// One attempt to fetch the manifest of a chapter from the server, for a download: no
    /// fallback to the cache, no retry, and `receive` as the time the server has to answer. It
    /// is cached when the attempt gives one, as [`ChapterRepository::manifest`] does.
    fn fetch_manifest<'port>(
        &'port self,
        chapter: &'port ChapterId,
        receive: Duration,
    ) -> PortFuture<'port, Result<Manifest, ManifestFailure>>;

    /// Asks the server for the chapters of `ids` in one request, `POST /chapters/batch/data`, and
    /// caches the ones whose book is cached. The server leaves out what the reader may not see and
    /// what it does not have. There is no fallback to the cache: the caller reads that first.
    fn fetch_many<'port>(
        &'port self,
        ids: &'port [ChapterId],
    ) -> PortFuture<'port, Result<Vec<Chapter>, ContentError>>;

    /// The cached chapter, with no call to the server.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn cached(&self, chapter: &ChapterId) -> Result<Option<Chapter>, CacheError>;

    /// The cached chapters of a book, ascending by index.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn cached_of_book(&self, book: &BookId) -> Result<Vec<Chapter>, CacheError>;

    /// The language the user of the session chose to see of `book` (#1044); none is every
    /// language.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn language(&self, book: &BookId) -> Result<Option<String>, CacheError>;

    /// Keeps the choice of `scope`'s user for a book, none for every language. It does nothing
    /// when the session has moved on from `scope`.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn keep_language(
        &self,
        scope: &RequestScope,
        choice: (&BookId, Option<&str>),
    ) -> Result<(), CacheError>;

    /// The cached manifest of a chapter.
    ///
    /// # Errors
    /// [`CacheError`] when the store could not answer.
    fn cached_manifest(&self, chapter: &ChapterId) -> Result<Option<Manifest>, CacheError>;
}
