//! The content domain crate: the books of the server, cached on this device.
//!
//! A book list page and a book's details are each fetched network first and stored; with the
//! server unreachable the cached copy is returned and the answer says it came from the cache
//! ([`Origin::Cache`]). Offline, the list holds only the books this device has seen, with local
//! totals, and accepts the year, type, sensitive-content, tag and author filters; a book never
//! opened has no offline copy and gives [`ContentError::Offline`], never an empty result.
//! [`Content::book`] is the read API for the Rust crates that need a book (`progress`,
//! `downloads`, the features): the cache only, with no network call.
//!
//! The sensitive-content rule (`BOOK-C9`) holds for every list: with the value of `gatuno-preferences`
//! at hidden, [`Content::books`] asks for `Safe` books only, on the server and in the cache, and
//! [`Content::sensitive_content`] is the watchable value a caller that holds a list reloads on.
//! A book read by id ([`Content::book`], [`Content::book_details`]), which is how continue
//! reading reads, is exempt.
//!
//! The tables are the crate's own migration set ([`Content::set`]); they live in the store
//! directory, so a server change removes them with no code here. Chapters and manifests,
//! the tag and author lists belong to later tasks of the crate.
//! [`Covers`] pins the cover of a book for a named owner, which keeps the row too, and runs the
//! eviction of the start: a book not read or written for 90 days (v0.4.1) leaves with its cover
//! unless the cover is pinned.
//!
//! The crate exports nothing over `UniFFI`.

pub mod adapters;
pub mod application;
pub mod domain;

pub use adapters::{ServerBooks, StoredCovers};
pub use application::{Content, Covers};
pub use domain::{
    BOOK_RETENTION, Book, BookPage, BookRepository, BookType, CacheError, ContentError,
    CoverKeeper, CoverMetadata, IdFilter, ListQuery, Loaded, Logic, Named, Order, OrderBy, Origin,
    Publication, PublicationOperator, Relations, Timestamp,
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
    /// The session whose scope a write to the cache is checked against.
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
        let books = ServerBooks::new(wiring.http, wiring.database, wiring.session);
        Self::new(Arc::new(books), wiring.settings)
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
