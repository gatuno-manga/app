//! The chapter port over the HTTP client and the cached chapters: `GET /books/:id/chapters` and
//! `GET /chapters/:id` through the read-through helper of the store.

use std::sync::Arc;
use std::time::Duration;

use gatuno_core::{Ask, BookId, ChapterId, RequestScope, Waiting};
use gatuno_http::{Http, HttpError, endpoint};
use gatuno_session::Session;
use gatuno_store::{Database, read_through};

use super::chapter_cache::ChapterCache;
use super::chapter_rows::Listing;
use super::chapter_wire as wire;
use super::repository::{Failure, loaded};
use super::request::encode;
use crate::domain::{
    CacheError, Chapter, ChapterPage, ChapterQuery, ChapterRepository, ContentError, Loaded,
    Manifest, ManifestFailure, PortFuture,
};

/// How long a request with no body, or a short one, may take to go out.
const SEND_TIMEOUT: Duration = Duration::from_secs(1);

/// How long the server has to answer for several chapters, which carry their pages and texts.
const BATCH_RECEIVE_TIMEOUT: Duration = Duration::from_secs(30);

/// The chapter endpoints of the server and the cached chapters.
#[derive(Debug, Clone)]
pub struct ServerChapters {
    http: Arc<Http>,
    cache: ChapterCache,
}

impl ServerChapters {
    /// The repository over the client, and over the store and the session a write is checked
    /// against.
    #[must_use]
    pub const fn new(http: Arc<Http>, database: Arc<Database>, session: Arc<Session>) -> Self {
        Self {
            http,
            cache: ChapterCache::new(database, session),
        }
    }

    async fn fetch_page(
        &self,
        query: &ChapterQuery,
        waiting: Waiting,
    ) -> Result<ChapterPage, Failure> {
        let target = list_target(query);
        let request = self.http.get(&target).waiting(waiting);
        let reply = request.send().await.map_err(Failure)?;
        wire::page(reply.body(), &query.book).ok_or(Failure(HttpError::Malformed))
    }

    async fn fetch_manifest(
        &self,
        chapter: &ChapterId,
        waiting: Waiting,
    ) -> Result<Manifest, Failure> {
        let target = format!("{}/{chapter}", endpoint::CHAPTERS);
        let request = self.http.get(&target).waiting(waiting);
        let reply = request.send().await.map_err(Failure)?;
        wire::manifest(reply.body())
            .filter(|found| found.chapter.chapter_id == *chapter)
            .ok_or(Failure(HttpError::Malformed))
    }

    async fn attempt(
        &self,
        chapter: &ChapterId,
        receive: Duration,
    ) -> Result<Manifest, ManifestFailure> {
        let scope = self.cache.scope();
        let target = format!("{}/{chapter}", endpoint::CHAPTERS);
        let request = self.http.get(&target).timeouts(SEND_TIMEOUT, receive);
        // The downloads wait for all of their requests together (#945).
        let reply = request.once().send().await.map_err(refusal)?;
        let manifest = wire::manifest(reply.body())
            .filter(|found| found.chapter.chapter_id == *chapter)
            .ok_or(refusal(HttpError::Malformed))?;
        // A cache that cannot be written does not fail the download: the manifest is good.
        self.cache.store_manifest(&scope, &manifest).unwrap_or(());
        Ok(manifest)
    }

    async fn many(&self, ids: &[ChapterId]) -> Result<Vec<Chapter>, ContentError> {
        let scope = self.cache.scope();
        let chapters: Vec<&str> = ids.iter().map(ChapterId::as_str).collect();
        let body = serde_json::to_vec(&chapters).map_err(|_| failed(HttpError::Malformed))?;
        let request = self
            .http
            .post(endpoint::CHAPTERS_BATCH_DATA)
            .header("content-type", "application/json")
            .body(body)
            .timeouts(SEND_TIMEOUT, BATCH_RECEIVE_TIMEOUT)
            .reading();
        let reply = request.send().await.map_err(failed)?;
        let found = wire::batch(reply.body()).ok_or_else(|| failed(HttpError::Malformed))?;
        // A cache that cannot be written is logged by it; the answer is still good.
        self.cache.store_many(&scope, &found).unwrap_or(());
        Ok(found)
    }

    async fn load_page(
        &self,
        query: &ChapterQuery,
        ask: Ask,
    ) -> Result<Loaded<ChapterPage>, ContentError> {
        let cache = &self.cache;
        let scope = cache.scope();
        let store = |page: &ChapterPage| cache.store_page(&scope, &Listing::new(query, page));
        let read = read_through(
            (&*self.http, ask),
            |waiting| self.fetch_page(query, waiting),
            (
                // A cache that cannot be read counts as nothing cached.
                || Ok(cache.page_for(&scope, query).unwrap_or(None)),
                // A write that fails is logged by the cache; the page is still good.
                |page| store(page).or(Ok(())),
            ),
        )
        .await;
        loaded(read).map(|found| Loaded {
            value: cache.keeping_read(
                &scope,
                (&query.book, cache.keeping_open(&scope, found.value)),
            ),
            origin: found.origin,
        })
    }

    async fn load_manifest(
        &self,
        chapter: &ChapterId,
        ask: Ask,
    ) -> Result<Loaded<Manifest>, ContentError> {
        let scope = self.cache.scope();
        let read = read_through(
            (&*self.http, ask),
            |waiting| self.fetch_manifest(chapter, waiting),
            (
                || Ok(self.cache.manifest_for(&scope, chapter).unwrap_or(None)),
                |manifest| self.cache.store_manifest(&scope, manifest).or(Ok(())),
            ),
        )
        .await;
        loaded(read)
    }
}

/// What a failed request of several chapters says.
const fn failed(error: HttpError) -> ContentError {
    match error {
        HttpError::Offline => ContentError::Offline,
        other => ContentError::Failed(other.code()),
    }
}

/// What a failed request of a manifest says to a download.
const fn refusal(error: HttpError) -> ManifestFailure {
    match error {
        HttpError::Offline => ManifestFailure::Offline,
        HttpError::Transient => ManifestFailure::TimedOut,
        HttpError::Status {
            status: 429, wait, ..
        } => ManifestFailure::TooMany(wait),
        HttpError::Status {
            status: 502..=504, ..
        } => ManifestFailure::Busy,
        HttpError::Status { status: 404, .. } => ManifestFailure::NotFound,
        HttpError::SessionEnded | HttpError::Stale => ManifestFailure::SessionEnded,
        other => ManifestFailure::Failed(other.code()),
    }
}

/// The path and the query of `GET /books/:id/chapters` for `query`.
fn list_target(query: &ChapterQuery) -> String {
    let mut target = format!(
        "{}/{}/chapters?limit={}&order={}",
        endpoint::BOOKS,
        query.book,
        query.limit,
        query.order.name()
    );
    if let Some(cursor) = query.cursor.as_deref().filter(|text| !text.is_empty()) {
        target.push_str("&cursor=");
        target.push_str(&encode(cursor));
    }
    if let Some(code) = query.language_code.as_deref() {
        target.push_str("&languageCode=");
        target.push_str(&encode(code));
    }
    target
}

impl ChapterRepository for ServerChapters {
    fn list<'port>(
        &'port self,
        query: &'port ChapterQuery,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<ChapterPage>, ContentError>> {
        Box::pin(self.load_page(query, ask))
    }

    fn manifest<'port>(
        &'port self,
        chapter: &'port ChapterId,
        ask: Ask,
    ) -> PortFuture<'port, Result<Loaded<Manifest>, ContentError>> {
        Box::pin(self.load_manifest(chapter, ask))
    }

    fn fetch_manifest<'port>(
        &'port self,
        chapter: &'port ChapterId,
        receive: Duration,
    ) -> PortFuture<'port, Result<Manifest, ManifestFailure>> {
        Box::pin(self.attempt(chapter, receive))
    }

    fn fetch_many<'port>(
        &'port self,
        ids: &'port [ChapterId],
    ) -> PortFuture<'port, Result<Vec<Chapter>, ContentError>> {
        Box::pin(self.many(ids))
    }

    fn cached(&self, chapter: &ChapterId) -> Result<Option<Chapter>, CacheError> {
        self.cache.read_chapter(chapter)
    }

    fn cached_of_book(&self, book: &BookId) -> Result<Vec<Chapter>, CacheError> {
        self.cache.read_book(book)
    }

    fn language(&self, book: &BookId) -> Result<Option<String>, CacheError> {
        self.cache.language(book)
    }

    fn keep_language(
        &self,
        scope: &RequestScope,
        choice: (&BookId, Option<&str>),
    ) -> Result<(), CacheError> {
        self.cache.keep_language(scope, choice)
    }

    fn cached_manifest(&self, chapter: &ChapterId) -> Result<Option<Manifest>, CacheError> {
        self.cache.read_manifest(chapter)
    }
}

#[cfg(test)]
mod tests {
    use gatuno_core::BookId;

    use super::list_target;
    use crate::domain::{ChapterQuery, Order};

    const BOOK: &str = "123e4567-e89b-12d3-a456-426614174001";

    #[test]
    fn the_first_page_asks_for_the_servers_default_size_ascending() {
        let query = ChapterQuery::new(BookId::new(BOOK).expect("id"));
        assert_eq!(
            list_target(&query),
            format!("/books/{BOOK}/chapters?limit=200&order=ASC")
        );
    }

    #[test]
    fn a_cursor_and_a_language_are_encoded() {
        let mut query = ChapterQuery::new(BookId::new(BOOK).expect("id"));
        query.cursor = Some("MTAwLjA=".to_owned());
        query.order = Order::Desc;
        query.language_code = Some("pt-BR".to_owned());
        assert_eq!(
            list_target(&query),
            format!(
                "/books/{BOOK}/chapters?limit=200&order=DESC&cursor=MTAwLjA%3D&languageCode=pt-BR"
            )
        );
    }
}
