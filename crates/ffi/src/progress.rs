//! `UniFFI` bindings of the `gatuno-progress` crate.
//!
//! Records, objects and error mapping of the crate go here and in no other file.

use std::sync::Arc;

use gatuno_progress::Reading;
use gatuno_store::Database;

use gatuno_session::Session;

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
}

impl Progress {
    /// Builds the object over the crate's own.
    pub(crate) fn build(gate: Gate, database: Arc<Database>, session: Arc<Session>) -> Self {
        Self {
            inner: Arc::new(gatuno_progress::Progress::build(database, session)),
            _gate: gate,
        }
    }

    /// The crate's object, for the crates built over it (the reader reports to it) and for the
    /// sign-out sequence of the app crate.
    pub(crate) fn inner(&self) -> Arc<gatuno_progress::Progress> {
        Arc::clone(&self.inner)
    }
}
