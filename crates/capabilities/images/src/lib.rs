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
//! is dropped. A user who signs in shares none with the one before.
//!
//! An image that got no answer may be asked for again after a reconnection or a change of
//! network, and [`Images::may_ask_again`] says when. Such downloads run at most
//! [`MAX_LIMITED_DOWNLOADS`] at once, so a screen full of them does not ask for all at once, and
//! while they keep failing the pause before the next round of them grows.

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
pub mod rounds;
#[doc(hidden)]
pub mod unanswered;

use std::fmt::Write;
use std::path::{Path, PathBuf};
use std::sync::Arc;
#[cfg(feature = "test-support")]
use std::sync::atomic::AtomicU64;
use std::time::Duration;

use gatuno_core::{BookId, RequestScope, ServerOrigin, ServerPresence};
use gatuno_http::{Http, HttpError, Reachability};
use gatuno_store::{Database, Migration, MigrationSet, Migrations, Tier};
use sha2::{Digest, Sha256};
use tokio::sync::{Semaphore, SemaphorePermit, watch};
use tokio::time::Instant;

use bound::{Bound, FreeSpace};
use flight::{Asked, Flights, Route};
use index::{Download, Index, Pinning, Shelf, Stored};
use rounds::{Backoff, Rounds};
use unanswered::{Attempt, Noted, Unanswered};

/// The most bytes one image file may have: 20 MiB. The page cache uses the same value.
pub const MAX_FILE_BYTES: u64 = 20 * 1024 * 1024;

/// The most bytes the unpinned files of the cover store may have together: 200 MB.
pub const COVER_CAP_BYTES: u64 = 200 * 1024 * 1024;

/// The most bytes the page cache may have, however much space is free: 512 MB.
pub const PAGE_CAP_BYTES: u64 = 512 * 1024 * 1024;

/// The most [`Pace::Limited`] pages downloaded at once.
///
/// Apart from them it is the most images of the server, and the most of all other hosts, asked
/// for again at once after they got no answer. Each holds up to [`MAX_FILE_BYTES`] in memory.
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
    /// With an answer.
    Answered,
    /// With nothing said about the server: no request was sent, or its session ended.
    Dropped,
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
            ending: Ending::Answered,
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
        HttpError::NoServer
        | HttpError::Stale
        | HttpError::SessionEnded
        | HttpError::InvalidRequest => Ending::Dropped,
        _ => Ending::Answered,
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

/// The images asked for again of one kind: their places and the pause between their rounds.
#[derive(Debug)]
struct Lane {
    places: Semaphore,
    rounds: Rounds,
}

impl Lane {
    fn new(http: &Http, network: &watch::Sender<u64>) -> Self {
        Self {
            places: Semaphore::new(MAX_LIMITED_DOWNLOADS),
            rounds: Rounds::new(http.reachability(), network.subscribe()),
        }
    }
}

/// The lane of an image by where it is.
fn lane_of<'inner>(inner: &'inner Inner, source: &str) -> &'inner Lane {
    if inner.http.is_on_server(&target_of(source)) {
        &inner.of_server
    } else {
        &inner.of_others
    }
}

/// A place for an image whose `last` download got no answer; the others need none.
async fn place_in<'lane>(
    lane: &'lane Lane,
    last: Option<&Noted>,
) -> Result<Option<SemaphorePermit<'lane>>, ImageError> {
    if last.is_none() {
        return Ok(None);
    }
    // The semaphore is never closed.
    let place = lane.places.acquire().await;
    place.map(Some).map_err(|_| ImageError::Miss)
}

/// What the flights share.
#[derive(Debug)]
struct Inner {
    covers: Index,
    pages: Index,
    http: Arc<Http>,
    /// The places for the [`Pace::Limited`] downloads.
    limited: Semaphore,
    /// The images of the server asked for again.
    of_server: Lane,
    /// Those of every other host, so that one that is down holds no place of a cover and puts
    /// no cover off.
    of_others: Lane,
    unanswered: Unanswered,
    /// Counts the changes of network.
    network: watch::Sender<u64>,
}

impl Inner {
    /// `route` in the session of now.
    fn asked(&self, route: Route) -> Asked {
        Asked {
            route,
            scope: self.http.scope(),
        }
    }

    fn attempt(&self) -> Attempt {
        Attempt {
            reach: self.http.reachability(),
            network: self.network.subscribe(),
        }
    }

    /// Whether the file `resource` asks for is stored.
    fn holds(&self, resource: &ImageResource) -> bool {
        let stored = self.covers.find(&resource.key());
        stored.is_some_and(|stored| stored.source == resource.source())
    }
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
        let network = watch::Sender::new(0);
        Self {
            inner: Arc::new(Inner {
                covers,
                pages,
                limited: Semaphore::new(MAX_LIMITED_DOWNLOADS),
                of_server: Lane::new(&http, &network),
                of_others: Lane::new(&http, &network),
                unanswered: Unanswered::default(),
                network,
                http,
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
        let asked = self.inner.asked(resource.route());
        let inner = Arc::clone(&self.inner);
        let download = load(inner, asked.clone(), resource);
        self.flights.join(asked, download).await
    }

    /// Waits until `resource`, which [`Images::path`] just failed for, may be asked for again:
    /// `true` after a download that got no answer, once the server answers again, or once the
    /// network of the device changed and the server answers on the new one. That is one request
    /// per reconnection or change of network.
    ///
    /// The requests let through together are a round. After a round whose requests made the server
    /// seem away the next one waits, longer each time (`rounds::ROUND_PAUSES`). A round that
    /// succeeds ends the pauses, and a first one never waits. An image that gets no answer while
    /// the server is there waits as long by itself, and puts no other off.
    ///
    /// It is `true` at once when the file is stored, because another slot of the same image got
    /// it meanwhile. It is `false` at once when the image was answered: refused, too large or not
    /// an image. It is `false` too when the session of the failed download is over by then.
    ///
    /// The reachability is the one of the server. An image of another host, which has none, waits
    /// for the server as well: what cut both off is most often the network of the device. When
    /// only that host was away, nothing here says that it is back.
    pub async fn may_ask_again(&self, resource: ImageResource) -> bool {
        let asked = self.inner.asked(resource.route());
        let lane = lane_of(&self.inner, resource.source());
        let answer = answer_for(&self.inner, &asked, lane).await;
        answer.unwrap_or_else(|| self.inner.holds(&resource))
    }

    /// The device is on another network, or on one again: images that got no answer may be asked
    /// for again there. Call it once per change, after the client was told
    /// (`Http::network_changed`), whose probe decides whether the server answers there.
    pub fn network_changed(&self) {
        self.inner
            .network
            .send_modify(|change| *change = change.wrapping_add(1));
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
        let key = self.page_key(&page);
        let there = self.answering();
        let there = there.inspect_err(|_| note_refused(&self.inner, key.as_ref().ok()));
        there?;
        let key = key?;
        let asked = self.inner.asked(Route::Page { key: key.clone() });
        let inner = Arc::clone(&self.inner);
        let download = load_page(inner, (key, asked.clone()), page);
        self.flights.join(asked, download).await
    }

    /// [`Images::may_ask_again`] for a page whose [`Images::page`] just failed: `true` when the
    /// server answers again, or the network changed, after a request that got no answer or was
    /// not sent because the server was away. `true` at once when the page is stored by now, and
    /// `false` at once for a page that was answered and refused.
    pub async fn may_ask_page_again(&self, page: PageResource) -> bool {
        let key = self.page_key(&page).ok();
        page_again(&self.inner, key, &page.source).await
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

/// Whether `asked` may be asked for again, once that is known. `None` when its last download, if
/// any, got an answer.
async fn answer_for(inner: &Inner, asked: &Asked, lane: &Lane) -> Option<bool> {
    let mut answer = None;
    while answer.is_none() {
        let noted = inner.unanswered.last(asked)?;
        answer = turn_of(inner, (asked, noted), lane).await;
    }
    answer
}

/// Waits for the turn of `asked`, whose last download is `noted`. `None` when it has to be looked
/// at again: someone else asked for it meanwhile, or the server is away once more.
async fn turn_of(inner: &Inner, (asked, noted): (&Asked, Noted), lane: &Lane) -> Option<bool> {
    let mut replaced = noted.replaced;
    let there = tokio::select! {
        biased;
        there = ready(inner, (noted.attempt, noted.own), (lane, &asked.scope)) => there,
        _ = replaced.changed() => return None,
    };
    if !there {
        return Some(false);
    }
    let reach = inner.http.reachability().current();
    (reach == Reachability::Reachable).then(|| enter(inner, asked, lane))
}

/// Waits for a chance of an answer, and then for the pause of the image and the one of the round.
/// `false` when the client is gone.
async fn ready(
    inner: &Inner,
    (mut attempt, own): (Attempt, Backoff),
    (lane, scope): (&Lane, &RequestScope),
) -> bool {
    let there = attempt.chance(&inner.http).await;
    if there {
        own.pause().await;
        lane.rounds.pause(scope).await;
    }
    there
}

/// Lets `asked` into the round, unless its session is over.
fn enter(inner: &Inner, asked: &Asked, lane: &Lane) -> bool {
    let goes_on = asked.scope.is_current(&inner.http.scope());
    if goes_on {
        let round = lane.rounds.enter(&asked.scope);
        inner.unanswered.entered(asked, round);
    }
    goes_on
}

/// The stored file, or the download that replaces it.
async fn load(
    inner: Arc<Inner>,
    asked: Asked,
    resource: ImageResource,
) -> Result<PathBuf, ImageError> {
    let key = resource.key();
    let stored = inner.covers.find(&key);
    if let Some(Stored { path, source }) = &stored
        && source == resource.source()
    {
        return Ok(path.clone());
    }
    let wanted = (key.as_str(), resource.source());
    let shelf = (&inner.covers, Some(asked.scope.clone()));
    let fetched = fetch_noted(&inner, asked, (wanted, shelf)).await;
    fetched.or_else(|error| stored.map(|old| old.path).ok_or(error))
}

/// The download of an image or a page, noted when it gets no answer. One that got none before
/// waits for a place. With a `scope` it belongs to the session it was asked in: a change of user
/// while it waits drops it.
async fn fetch_noted(
    inner: &Inner,
    asked: Asked,
    (wanted, (index, scope)): ((&str, &str), (&Index, Option<RequestScope>)),
) -> Result<PathBuf, ImageError> {
    let lane = lane_of(inner, wanted.1);
    let last = inner.unanswered.last(&asked);
    let place = place_in(lane, last.as_ref()).await?;
    let attempt = inner.attempt();
    let terms = Terms {
        deadline: place.as_ref().map(|_| LIMITED_DEADLINE),
        scope: scope.as_ref(),
    };
    let fetched = fetch(&inner.http, index, (wanted, terms)).await;
    drop(place);
    if matches!(&fetched, Err(failure) if failure.ending == Ending::Silence) {
        let own = own_failures(inner, last, lane).await;
        inner.unanswered.missed(asked, (attempt, own));
    } else {
        note_answer(&fetched, last, lane);
        inner.unanswered.answered(&asked);
    }
    fetched.map_err(|failure| failure.error)
}

/// A page refused while the server does not answer waits for it like a download that got no
/// answer, so that [`Images::may_ask_page_again`] can say when it is back.
fn note_refused(inner: &Inner, key: Option<&String>) {
    let Some(key) = key else {
        return;
    };
    let asked = inner.asked(Route::Page { key: key.clone() });
    let attempt = inner.attempt();
    inner
        .unanswered
        .missed(asked, (attempt, Backoff::default()));
}

/// What [`Images::may_ask_page_again`] answers for the page kept as `key`.
async fn page_again(inner: &Inner, key: Option<String>, source: &str) -> bool {
    let Some(key) = key else {
        return false;
    };
    let asked = inner.asked(Route::Page { key: key.clone() });
    let lane = lane_of(inner, source);
    let answer = answer_for(inner, &asked, lane).await;
    answer.unwrap_or_else(|| inner.pages.find(&key).is_some())
}

/// The round is told of an image it let in that was answered.
fn note_answer(fetched: &Result<PathBuf, Failure>, last: Option<Noted>, lane: &Lane) {
    let dropped = matches!(fetched, Err(failure) if failure.ending == Ending::Dropped);
    let round = last.and_then(|last| last.round);
    if let Some(round) = round.filter(|_| !dropped) {
        lane.rounds.answered(round);
    }
}

/// The failures of an image's own, once more got no answer after `last`.
///
/// Only one that a round let in counts. When the check of the server that the failure started
/// misses, the server or the link cannot cope, and the whole round failed. When it passes, only
/// the image did. One that failed so before says nothing about the server any more.
async fn own_failures(inner: &Inner, last: Option<Noted>, lane: &Lane) -> Backoff {
    let Some(last) = last else {
        return Backoff::default();
    };
    let Some(round) = last.round else {
        return last.own;
    };
    if last.own.is_clean() && inner.http.confirm_away().await {
        lane.rounds.failed(round);
        return last.own;
    }
    last.own.failed(Instant::now())
}

/// The cached page, or the download that fills the cache.
async fn load_page(
    inner: Arc<Inner>,
    (key, asked): (String, Asked),
    page: PageResource,
) -> Result<PathBuf, ImageError> {
    if let Some(cached) = inner.pages.find(&key) {
        return Ok(cached.path);
    }
    let wanted = (key.as_str(), page.source.as_str());
    match page.pace {
        // A page is public: a change of user does not drop its download.
        Pace::Free => fetch_noted(&inner, asked, (wanted, (&inner.pages, None))).await,
        Pace::Limited => {
            let fetched = fetch_limited(&inner, wanted).await;
            fetched.map_err(|failure| failure.error)
        }
    }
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
