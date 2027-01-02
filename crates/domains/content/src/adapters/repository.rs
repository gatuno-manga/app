//! The repository port over the HTTP client and the cached books: `GET /books` and
//! `GET /books/:id` through the read-through helper of the store.

use std::sync::Arc;

use gatuno_core::{Ask, BookId, ErrorCode, Waiting};
use gatuno_http::{Http, HttpError, endpoint};
use gatuno_session::Session;
use gatuno_store::{Database, HasErrorCode, Read, ReadError, Source, read_through};

use super::cache::Cache;
use super::request::{ids_target, list_target};
use super::wire;
use crate::domain::{
    Book, BookFace, BookPage, BookRepository, CacheError, ContentError, ListQuery, Loaded, Origin,
    PortFuture,
};

/// The book endpoints of the server and the cached books.
#[derive(Debug, Clone)]
pub struct ServerBooks {
    http: Arc<Http>,
    cache: Cache,
}

/// A failed request, as the read-through helper wants it: with its shared code.
#[derive(Debug, Clone, Copy)]
pub(super) struct Failure(pub(super) HttpError);

impl HasErrorCode for Failure {
    fn error_code(&self) -> ErrorCode {
        self.0.code()
    }
}

impl ServerBooks {
    /// The repository over the client, and over the store and the session a write is checked
    /// against.
    #[must_use]
    pub const fn new(http: Arc<Http>, database: Arc<Database>, session: Arc<Session>) -> Self {
        Self {
            http,
            cache: Cache::new(database, session),
        }
    }

    async fn fetch_page(&self, query: &ListQuery, waiting: Waiting) -> Result<BookPage, Failure> {
        let target = list_target(endpoint::BOOKS, query);
        let request = self.http.get(&target).waiting(waiting);
        let reply = request.send().await.map_err(Failure)?;
        wire::page(reply.body(), query).ok_or(Failure(HttpError::Malformed))
    }

    async fn fetch_book(&self, book: &BookId, waiting: Waiting) -> Result<Book, Failure> {
        let target = format!("{}/{book}", endpoint::BOOKS);
        let request = self.http.get(&target).waiting(waiting);
        let reply = request.send().await.map_err(Failure)?;
        wire::details(reply.body())
            .filter(|found| found.book_id == *book)
            .ok_or(Failure(HttpError::Malformed))
    }

    /// The books of `ids` the server lets the user see, in the order of `ids`: it answers them in
    /// an order of its own.
    async fn fetch_by_ids(&self, ids: &[BookId], waiting: Waiting) -> Result<Vec<Book>, Failure> {
        let target = ids_target(endpoint::BOOKS, ids);
        let request = self.http.get(&target).waiting(waiting);
        let reply = request.send().await.map_err(Failure)?;
        let books = wire::listed(reply.body()).ok_or(Failure(HttpError::Malformed))?;
        let found = |wanted: &BookId| books.iter().find(|book| book.book_id == *wanted).cloned();
        Ok(ids.iter().filter_map(found).collect())
    }

    async fn load_page(
        &self,
        query: &ListQuery,
        ask: Ask,
    ) -> Result<Loaded<BookPage>, ContentError> {
        let request = self.cache.request();
        let scope = request.scope.clone();
        let read = read_through(
            (&*self.http, ask),
            |waiting| self.fetch_page(query, waiting),
            (
                // A cache that cannot be read counts as nothing cached.
                || Ok(self.cache.page_for(&scope, query).unwrap_or(None)),
                // A write that fails is logged by the cache; the page is still good.
                |page| self.cache.store_page(&request, page).or(Ok(())),
            ),
        )
        .await;
        something_of(query, loaded(read)?)
    }

    async fn load_by_ids(
        &self,
        ids: &[BookId],
        ask: Ask,
    ) -> Result<Loaded<Vec<Book>>, ContentError> {
        let request = self.cache.request();
        let scope = request.scope.clone();
        let read = read_through(
            (&*self.http, ask),
            |waiting| self.fetch_by_ids(ids, waiting),
            (
                || Ok(self.cache.books_for(&scope, ids).unwrap_or(None)),
                |books| self.cache.store_listed(&request, books).or(Ok(())),
            ),
        )
        .await;
        loaded(read)
    }

    async fn load_book(&self, book: &BookId, ask: Ask) -> Result<Loaded<Book>, ContentError> {
        let request = self.cache.request();
        let scope = request.scope.clone();
        let read = read_through(
            (&*self.http, ask),
            |waiting| self.fetch_book(book, waiting),
            (
                || Ok(self.cache.book_for(&scope, book).unwrap_or(None)),
                |book| self.cache.store_book(&request, book).or(Ok(())),
            ),
        )
        .await;
        let mut answer = loaded(read)?;
        answer.value = self.cache.with_stored_cover(&scope, answer.value);
        Ok(answer)
    }
}

impl BookRepository for ServerBooks {
    fn list<'port>(
        &'port self,
        query: &'port ListQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<BookPage>, ContentError>> {
        Box::pin(self.load_page(query, ask))
    }

    fn by_ids<'port>(
        &'port self,
        ids: &'port [BookId],
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Vec<Book>>, ContentError>> {
        Box::pin(self.load_by_ids(ids, ask))
    }

    fn details<'port>(
        &'port self,
        book: &'port BookId,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Book>, ContentError>> {
        Box::pin(self.load_book(book, ask))
    }

    fn saved(&self, query: &ListQuery) -> Result<Option<BookPage>, CacheError> {
        self.cache.page_for(&self.cache.scope(), query)
    }

    fn cached(&self, book: &BookId) -> Result<Option<Book>, CacheError> {
        self.cache.read_book(book)
    }

    fn faces(&self, books: &[BookId]) -> Result<Vec<BookFace>, CacheError> {
        self.cache.faces(books)
    }
}

/// `found`, unless no saved book is of `query`: there is then nothing to show in place of "too
/// many requests".
fn something_of(
    query: &ListQuery,
    found: Loaded<BookPage>,
) -> Result<Loaded<BookPage>, ContentError> {
    let nothing = found.origin == Origin::Limited && found.value.books.is_empty();
    if nothing && query.page == 1 {
        return Err(ContentError::Failed(ErrorCode::TooManyRequests));
    }
    Ok(found)
}

/// What the helper answered, as the port says it.
pub(super) fn loaded<T>(
    read: Result<Read<T>, ReadError<Failure>>,
) -> Result<Loaded<T>, ContentError> {
    match read {
        Ok(read) => Ok(Loaded {
            value: read.value,
            origin: origin_of(read.source),
        }),
        Err(ReadError::Offline) => Err(ContentError::Offline),
        Err(ReadError::Failed(failure)) => Err(ContentError::Failed(failure.0.code())),
    }
}

const fn origin_of(source: Source) -> Origin {
    match source {
        Source::Network => Origin::Server,
        Source::Cache => Origin::Cache,
        Source::Limited => Origin::Limited,
    }
}
