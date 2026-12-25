//! The images capability crate: image loading and caching.
//!
//! [`Images::path`] answers with the file of an image, downloading it through `gatuno-http` on a
//! miss. Files live in the cover directory and are indexed in the store. A download is stored
//! only when it is an image of at most [`MAX_FILE_BYTES`]. No request carries credentials: images
//! are in public storage. Unpinned files share
//! [`COVER_CAP_BYTES`] and leave least recently used first.
//!
//! A stored file is a hit only while it has the bytes it was stored with: a file that is gone,
//! empty, cut short or zeroed at its head is a miss, and is downloaded again. A file whose bytes
//! do not decode is dropped by the report of the decoder, once per file.
//!
//! [`Images::page`] does the same for a chapter page read online, in the page-cache directory.
//! The page cache has its own table and its own bound, the smaller of [`PAGE_CAP_BYTES`] and one
//! tenth of the free space of its filesystem, and it is read only while the server answers. The
//! download path and the eviction are the cover store's: both are an `index::Index`.
//!
//! Callers that ask for one image at once share one download. It stops when the last of them
//! is dropped.
//!
//! An image that got no answer may be asked for again after a reconnection, and
//! [`Images::may_ask_again`] says when. Such downloads run at most [`MAX_LIMITED_DOWNLOADS`] at
//! once, so a screen full of them does not ask for all at once.

// The modules are public because the crate lints forbid both `pub(crate)` and an unreachable
// `pub` in a private module; they are hidden from the documentation, and only the items
// re-exported below are the API.
#[doc(hidden)]
pub mod bound;
#[doc(hidden)]
pub mod content;
#[doc(hidden)]
pub mod flight;
#[doc(hidden)]
pub mod index;
#[doc(hidden)]
pub mod unanswered;

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(feature = "test-support")]
use std::sync::atomic::AtomicU64;
use std::time::Duration;

use gatuno_core::{BookId, RequestScope, ServerOrigin};
use gatuno_http::{Http, HttpError, Reachability};
use gatuno_store::{Database, Migration, MigrationSet, Migrations, Tier};
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

use bound::{Bound, FreeSpace};
use flight::{Flights, Route};
use index::{Download, Index, Pinning, Shelf, Stored};
use unanswered::{Attempt, Unanswered, reconnected};

/// The most bytes one image file may have: 20 MiB. The page cache uses the same value.
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

/// The most bytes the unpinned files of the cover store may have together: 200 MB.
pub const COVER_CAP_BYTES: u64 = 200 * 1024 * 1024;

/// The most bytes the page cache may have, however much space is free: 512 MB.
pub const PAGE_CAP_BYTES: u64 = 512 * 1024 * 1024;

/// The most [`Pace::Limited`] pages downloaded at once, and apart from them the most images asked
/// for again after they got no answer. Each holds up to [`MAX_FILE_BYTES`] in
/// memory.
pub const MAX_LIMITED_DOWNLOADS: usize = 4;

/// The time one download that holds a place may take, redirects and body included, so that a host
/// that drips its answer cannot hold a place for ever. The wait for a place does not count.
pub const LIMITED_DEADLINE: Duration = Duration::from_secs(60);

/// The table of the cover store.
const COVER_TABLE: &str = "image_files";

/// The table of the page cache. It has the columns of [`COVER_TABLE`], so one index reads both.
const PAGE_TABLE: &str = "page_files";

const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: "CREATE TABLE image_files (\
                  id INTEGER PRIMARY KEY AUTOINCREMENT, \
                  key TEXT NOT NULL UNIQUE, \
                  source TEXT NOT NULL, \
                  bytes INTEGER NOT NULL, \
                  used INTEGER NOT NULL); \
              CREATE TABLE image_pins (\
                  key TEXT NOT NULL, \
                  owner TEXT NOT NULL, \
                  PRIMARY KEY (key, owner));",
    },
    Migration {
        version: 2,
        sql: "CREATE TABLE page_files (\
                  id INTEGER PRIMARY KEY AUTOINCREMENT, \
                  key TEXT NOT NULL UNIQUE, \
                  source TEXT NOT NULL, \
                  bytes INTEGER NOT NULL, \
                  used INTEGER NOT NULL);",
    },
    // The recency order and the total of each table, so that a hit and an eviction read a
    // few rows whatever the table holds (#668). `MAX(used)` is one seek of the index, and an
    // eviction walks it from the oldest file.
    //
    // The invariant of `image_totals`: the row of a table holds the sum of `bytes` of its
    // rows. The triggers keep it with every insert of a row, every delete and every update
    // of `bytes`, in the transaction of the statement, so a write that is rolled back leaves
    // it as it was. They add to the row and do not create it: when it is not there (a store
    // restored without its rows), the index counts the files and writes it at the next
    // eviction, which every write runs. The index replaces a row with a DELETE and an
    // INSERT, never with `INSERT OR REPLACE`, whose delete fires no trigger.
    Migration {
        version: 3,
        sql: "CREATE INDEX image_files_used ON image_files (used); \
              CREATE INDEX page_files_used ON page_files (used); \
              CREATE TABLE image_totals (\
                  store TEXT PRIMARY KEY NOT NULL, \
                  bytes INTEGER NOT NULL) WITHOUT ROWID; \
              INSERT INTO image_totals (store, bytes) \
                  SELECT 'image_files', COALESCE(SUM(bytes), 0) FROM image_files; \
              INSERT INTO image_totals (store, bytes) \
                  SELECT 'page_files', COALESCE(SUM(bytes), 0) FROM page_files; \
              CREATE TRIGGER image_files_added AFTER INSERT ON image_files BEGIN \
                  UPDATE image_totals SET bytes = bytes + NEW.bytes WHERE store = 'image_files'; END; \
              CREATE TRIGGER image_files_removed AFTER DELETE ON image_files BEGIN \
                  UPDATE image_totals SET bytes = bytes - OLD.bytes WHERE store = 'image_files'; END; \
              CREATE TRIGGER image_files_resized AFTER UPDATE OF bytes ON image_files BEGIN \
                  UPDATE image_totals SET bytes = bytes + NEW.bytes - OLD.bytes \
                  WHERE store = 'image_files'; END; \
              CREATE TRIGGER page_files_added AFTER INSERT ON page_files BEGIN \
                  UPDATE image_totals SET bytes = bytes + NEW.bytes WHERE store = 'page_files'; END; \
              CREATE TRIGGER page_files_removed AFTER DELETE ON page_files BEGIN \
                  UPDATE image_totals SET bytes = bytes - OLD.bytes WHERE store = 'page_files'; END; \
              CREATE TRIGGER page_files_resized AFTER UPDATE OF bytes ON page_files BEGIN \
                  UPDATE image_totals SET bytes = bytes + NEW.bytes - OLD.bytes \
                  WHERE store = 'page_files'; END;",
    },
];

/// The image asked for. A `source` is a path of the server or a full URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImageResource {
    /// The cover of a book. There is one file per book; a new source replaces it.
    Cover {
        /// The book.
        book_id: BookId,
        /// Where the cover is now.
        source: String,
    },
    /// Any other image, such as an avatar or a banner, kept by its source.
    Url {
        /// Where the image is.
        source: String,
    },
}

impl ImageResource {
    fn key(&self) -> String {
        match self {
            Self::Cover { book_id, .. } => cover_key(book_id),
            Self::Url { source } => format!("url:{source}"),
        }
    }

    fn route(&self) -> Route {
        Route::Image {
            key: self.key(),
            source: self.source().to_owned(),
        }
    }

    fn source(&self) -> &str {
        match self {
            Self::Cover { source, .. } | Self::Url { source } => source,
        }
    }
}

fn cover_key(book_id: &BookId) -> String {
    format!("cover:{}", book_id.as_str())
}

/// How the download of a page shares the client with the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// It starts at once: a page of a list the api gave.
    Free,
    /// At most [`MAX_LIMITED_DOWNLOADS`] at once, each for [`LIMITED_DEADLINE`]: an image of a
    /// text, which can name any number of them.
    Limited,
}

/// A page of a chapter read online.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageResource {
    /// The id of the page on its server. With the server origin it is the identity of the
    /// cached file: a new source for the same id is still a hit.
    pub resource_id: String,
    /// Where the page is: a path of the server or a full URL.
    pub source: String,
    /// How its download shares the client with the others.
    pub pace: Pace,
}

/// The key of a page: the SHA-256 of the server origin and the resource id, in hexadecimal.
/// The two are separated by a NUL, which an origin never holds, so no two pairs give one input.
fn page_key(origin: &ServerOrigin, resource_id: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(origin.as_str());
    hasher.update([0]);
    hasher.update(resource_id);
    hex(&hasher.finalize())
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().copied().fold(String::new(), with_byte)
}

/// Writing to a `String` does not fail.
fn with_byte(mut text: String, byte: u8) -> String {
    write!(text, "{byte:02x}").unwrap_or_default();
    text
}

/// The directories of the config record that the crate writes in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Directories {
    /// The cover directory.
    pub covers: PathBuf,
    /// The page-cache directory.
    pub pages: PathBuf,
}

/// Why there is no file for an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ImageError {
    /// The response declares, or reaches, more than [`MAX_FILE_BYTES`].
    #[error("image too large")]
    TooLarge,
    /// The response is not an image.
    #[error("not an image")]
    NotAnImage,
    /// The server could not be reached, or the connection broke.
    #[error("unreachable")]
    Unreachable,
    /// Every other failure. The cause is logged.
    #[error("no image")]
    Miss,
}

impl From<HttpError> for ImageError {
    fn from(error: HttpError) -> Self {
        match error {
            HttpError::TooLarge => Self::TooLarge,
            HttpError::Offline | HttpError::Transient => Self::Unreachable,
            other => missed(other),
        }
    }
}

fn missed(error: HttpError) -> ImageError {
    tracing::warn!(cause = %error, "image not fetched");
    ImageError::Miss
}

/// A download that failed.
#[derive(Debug, Clone, Copy)]
struct Failure {
    error: ImageError,
    ending: Ending,
}

/// How a download that failed ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// Neither the server nor the other host of the image gave an answer.
    Silence,
    /// With an answer, or without a request.
    Settled,
}

impl From<HttpError> for Failure {
    fn from(error: HttpError) -> Self {
        Self {
            error: error.into(),
            ending: ending_of(error),
        }
    }
}

impl From<ImageError> for Failure {
    fn from(error: ImageError) -> Self {
        Self {
            error,
            ending: Ending::Settled,
        }
    }
}

/// A gateway that answers 502, 503 or 504 says that the server behind it gave no answer, as
/// `gatuno-http` reads it too.
const fn ending_of(error: HttpError) -> Ending {
    match error {
        HttpError::Offline
        | HttpError::Transient
        | HttpError::DeadlineExceeded
        | HttpError::Status {
            status: 502..=504, ..
        } => Ending::Silence,
        _ => Ending::Settled,
    }
}

/// Why a cover could not be pinned, unpinned or removed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CoverError {
    /// The cover is pinned, so it is not removed.
    #[error("the cover is pinned")]
    Pinned,
    /// The index or the file could not be written. The cause is logged.
    #[error("cover storage failed")]
    Storage,
}

/// What the flights share.
#[derive(Debug)]
struct Inner {
    covers: Index,
    pages: Index,
    http: Arc<Http>,
    /// The places for the [`Pace::Limited`] downloads.
    limited: Semaphore,
    /// The places for the images asked for again.
    again: Semaphore,
    unanswered: Unanswered,
}

/// The images capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Images {
    inner: Arc<Inner>,
    flights: Arc<Flights>,
}

impl Images {
    /// The cover store and the page cache over `directories`, indexed in `database`, which
    /// holds [`Images::set`]. Files an index does not know, left by a process that died, are
    /// removed.
    #[must_use]
    pub fn build(directories: Directories, database: Arc<Database>, http: Arc<Http>) -> Self {
        let Directories { covers, pages } = directories;
        let covers = shelved(covers, COVER_TABLE, Pinning::ByOwners);
        let covers = Index::new(covers, Arc::clone(&database), Bound::Fixed(COVER_CAP_BYTES));
        let pages = shelved(pages, PAGE_TABLE, Pinning::Never);
        let pages = Index::new(pages, database, PAGE_BOUND);
        covers.sweep();
        pages.sweep();
        Self {
            inner: Arc::new(Inner {
                covers,
                pages,
                http,
                limited: Semaphore::new(MAX_LIMITED_DOWNLOADS),
                again: Semaphore::new(MAX_LIMITED_DOWNLOADS),
                unanswered: Unanswered::default(),
            }),
            flights: Arc::default(),
        }
    }

    /// The same store with another cap, so a test does not write [`COVER_CAP_BYTES`]. Call it
    /// before the first request.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn with_cap(mut self, cap: u64) -> Self {
        let covers = Arc::get_mut(&mut self.inner).map(|inner| &mut inner.covers);
        set_bound(covers, Bound::Fixed(cap));
        self
    }

    /// The same page cache with another ceiling and a filesystem that has `free` bytes left, so
    /// a test neither writes [`PAGE_CAP_BYTES`] nor fills a disk. The test may change `free`
    /// between two writes. Call it before the first request.
    #[cfg(feature = "test-support")]
    #[must_use]
    pub fn with_page_bound(mut self, ceiling: u64, free: Arc<AtomicU64>) -> Self {
        let free = FreeSpace::Known(free);
        let pages = Arc::get_mut(&mut self.inner).map(|inner| &mut inner.pages);
        set_bound(pages, Bound::TenthOfFree { ceiling, free });
        self
    }

    /// The file of `resource`: the stored one, or else a download.
    ///
    /// A cover whose new source fails answers with the file of the old one.
    ///
    /// Dropping the future leaves the download to the other callers of the same image; when
    /// there is none, it stops and nothing is stored.
    ///
    /// # Errors
    /// [`ImageError`], only when no file is stored.
    pub async fn path(&self, resource: ImageResource) -> Result<PathBuf, ImageError> {
        let flight = resource.route();
        let inner = Arc::clone(&self.inner);
        self.flights.join(flight, load(inner, resource)).await
    }

    /// Waits until `resource`, which [`Images::path`] just failed for, may be asked for again:
    /// `true` once the server answers again after a download that got no answer. It is `true`
    /// once per reconnection, so an image asked for again at each `true` makes no loop.
    ///
    /// It is `false` at once when the image was answered: refused, too large, not an image, or a
    /// file that does not decode. It is `false` too when the session of the failed download is
    /// over by then.
    ///
    /// The reachability is the one of the server. An image of another host, which has none, waits
    /// for the server as well: what cut both off is most often the network of the device. When
    /// only that host was away, nothing here says that it is back.
    pub async fn may_ask_again(&self, resource: ImageResource) -> bool {
        let last = self.inner.unanswered.last(&resource.route());
        goes_on(&self.inner.http, last).await
    }

    /// The file of `page` in the page-cache directory: the cached one, or else a download by
    /// the path of [`Images::path`], with its size limit and its content-type check.
    ///
    /// The cache is read only while the server answers: when it does not, nothing is read and
    /// nothing is asked.
    ///
    /// Callers that ask for one page at once share one download, also when their sources
    /// differ: the first source asked is the one downloaded. Dropping the future leaves the
    /// download to the other callers; when there is none, it stops and nothing is stored.
    ///
    /// # Errors
    /// [`ImageError::Unreachable`] while the server does not answer, also for a cached page.
    /// [`ImageError::Miss`] when no server is set.
    /// Otherwise the [`ImageError`] of the download.
    pub async fn page(&self, page: PageResource) -> Result<PathBuf, ImageError> {
        self.answering()?;
        let key = self.page_key(&page)?;
        let flight = Route::Page { key: key.clone() };
        let inner = Arc::clone(&self.inner);
        let download = load_page(inner, key, page);
        self.flights.join(flight, download).await
    }

    /// Takes note that the file [`Images::page`] answered for `page` was not there when it was
    /// decoded. That is a miss: the next request for the page downloads it, once, whoever
    /// reports it and however often. A file that is there with the bytes it was stored with is
    /// kept, unless it starts with zeros; one that was cut short, as a power loss can leave it,
    /// or that starts with zeros, is dropped as a missing one.
    pub fn page_missing(&self, page: &PageResource) {
        let key = self.page_key(page).ok();
        forget_missing(&self.inner.pages, key.as_deref());
    }

    /// Takes note that `file`, the file [`Images::page`] answered for `page`, is there but did
    /// not decode: bad blocks of the right length, which only the decoder sees. The page is
    /// dropped and the next request downloads it. A report for another file than the stored
    /// one, because a newer download replaced it, does nothing. A report that drops a page
    /// counts once per page for the life of the process: when the server serves it broken, a
    /// second report keeps the file and nothing is fetched in a loop.
    pub fn page_undecodable(&self, page: &PageResource, file: &Path) {
        let key = self.page_key(page).ok();
        forget_undecodable(&self.inner.pages, key.as_deref(), file);
    }

    /// The same as [`Images::page_undecodable`] for `file`, the file [`Images::path`] answered
    /// for `resource`, a cover or any other image: dropped once, downloaded again at the next
    /// request. A pinned cover stays pinned.
    pub fn image_undecodable(&self, resource: &ImageResource, file: &Path) {
        self.inner.covers.forget_undecodable(&resource.key(), file);
    }

    /// Whether the server answers, as `gatuno-http` knows it now.
    fn answering(&self) -> Result<(), ImageError> {
        match self.inner.http.reachability().current() {
            Reachability::Reachable => Ok(()),
            Reachability::Unreachable => Err(ImageError::Unreachable),
        }
    }

    /// The key of a page on the server of the client. With no server there is no page.
    fn page_key(&self, page: &PageResource) -> Result<String, ImageError> {
        let address = self.inner.http.base_url().ok_or(HttpError::NoServer)?;
        Ok(page_key(address.origin(), &page.resource_id))
    }

    /// Keeps the cover of a book until every owner has unpinned it. The cover need not be
    /// stored yet.
    ///
    /// # Errors
    /// [`CoverError::Storage`].
    pub fn pin(&self, book_id: &BookId, owner: &str) -> Result<(), CoverError> {
        self.inner.covers.pin(&cover_key(book_id), owner)
    }

    /// Releases one owner's pin.
    ///
    /// # Errors
    /// [`CoverError::Storage`].
    pub fn unpin(&self, book_id: &BookId, owner: &str) -> Result<(), CoverError> {
        self.inner.covers.unpin(&cover_key(book_id), owner)
    }

    /// Removes the cover of a book and its row. There being none is success.
    ///
    /// # Errors
    /// [`CoverError::Pinned`] for a pinned cover, which is kept, and [`CoverError::Storage`].
    pub fn remove(&self, book_id: &BookId) -> Result<(), CoverError> {
        self.inner.covers.remove(&cover_key(book_id))
    }
}

/// The bound of the page cache, evaluated on each write.
const PAGE_BOUND: Bound = Bound::TenthOfFree {
    ceiling: PAGE_CAP_BYTES,
    free: FreeSpace::Filesystem,
};

/// Replaces the bound of a store that nothing else holds yet.
#[cfg(feature = "test-support")]
fn set_bound(index: Option<&mut Index>, bound: Bound) {
    if let Some(index) = index {
        index.set_bound(bound);
    }
}

/// With no server there is no key, and no page to forget.
fn forget_missing(pages: &Index, key: Option<&str>) {
    if let Some(key) = key {
        pages.forget_missing(key);
    }
}

/// With no server there is no key, and no page to forget.
fn forget_undecodable(pages: &Index, key: Option<&str>, file: &Path) {
    if let Some(key) = key {
        pages.forget_undecodable(key, file);
    }
}

const fn shelved(directory: PathBuf, table: &'static str, pinning: Pinning) -> Shelf {
    Shelf {
        directory,
        table,
        pinning,
    }
}

impl Migrations for Images {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-images", Tier::Capability, MIGRATIONS)
    }
}

/// The stored file, or the download that replaces it.
async fn load(inner: Arc<Inner>, resource: ImageResource) -> Result<PathBuf, ImageError> {
    let key = resource.key();
    let stored = inner.covers.find(&key);
    if let Some(Stored { path, source }) = &stored
        && source == resource.source()
    {
        return Ok(path.clone());
    }
    let wanted = (key.as_str(), resource.source());
    let fetched = fetch_image(&inner, resource.route(), wanted).await;
    fetched.or_else(|error| stored.map(|old| old.path).ok_or(error))
}

/// Whether `last`, a download with no answer, may be repeated, once the server answers again.
async fn goes_on(http: &Http, last: Option<Attempt>) -> bool {
    let Some(mut attempt) = last else {
        return false;
    };
    reconnected(&mut attempt.reach).await && attempt.scope.is_current(&http.scope())
}

/// The download of an image, noted when it gets no answer. One that got none before waits for a
/// place. It belongs to the session it was asked in: a change of user while it waits drops it.
async fn fetch_image(
    inner: &Inner,
    route: Route,
    wanted: (&str, &str),
) -> Result<PathBuf, ImageError> {
    let scope = inner.http.scope();
    let last = inner.unanswered.last(&route);
    let place = match last.filter(|last| last.scope.is_current(&scope)) {
        // The semaphore is never closed.
        Some(_) => Some(inner.again.acquire().await.map_err(|_| ImageError::Miss)?),
        None => None,
    };
    let attempt = Attempt {
        reach: inner.http.reachability(),
        scope,
    };
    let terms = Terms {
        deadline: place.as_ref().map(|_| LIMITED_DEADLINE),
        scope: Some(&attempt.scope),
    };
    let fetched = fetch(&inner.http, &inner.covers, (wanted, terms)).await;
    drop(place);
    match fetched {
        Err(failure) if failure.ending == Ending::Silence => {
            inner.unanswered.missed(route, attempt);
        }
        _ => inner.unanswered.answered(&route),
    }
    fetched.map_err(|failure| failure.error)
}

/// The cached page, or the download that fills the cache.
async fn load_page(
    inner: Arc<Inner>,
    key: String,
    page: PageResource,
) -> Result<PathBuf, ImageError> {
    if let Some(cached) = inner.pages.find(&key) {
        return Ok(cached.path);
    }
    let wanted = (key.as_str(), page.source.as_str());
    match page.pace {
        Pace::Free => fetch(&inner.http, &inner.pages, (wanted, Terms::default())).await,
        Pace::Limited => fetch_limited(&inner, wanted).await,
    }
    .map_err(|failure| failure.error)
}

/// A download that waits for its place, held until the file is written. The place, or the wait
/// for one, is given back when the future is dropped.
async fn fetch_limited(inner: &Inner, wanted: (&str, &str)) -> Result<PathBuf, Failure> {
    // The semaphore is never closed.
    let place = inner.limited.acquire().await;
    let place = place.map_err(|_| ImageError::Miss)?;
    let terms = Terms {
        deadline: Some(LIMITED_DEADLINE),
        scope: None,
    };
    let kept = fetch(&inner.http, &inner.pages, (wanted, terms)).await;
    drop(place);
    kept
}

/// What bounds a download.
#[derive(Debug, Clone, Copy, Default)]
struct Terms<'terms> {
    /// The time it may take.
    deadline: Option<Duration>,
    /// The only session it may run in.
    scope: Option<&'terms RequestScope>,
}

/// The one download path: the size limit, the content-type check, then the file in `index`.
///
/// Images are in public storage, so they need no credentials: no hop carries any, and a 401
/// refreshes nothing.
async fn fetch(
    http: &Http,
    index: &Index,
    ((key, source), terms): ((&str, &str), Terms<'_>),
) -> Result<PathBuf, Failure> {
    let request = http.get(&target_of(source)).bare().max_body(MAX_FILE_BYTES);
    let request = match terms.deadline {
        Some(total) => request.deadline(total),
        None => request,
    };
    let request = match terms.scope {
        Some(scope) => request.for_scope(scope),
        None => request,
    };
    let response = request.send().await?;
    let content_type = response.headers().get("content-type");
    let content_type = content_type.and_then(|value| value.to_str().ok());
    if !content::is_image(content_type, response.body()) {
        return Err(ImageError::NotAnImage.into());
    }
    let kept = index.keep(Download {
        key,
        source,
        body: response.body(),
    });
    kept.map_err(Failure::from)
}

/// A source with no scheme is a path of the server, so `http` joins it to the server address.
fn target_of(source: &str) -> String {
    if source.contains("://") || source.starts_with('/') {
        return source.to_owned();
    }
    format!("/{source}")
}
