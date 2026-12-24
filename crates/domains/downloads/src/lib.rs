//! The downloads domain crate: the records and the state machine of chapter downloads.
//!
//! A chapter has no record, or one state: queued (ready, or waiting for the unmetered network or
//! the connection), running with its progress, paused, failed with one of six reasons, or done
//! (`DOWN-C2`). [`request`] and [`event`] are the pure rules: download, pause, resume, retry and
//! delete for one chapter, a selection or a whole book ([`Downloads::apply`], which pages the
//! chapter list of `content` for a book, `DOWN-C3`), and what the engine of the file transfer
//! reports ([`Downloads::report`]). [`Downloads::watch_chapter`] and [`Downloads::watch_book`]
//! are the watchable state of a chapter and the summary of a book.
//!
//! A record lists the files of its chapter by final name, with the length of each once it is
//! complete; a chapter is done only when every file has one. [`Downloads::reconcile`] runs at
//! start: a done record with a missing or short file becomes paused, an active one is planned
//! again (`DOWN-O4`, `DOWN-C21`). The files, their temporary names and the transfer are another
//! task's.
//!
//! The cover of a book with a download is pinned for the owner `download`, and unpinned with its
//! last download. Who may start a download is decided here (`DOWN-G6`): a guest may, as the
//! triage #543 fixed; v0.4.1 refused. The tables are the crate's own migration set
//! ([`Downloads::set`]) in the store directory, so a sign-out keeps them and a server change
//! removes them; the crate has no wipe hook, and no feature and no screen (`DOWN-R1`).
//!
//! The crate exports nothing over `UniFFI`.

pub mod adapters;
pub mod application;
pub mod domain;

pub use adapters::{ContentCatalog, DiskFiles, StoredRecords};
pub use application::{Applied, Downloads, Ports, Reconciled, Watch};
pub use domain::{
    ByteCount, Catalog, CatalogError, CatalogPage, Change, Completeness, DownloadError, Event,
    Failure, FileName, FileRecord, Files, Finished, Held, Integrity, InvalidFileName, PortFuture,
    Progress, Queued, Record, Records, Refused, Request, Selection, State, StoreFailure, Summary,
    Tally, Waiting, event, reconcile, request,
};

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_content::{Content, CoverKeeper};
use gatuno_store::{Database, MigrationSet, Migrations, Tier};

use crate::adapters::MIGRATIONS;

/// The objects the downloads object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The open store, migrated with [`Downloads::set`].
    pub database: Arc<Database>,
    /// The content object whose chapters are downloaded.
    pub content: Arc<Content>,
    /// The cover pins of `content`.
    pub covers: Arc<dyn CoverKeeper>,
    /// The download directory.
    pub directory: PathBuf,
}

impl Downloads {
    /// Builds the object over the store, `content` and the download directory.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        Self::new(Ports {
            records: Arc::new(StoredRecords::new(wiring.database)),
            catalog: Arc::new(ContentCatalog::new(wiring.content)),
            files: Arc::new(DiskFiles::new(wiring.directory)),
            covers: wiring.covers,
        })
    }
}

impl Migrations for Downloads {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-downloads", Tier::Domain, MIGRATIONS)
            .after_sets(&["gatuno-content"])
    }
}
