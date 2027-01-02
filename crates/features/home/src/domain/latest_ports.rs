//! The ports of the reading history. `adapters` implements them over `progress` and `content`.

use std::fmt;

use gatuno_content::{ContentError, Loaded};
use gatuno_core::{BookId, ChapterId};
use gatuno_progress::{HistoryCursor, HistoryPage, ProgressError, UserKey};

use crate::domain::latest::{Found, Missing};
use crate::domain::ports::{PortFuture, Watcher};

/// A stretch of the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    /// The `next` of the page before; `None` for the newest days.
    pub before: Option<HistoryCursor>,
    /// The entries wanted, at least, unless the history ends.
    pub wanted: usize,
}

/// The history of `progress`, in the time zone of the device.
pub trait History: Send + Sync + fmt::Debug {
    /// The days of `user` that `span` asks for.
    fn read<'port>(
        &'port self,
        user: &'port UserKey,
        span: Span,
    ) -> PortFuture<'port, Result<HistoryPage, ProgressError>>;

    /// A watcher of the saves and of what a sync brings.
    fn watch(&self) -> Watcher<()>;
}

/// The books and chapters of `content`.
pub trait Covers: Send + Sync + fmt::Debug {
    /// What of `ids` this device has stored. It asks the server nothing.
    fn stored(&self, ids: Missing) -> PortFuture<'_, Found>;

    /// The books of `ids`, in one request; the saved ones when the server does not answer.
    fn ask_books<'port>(
        &'port self,
        ids: &'port [BookId],
    ) -> PortFuture<'port, Result<Loaded<Found>, ContentError>>;

    /// The chapters of `ids`, in one request.
    fn ask_chapters<'port>(
        &'port self,
        ids: &'port [ChapterId],
    ) -> PortFuture<'port, Result<Found, ContentError>>;
}
