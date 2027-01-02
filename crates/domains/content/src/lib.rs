//! The content domain crate: the books of the server, cached on this device.
//!
//! A book list page and a book's details are each fetched network first and stored; when the
//! server does not answer the cached copy is returned and the answer says it came from the cache
//! ([`Origin::Cache`]). A request that times out counts as no answer, and while the server is
//! known to be away the cached copy comes at once, unless the caller asks for more
//! ([`gatuno_core::Ask`], #829). Offline, the list holds only the books this device has seen, with local
//! totals, and accepts the year, type, sensitive-content, tag and author filters; a book never
//! opened has no offline copy and gives [`ContentError::Offline`], never an empty result.
//! [`Content::book`] is the read API for the Rust crates that need a book (`progress`,
//! `downloads`, the features): the cache only, with no network call.
//!
//! [`Content::tags`] and [`Content::authors`] are the options of the tag and author filters,
//! each list fetched network first and stored whole, so the pickers work offline after one
//! load (`BOOK-G4`); a list never loaded gives [`ContentError::Offline`].
//!
//! The sensitive-content rule (`BOOK-C9`) holds for every list: with the value of `gatuno-preferences`
//! at hidden, [`Content::books`] asks for `Safe` books only, on the server and in the cache, and
//! takes out of the answer any book known to have a class, because the server ignores that filter
//! in a search.
//! [`Content::sensitive_content`] is the watchable value a caller that holds a list reloads on.
//! A book read by id ([`Content::book`], [`Content::book_details`], and [`Content::books_by_ids`]
//! for several in one request), which is how continue reading reads, is exempt.
//!
//! A book has one cover file, of at most [`COVER_WIDTH`] (#947): a list answer names it, and a
//! details answer, which names the original only, keeps the one the book has. So the list, the
//! details and every other screen ask `gatuno-images` for the same file, and it is downloaded
//! once.
//!
//! A list item also says how many chapters the book has in each language and, to a signed-in
//! user, how far they are in it ([`ListProgress`], #952). Both are kept with the book row of its
//! owner, and an answer that leaves one out keeps what the row has. `progress` makes the position
//! shown of them, with [`adapters::standings`].
//!
//! Chapters work the same way. A page of a book's chapter list (by cursor) and a chapter's
//! [`Manifest`] are each fetched network first and stored; offline the cached copy answers, and the
//! chapter list of a book never opened gives [`ContentError::Offline`] (`BOOK-O7`). A manifest is
//! typed by the three chapter kinds (image pages, a document file, text) plus the state of a
//! chapter the server has not finished, and records the size in bytes of each page image the api
//! gives and the [`ScanGroup`]s the chapter is credited to (#956). [`Content::chapter`],
//! [`Content::book_chapters`] and [`Content::stored_manifest`] are the
//! read API for chapters, with no network call. `completed` and the last page belong to `progress`,
//! not here. The read mark the server sends with the list is kept with the chapter
//! ([`ServerRead`], `BOOK-C25`); a list that does not say it leaves the last known one.
//!
//! [`Content::fetch_chapter_manifest`] is the one attempt a download makes: the server only, with
//! the receive timeout the caller gives, a typed [`ManifestFailure`], and the manifest cached
//! when it arrives.
//!
//! Every cached row belongs to the user it was stored for, or to the guest, and a read answers
//! with the rows of the user of the session only (#804): the reads by id too, whatever the wipe
//! of a sign-out has or has not removed yet. A request answered from the cache after its user
//! left is [`ContentError::Offline`].
//!
//! The tables are the crate's own migration set ([`Content::set`]); they live in the store
//! directory, so a server change removes them with no code here.
//! [`Covers`] pins the cover of a book for a named owner, which keeps the row too, and runs the
//! eviction of the start: a book not read or written for 90 days (v0.4.1) leaves with its cover
//! unless the cover is pinned, and with its chapters and manifests.
//!
//! The crate exports nothing over `UniFFI`.

pub mod adapters;
pub mod application;
pub mod domain;

pub use adapters::{ServerBooks, ServerChapters, ServerLabels, StoredCovers, saved_of, saved_text};
pub use application::{Content, Covers, Repositories};
pub use domain::{
    BOOK_RETENTION, Book, BookFace, BookPage, BookRepository, BookType, CHAPTER_PAGE_LIMIT,
    COVER_WIDTH, CacheError, CachedChapter, CachedStanding, Chapter, ChapterContent, ChapterKind,
    ChapterPage, ChapterQuery, ChapterRepository, ContentError, CoverKeeper, CoverMetadata,
    DocumentFormat, IdFilter, ImageMetadata, LabelRepository, LanguageCount, LastChapter,
    ListProgress, ListQuery, Loaded, Logic, Manifest, ManifestFailure, Named, Neighbours, Order,
    OrderBy, Origin, PageImage, Publication, PublicationOperator, Relations, SCAN_GROUP_NAME_LIMIT,
    ScanGroup, ScrapingStatus, ServerRead, ServerReading, TextFormat, Timestamp, Unfinished,
};
pub use gatuno_preferences::{SensitiveContent, Watch};

use std::sync::Arc;

use gatuno_http::Http;
use gatuno_images::Images;
use gatuno_preferences::Settings;
use gatuno_session::Session;
use gatuno_store::{Database, MigrationSet, Migrations, Tier};

use crate::adapters::MIGRATIONS;

/// The capability objects the content object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The open store, migrated with [`Content::set`].
    pub database: Arc<Database>,
    /// The session whose user the cached rows are read for, and whose scope a write is checked
    /// against.
    pub session: Arc<Session>,
    /// The client of the server.
    pub http: Arc<Http>,
    /// The settings whose sensitive-content value the list rule follows.
    pub settings: Arc<Settings>,
}

impl Content {
    /// Builds the object over the store, the session and the client.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let books = ServerBooks::new(
            Arc::clone(&wiring.http),
            Arc::clone(&wiring.database),
            Arc::clone(&wiring.session),
        );
        let chapters = ServerChapters::new(
            Arc::clone(&wiring.http),
            Arc::clone(&wiring.database),
            Arc::clone(&wiring.session),
        );
        let labels = ServerLabels::new(wiring.http, wiring.database, wiring.session);
        let repositories = Repositories {
            books: Arc::new(books),
            chapters: Arc::new(chapters),
            labels: Arc::new(labels),
        };
        Self::new(repositories, wiring.settings)
    }
}

impl Covers {
    /// Pins and eviction over the store of the books and the images capability, which holds
    /// the pins and the cover files.
    #[must_use]
    pub fn build(database: Arc<Database>, images: Arc<Images>) -> Self {
        Self::new(Arc::new(StoredCovers::new(database, images)))
    }
}

impl Migrations for Content {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-content", Tier::Domain, MIGRATIONS)
    }
}
