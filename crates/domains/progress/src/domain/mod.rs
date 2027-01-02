//! The domain of the progress crate.
//!
//! It holds who a row belongs to, the save rules, the read rule, the typed failure and the port.
//! It imports `gatuno-core`, the types of `gatuno-content`, std and
//! `thiserror` only.

mod error;
mod history;
mod marks;
mod ports;
mod position;
mod progress;
mod pull;
mod push;
mod schedule;
mod scope;
mod signals;
mod stamp;
mod user;

pub use crate::domain::error::{ProgressError, WriteError};
pub use crate::domain::history::{
    Days, HistoryCursor, HistoryEntry, HistoryPage, HistoryQuery, HistoryStore, ReadRow, Zone,
};
pub use crate::domain::marks::{
    BatchAnswer, MARKS_PER_BATCH, MAX_REFUSALS, MarkOutcome, SINGLES_PER_RUN,
};
pub use crate::domain::ports::{Answered, Applied, Prepared, ProgressStore};
pub use crate::domain::position::{
    BookPosition, Known, Local, PositionStore, ReachedChapter, Reading,
};
pub use crate::domain::progress::{
    ChapterProgress, ChapterRef, Completion, RECENT_BOOKS_LIMIT, ReadMark, Save, SyncState, Target,
    counts_as_read,
};
pub use crate::domain::pull::{
    Merge, Pull, PullAnswer, PulledRow, RowState, SyncError, SyncFuture, SyncServer, adopted, merge,
};
pub use crate::domain::push::{
    Again, Elsewhere, Outcome, PushAnswer, ROWS_PER_PUSH, Resend, Sent, Settlement, Unanswered,
    Write, settle,
};
pub use crate::domain::schedule::{
    Ask, Ended, Link, RETRY_FIRST, RETRY_LIMIT, SAVE_LIMIT, SAVE_PAUSE, Schedule, Start,
    TRANSITION_GAP, Waiting,
};
pub use crate::domain::scope::{Scope, ScopeSource};
pub use crate::domain::signals::{Conditions, Server, Shown, SyncSignals};
pub use crate::domain::stamp::Stamp;
pub use crate::domain::user::UserKey;
