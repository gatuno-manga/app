//! The domain of the crate: the state machine, the records and the ports.

pub mod auto;
pub mod by_book;
pub mod error;
pub mod file;
pub mod limits;
pub mod media;
pub mod ports;
pub mod reading;
pub mod record;
pub mod resume;
pub mod rules;
pub mod snapshot;
pub mod state;
pub mod throttle;
pub mod transfer;

pub use crate::domain::auto::{
    BATCH, Baseline, CutShort, Decision, Known, Ledger, Listed, Listing, ListingError, Listings,
    Readiness, Recorded, Setting, Signal, SignalWatch, Signals, Since, Standing, Standings,
    Tracked, Wanted, cut_short, decide, of_language,
};
pub use crate::domain::by_book::{BookHolding, by_book, fitting};
pub use crate::domain::error::{CatalogError, DownloadError, StoreFailure};
pub use crate::domain::file::{ByteCount, FileName, FileRecord, Finished, InvalidFileName};
pub use crate::domain::limits::{Limits, MIN_FREE};
pub use crate::domain::media::FileKind;
pub use crate::domain::ports::{Catalog, CatalogPage, Files, Place, PortFuture, Records};
pub use crate::domain::reading::{
    Availability, Damage, Downloaded, DownloadedFile, Opened, StoredManifests,
};
pub use crate::domain::record::{Held, Owner, Record, Selection, Summary, Tally, Totals, Work};
pub use crate::domain::resume::{
    Coding, Head, Modified, Portion, RESUMABLE, Reply, Saved, Span, Validator, Version,
};
pub use crate::domain::rules::{Bearer, Kinds, Policy, PolicyWatch, Terms, Verdict};
pub use crate::domain::snapshot::{Holder, Planned, Snapshot, apart, folder_of, path_of};
pub use crate::domain::state::{
    Change, Completeness, Event, Failure, Integrity, Progress, Queued, Refused, Request, State,
    Waiting, event, reconcile, request,
};
pub use crate::domain::throttle::{Heard, Unplanned};
pub use crate::domain::transfer::{
    Asked, Body, FetchFailure, Incoming, Link, Manifests, Network, Partial, PlanFailure, Reach,
    ReachWatch, Resumed, ScopeWatch, Scopes, Sink, Source, WriteFailure, has_room, is_complete,
    needed,
};
