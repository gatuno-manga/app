//! The downloads domain crate: the records and the state machine of chapter downloads.
//!
//! A chapter has no record, or one state: queued (ready, or waiting for the unmetered network or
//! the connection), running with its progress, paused, failed with one of seven reasons, or done
//! (`DOWN-C2`). [`request`] and [`event`] are the pure rules: download, pause, resume, retry and
//! delete for one chapter, a selection or a whole book ([`Downloads::apply`], which pages the
//! chapter list of `content` for a book, `DOWN-C3`), and what the engine of the file transfer
//! reports ([`Downloads::report`]). [`Downloads::watch_chapter`] and [`Downloads::watch_book`]
//! are the watchable state of a chapter and the summary of a book.
//!
//! A record lists the files of its chapter by final name, with the length of each once it is
//! complete; a chapter is done only when every file has one. [`Downloads::reconcile`] runs before
//! each run of the queue: a done record with a missing or short file becomes paused, a running one
//! is planned again (`DOWN-O4`, `DOWN-C21`). [`Engine::follow`] works while no run is live (#852):
//! it checks the files of the done records at every start ([`Downloads::check_files`]; until that
//! is over a read checks its own) and lets held chapters go when their cause passes. The files, their temporary names and the transfer are another
//! task's.
//!
//! The cover of a book with a download is pinned with a key of the owner of the record (#766), and
//! unpinned with that owner's last download. Who may start a download is decided here (`DOWN-G6`): a guest may, as the
//! triage #543 fixed; v0.4.1 refused. The tables are the crate's own migration set
//! ([`Downloads::set`]) in the store directory, so a sign-out keeps them and a server change
//! removes them; the crate has no wipe hook, and no screen of its own: the book details and the library show the downloads
//! ([`Downloads::by_book`] is what the page of every book reads, #986).
//!
//! The file transfer is [`Engine`]. It runs the queue: a chapter takes a slot, plans itself from
//! its manifest (4 manifests at a time, 3 retries on a timeout or a 502, 503 or 504, 30 s to
//! answer), and transfers its files one after the other through `gatuno-http`, 3 tries each. A
//! file is written under a temporary name in the download directory and renamed to its final name
//! only when its length is right (`DOWN-C8`): the bytes written equal the `Content-Length` when
//! the response declares one, and the size the manifest states when it states one; a body that
//! ends with a transport error is not complete. Nothing is decoded, so a `Content-Encoding`
//! changes no count. A file that does not fit (less than 200 MB would remain free, or the disk is
//! full) fails the chapter with `StorageFull` and no retry. There is no time limit on a file
//! (`DOWN-G2`).
//!
//! A file of 1 MiB or more ([`RESUMABLE`]) whose transfer is cut off, by a lost connection, the end
//! of a run or a killed process, goes on from the bytes on the disk (#897). They are kept with the
//! version they are of ([`Version`]: the address, a strong `ETag` or `Last-Modified`, the length),
//! the rest is asked for with `If-Range`, and the answer is used only when it is exactly that
//! rest of that version ([`Saved::judge`]); anything else gives a whole new file. A try that brings
//! [`RESUMABLE`] more bytes than any before it gives the file its 3 tries anew. The saved bytes are
//! the chapter's, as its files are: they go with its last record, and [`Downloads::reconcile`]
//! deletes those no unfinished chapter wants.
//!
//! With the server unreachable the chapters wait for the connection and planning
//! stops (`DOWN-O3`), and go on when `http` reports it reachable.
//!
//! After "too many requests" nothing is asked for until the wait the server named is over, or 10 s,
//! at most 60 s (`DOWN-C22`, #945). That spends no try and fails no chapter; the files in transfer go
//! on, and the chapters stay queued or running meanwhile. After ten such waits in a row with nothing let through the
//! queue waits for the connection, as for a host that is away, and the run ends.
//!
//! The network rule of each book type (`DOWN-C13`) is read from `preferences` and the kind of
//! network from `device`, both as values that change. A queued chapter whose rule is "Wi-Fi only"
//! on a metered network waits for the unmetered network (`DOWN-G3`: the cause is named for the
//! rule, not for Wi-Fi), and goes on when the rule or the network changes. A running chapter
//! ends the file in transfer and holds before the next one (`DOWN-G4`); the files it finished
//! stay.
//!
//! [`Engine::run`] runs under the scope of the session: [`Engine::cancel`] drops every transfer
//! of a scope, and a write that comes after the session ended is
//! refused. [`Downloads::totals`] and [`Downloads::totals_of`] are the count and the size
//! downloaded, overall and per book (`DOWN-C20`).
//!
//! A done chapter is a reading source ([`Reading`], `DOWN-C19`): [`Reading::open`] gives its
//! stored manifest and the file of every page or document, after checking from the metadata that
//! each is there with its stored length; a file that is not makes the chapter paused and the
//! answer [`Opened::Damaged`], so the reader falls back to the server. [`Reading::availability`],
//! [`Reading::availability_of`] and [`Reading::watch`] read the records only, and the metadata of the files until those were
//! checked in this process. None of them makes
//! a network call. The paths are for Rust callers: a page reaches the image pipeline as the
//! chapter id and position, and Rust opens the file; Kotlin never receives a path.
//!
//! [`Engine::drain`] is the entry of the Worker and the foreground service (#569): it runs the
//! queue until no chapter is queued or running, or until a cancel, and answers which, with the
//! chapters that ended since the queue last ended ([`Ended`], #826). The queue as
//! a watchable value is [`Downloads::watch_queue`] (counts and progress for the one notification)
//! and [`Downloads::watch_work`] (whether there is anything to run).
//!
//! A record has an owner, the guest or a user ([`Owner`], #761): the one the session had when the
//! chapter was queued, and the guest for a record from before the column. The records the object
//! and the engine read, run, count and watch are those of the user of the session now; another
//! user's queue is there, untouched, and runs again when that user is back. [`Downloads::reconcile`]
//! sweeps the files of every owner. A chapter has one record per owner (#765), and the files on
//! disk are the chapter's: a delete removes them only when no owner has a record left, and an owner
//! whose manifest names the files another one finished, with the same sizes, does not fetch them
//! again (#776).
//!
//! [`AutoDownload`] is the automatic download of new chapters (#570, `DOWN-C14` to `DOWN-C17`):
//! the value of a book, the ledger of the chapters already seen (both in the store directory,
//! of the owner), and the check that lists up to 50 books per request, queues what is new and
//! ready, and only records what already has a download. [`AutoDownload::follow`] runs it at start,
//! on foreground and when the server is reachable again; the periodic Worker asks through
//! [`AutoDownload::check_within`].
//!
//! [`BookQueue`] downloads a whole book for a caller that shows no chapters, as the quick actions
//! of a book card do (#611).
//!
//! The crate exports nothing over `UniFFI`.

pub mod adapters;
pub mod application;
pub mod domain;

pub use adapters::{
    ContentCatalog, ContentKinds, ContentManifests, ContentStored, DevicePolicy, DeviceSignals,
    DiskFiles, DiskSink, HttpListing, HttpNetwork, HttpReach, SessionScopes, SessionStanding,
    StoredLedger, StoredRecords, sources_of,
};
pub use application::{
    AlreadyRunning, Applied, Asking, AutoDownload, AutoPorts, BookOrder, BookQueue, BookQueued,
    Bulk, Cancelled, Changes, Downloads, Drain, Drained, Ended, Engine, Following, Gear, Intent,
    Intents, Outcome, Ports, QueuedFor, Reading, Reconciled, STALE_AFTER, WORKER_BUDGET, Watch,
    WholeBook,
};
pub use domain::{
    Asked, Body, FetchFailure, Heard, Incoming, Limits, Link, MIN_FREE, Manifests, Network,
    Partial, PlanFailure, Reach, ReachWatch, Resumed, ScopeWatch, Scopes, Sink, Source, Unplanned,
    WriteFailure, has_room, is_complete, needed,
};
pub use domain::{Availability, Damage, Downloaded, DownloadedFile, Opened, StoredManifests};
pub use domain::{
    BATCH, Baseline, CutShort, Decision, Known, Ledger, Listed, Listing, ListingError, Listings,
    Readiness, Recorded, Setting, Signal, SignalWatch, Signals, Since, Standing, Standings,
    Tracked, Wanted, cut_short, decide, of_language,
};
pub use domain::{Bearer, Kinds, Policy, PolicyWatch, Terms, Verdict};
pub use domain::{BookHolding, by_book, fitting};
pub use domain::{
    ByteCount, Catalog, CatalogError, CatalogPage, Change, Completeness, DownloadError, Event,
    Failure, FileKind, FileName, FileRecord, Files, Finished, Held, Integrity, InvalidFileName,
    Owner, Place, PortFuture, Progress, Queued, Record, Records, Refused, Request, Selection,
    State, StoreFailure, Summary, Tally, Totals, Waiting, Work, event, reconcile, request,
};
pub use domain::{
    Coding, Head, Modified, Portion, RESUMABLE, Reply, Saved, Span, Validator, Version,
};
pub use domain::{Holder, Planned, Snapshot, apart, folder_of, path_of};

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_content::{Content, CoverKeeper};
use gatuno_device::Device;
use gatuno_http::Http;
use gatuno_preferences::Settings;
use gatuno_session::Session;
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
    /// The session whose user owns the records the object sees (#761).
    pub session: Arc<Session>,
}

impl Downloads {
    /// Builds the object over the store, `content` and the download directory.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        Self::new(Ports {
            records: Arc::new(StoredRecords::new(
                wiring.database,
                Arc::new(SessionScopes::new(wiring.session)),
            )),
            catalog: Arc::new(ContentCatalog::new(wiring.content)),
            files: Arc::new(DiskFiles::new(wiring.directory)),
            covers: wiring.covers,
        })
    }
}

impl BookQueue {
    /// Builds the queue of whole books over the downloads object and the session.
    #[must_use]
    pub fn build(downloads: Arc<Downloads>, session: Arc<Session>) -> Self {
        Self::new(downloads, Arc::new(SessionScopes::new(session)))
    }
}

impl Reading {
    /// Builds the read side over the downloads object and the manifests `content` stored.
    #[must_use]
    pub fn build(downloads: Arc<Downloads>, content: Arc<Content>) -> Self {
        Self::new(downloads, Arc::new(ContentStored::new(content)))
    }
}

/// The objects the engine is built over.
#[derive(Debug, Clone)]
pub struct TransferWiring {
    /// The content object whose manifests plan the chapters.
    pub content: Arc<Content>,
    /// The one HTTP client of the app; every file goes through it.
    pub http: Arc<Http>,
    /// The session whose scope the engine runs under.
    pub session: Arc<Session>,
    /// The download directory, the one of [`Wiring::directory`].
    pub directory: PathBuf,
    /// The settings whose download rules the engine applies (`DOWN-C13`).
    pub settings: Arc<Settings>,
    /// The device whose network the shell feeds.
    pub device: Arc<Device>,
}

impl Engine {
    /// Builds the engine over the downloads object, the content object, the client, the session
    /// and the download directory, with the limits of `DOWN-C12`.
    #[must_use]
    pub fn build(downloads: Arc<Downloads>, wiring: TransferWiring) -> Self {
        let gear = Gear {
            kinds: Arc::new(ContentKinds::new(
                Arc::clone(&wiring.content),
                downloads.records(),
            )),
            policy: Arc::new(DevicePolicy::new(wiring.settings, wiring.device)),
            manifests: Arc::new(ContentManifests::new(wiring.content)),
            network: Arc::new(HttpNetwork::new(Arc::clone(&wiring.http))),
            sink: Arc::new(DiskSink::new(wiring.directory)),
            reach: Arc::new(HttpReach::new(wiring.http)),
            scopes: Arc::new(SessionScopes::new(wiring.session)),
        };
        Self::new(downloads, gear, Limits::default())
    }
}

/// The objects the automatic download is built over.
#[derive(Debug, Clone)]
pub struct AutoWiring {
    /// The open store, migrated with [`Downloads::set`].
    pub database: Arc<Database>,
    /// The session whose user owns the ledger and whose sign-in a check needs.
    pub session: Arc<Session>,
    /// The one HTTP client of the app: the chapters are listed through it.
    pub http: Arc<Http>,
    /// The device whose lifecycle makes a check due.
    pub device: Arc<Device>,
}

impl AutoDownload {
    /// Builds the automatic download over the downloads object and the objects it reads.
    #[must_use]
    pub fn build(downloads: Arc<Downloads>, wiring: AutoWiring) -> Self {
        let scopes: Arc<dyn Scopes> = Arc::new(SessionScopes::new(Arc::clone(&wiring.session)));
        let ports = AutoPorts {
            ledger: Arc::new(StoredLedger::new(wiring.database, Arc::clone(&scopes))),
            listing: Arc::new(HttpListing::new(Arc::clone(&wiring.http))),
            standings: Arc::new(SessionStanding::new(
                wiring.session,
                Arc::clone(&wiring.http),
            )),
            signals: Arc::new(DeviceSignals::new(wiring.device, Arc::clone(&wiring.http))),
            reach: Arc::new(HttpReach::new(wiring.http)),
            scopes,
        };
        Self::new(downloads, ports)
    }
}

impl Migrations for Downloads {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-downloads", Tier::Domain, MIGRATIONS)
            .after_sets(&["gatuno-content"])
    }
}
