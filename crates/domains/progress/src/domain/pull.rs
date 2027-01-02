//! What a pull brings, and the rules that merge it into the local rows (`SYNC-C5`,
//! `SYNC-C14`) and adopt a guest's rows (`SYNC-C4`, `READ-C26`).

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use gatuno_core::{BookId, ChapterId, ErrorCode};

use crate::domain::error::{ProgressError, WriteError};
use crate::domain::marks::{BatchAnswer, MarkOutcome};
use crate::domain::progress::{ChapterProgress, Completion, SyncState};
use crate::domain::push::PushAnswer;
use crate::domain::scope::Scope;
use crate::domain::stamp::Stamp;

/// Whether the server has the row or has deleted it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowState {
    /// The row is there.
    Live,
    /// The row was deleted.
    Deleted,
}

/// One row of the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PulledRow {
    /// The book of the chapter.
    pub book: BookId,
    /// The chapter.
    pub chapter: ChapterId,
    /// The page index the server keeps.
    pub page: u32,
    /// The number of pages; `None` for the 0 of a save that had none.
    pub total_pages: Option<u32>,
    /// Reading or completed.
    pub completion: Completion,
    /// Whether the row was deleted on the server.
    pub state: RowState,
    /// When the server wrote it.
    pub stamp: Stamp,
}

/// The answer to one pull.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PullAnswer {
    /// The rows that changed since the cursor sent, the deleted ones included.
    pub rows: Vec<PulledRow>,
    /// What to send next time; `None` leaves the stored cursor.
    pub cursor: Option<String>,
}

/// One pull: what was asked and what came back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    /// The cursor sent; `None` for a first pull.
    pub since: Option<String>,
    /// The answer to it.
    pub answer: PullAnswer,
}

/// What one pulled row does to what is kept of its chapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Merge {
    /// Nothing changes.
    Keep,
    /// The row of the server takes the place of the local one.
    Store(ChapterProgress),
    /// The chapter has no row any more; the stamp is the base of the next save of it.
    Remove(Stamp),
}

/// Merges `pulled` into the account's `local` row, or into the stamp `deleted` that an earlier
/// delete of the chapter left when there is none.
///
/// An unsynced row stays as it is, base included, so that the server sees the conflict when it
/// is pushed. Else the whole pulled row wins when its stamp is newer than the kept one, also with
/// a lower page; only a total the server does not know is kept from the local row.
#[must_use]
pub fn merge(local: Option<&ChapterProgress>, deleted: Option<&str>, pulled: &PulledRow) -> Merge {
    let base = local.map_or(deleted, |row| row.server_stamp.as_deref());
    let waiting = local.is_some_and(|row| row.sync == SyncState::Unsynced);
    if waiting || !pulled.stamp.is_newer_than(base) {
        return Merge::Keep;
    }
    if pulled.state == RowState::Deleted {
        return Merge::Remove(pulled.stamp.clone());
    }
    Merge::Store(ChapterProgress {
        book: pulled.book.clone(),
        chapter: pulled.chapter.clone(),
        page: pulled.page,
        total_pages: pulled
            .total_pages
            .or_else(|| local.and_then(|row| row.total_pages)),
        completion: pulled.completion,
        revision: local.map_or(1, |row| row.revision.saturating_add(1)),
        sync: SyncState::Synced,
        server_stamp: Some(pulled.stamp.as_str().to_owned()),
    })
}

/// The account's row of a guest's row, for a chapter where the account has none.
///
/// It is unsynced and has no base, so the next push sends it. `None` for a guest row that waits for no push: a
/// development build left it, and it says nothing about a position.
#[must_use]
pub fn adopted(guest: &ChapterProgress) -> Option<ChapterProgress> {
    (guest.sync == SyncState::Unsynced).then(|| ChapterProgress {
        server_stamp: None,
        ..guest.clone()
    })
}

/// Why a run, or the request of one, stored nothing: the cursor and the rows of that request are
/// as before it. What earlier requests of the run stored stays.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SyncError {
    /// The request failed.
    #[error("the sync request failed")]
    Request(ErrorCode),
    /// The server answered "too many requests", and with this wait when it named one.
    #[error("too many requests")]
    Throttled(Option<Duration>),
    /// A pulled row has no stamp of the server, or one that cannot be ordered.
    #[error("a pulled row has no server stamp")]
    NoStamp,
    /// The answer is not the one of the request.
    #[error("the answer of the sync is malformed")]
    Malformed,
    /// The answer does not say one result for each row sent.
    #[error("the answer of the push does not answer every row")]
    Incomplete,
    /// Nothing could be written: the scope is stale or cancelled, or the store failed.
    #[error(transparent)]
    Write(#[from] WriteError),
}

impl From<ProgressError> for SyncError {
    fn from(failed: ProgressError) -> Self {
        Self::Write(failed.into())
    }
}

/// The future of a [`SyncServer`] call.
pub type SyncFuture<'call, T> = Pin<Box<dyn Future<Output = Result<T, SyncError>> + Send + 'call>>;

/// The server's half of the sync. A request is sent only while the session is the one of
/// `scope`.
pub trait SyncServer: Send + Sync + fmt::Debug {
    /// The time to leave between two calls of [`SyncServer::mark_one`], for the limits of the
    /// server.
    fn mark_gap(&self) -> Duration {
        Duration::ZERO
    }

    /// The rows of the scope's user that changed since `since`, all of them for `None`.
    fn pull<'call>(
        &'call self,
        scope: &'call Scope,
        since: Option<&'call str>,
    ) -> SyncFuture<'call, PullAnswer>;

    /// Sends the rows of `pushed`, after the cursor, at most [`ROWS_PER_PUSH`](crate::domain::ROWS_PER_PUSH) of them, and pulls as [`SyncServer::pull`] does,
    /// in one request.
    fn push<'call>(
        &'call self,
        scope: &'call Scope,
        pushed: (Option<&'call str>, &'call [ChapterProgress]),
    ) -> SyncFuture<'call, PushAnswer>;

    /// Marks the chapters read, at most [`MARKS_PER_BATCH`](crate::domain::MARKS_PER_BATCH).
    fn mark_batch<'call>(
        &'call self,
        scope: &'call Scope,
        chapters: &'call [ChapterId],
    ) -> SyncFuture<'call, BatchAnswer>;

    /// Marks one chapter read, for a server without the batch.
    fn mark_one<'call>(
        &'call self,
        scope: &'call Scope,
        chapter: &'call ChapterId,
    ) -> SyncFuture<'call, MarkOutcome>;
}
