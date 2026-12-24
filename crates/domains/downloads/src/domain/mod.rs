//! The domain of the crate: the state machine, the records and the ports.

pub mod error;
pub mod file;
pub mod ports;
pub mod record;
pub mod state;

pub use crate::domain::error::{CatalogError, DownloadError, StoreFailure};
pub use crate::domain::file::{ByteCount, FileName, FileRecord, Finished, InvalidFileName};
pub use crate::domain::ports::{Catalog, CatalogPage, Files, PortFuture, Records};
pub use crate::domain::record::{Held, Record, Selection, Summary, Tally};
pub use crate::domain::state::{
    Change, Completeness, Event, Failure, Integrity, Progress, Queued, Refused, Request, State,
    Waiting, event, reconcile, request,
};
