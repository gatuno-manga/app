//! `UniFFI` bindings of the `gatuno-progress` crate.
//!
//! Records, objects and error mapping of the crate go here and in no other file.

use std::sync::Arc;

use gatuno_device::Device;
use gatuno_http::Http;
use gatuno_progress::{AppSignals, HttpSync, Reading, Syncing};
use gatuno_session::Session;
use gatuno_store::Database;
use tokio::runtime::Handle;

use crate::gate::Gate;

/// What a card says of how far the reader is in a book.
#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum CardReading {
    /// The chapter read last: "Ch. N of M", or "Ch. N" with no total.
    Chapter {
        /// Its number.
        number: f64,
        /// The M, when it is known and the number is not past it.
        total: Option<u32>,
    },
    /// Every chapter is read.
    Finished,
}

impl From<Reading> for CardReading {
    fn from(reading: Reading) -> Self {
        match reading {
            Reading::Chapter { number, total } => Self::Chapter { number, total },
            Reading::Finished => Self::Finished,
        }
    }
}

/// The `progress` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Progress {
    inner: Arc<gatuno_progress::Progress>,
    _gate: Gate,
    /// The runs that start by themselves (#568), for as long as the object lives.
    _syncing: Syncing,
}

impl Progress {
    /// Builds the object over the crate's own and starts its triggers, on the runtime of the
    /// caller.
    pub(crate) fn build(
        gate: Gate,
        (database, session): (Arc<Database>, Arc<Session>),
        (http, device): (Arc<Http>, Arc<Device>),
    ) -> Self {
        let signals = AppSignals::new(&session, &http, &device);
        let inner = gatuno_progress::Progress::build(database, session);
        let server = Arc::new(HttpSync::new(http));
        let syncing = inner.start_sync(&Handle::current(), (server, Box::new(signals)));
        Self {
            inner: Arc::new(inner),
            _gate: gate,
            _syncing: syncing,
        }
    }

    /// The crate's object, for the crates built over it (the reader reports to it) and for the
    /// sign-out sequence of the app crate.
    pub(crate) fn inner(&self) -> Arc<gatuno_progress::Progress> {
        Arc::clone(&self.inner)
    }
}
