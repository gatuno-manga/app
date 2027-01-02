//! The domain of the progress crate.
//!
//! It holds who a row belongs to, the save rules, the read rule, the typed failure and the port.
//! It imports `gatuno-core`, the types of `gatuno-content`, std and
//! `thiserror` only.

mod error;
mod ports;
mod position;
mod progress;
mod pull;
mod scope;
mod stamp;
mod user;

pub use crate::domain::error::{ProgressError, WriteError};
pub use crate::domain::ports::ProgressStore;
pub use crate::domain::position::{
    BookPosition, Known, Local, PositionStore, ReachedChapter, Reading,
};
pub use crate::domain::progress::{
    ChapterProgress, ChapterRef, Completion, RECENT_BOOKS_LIMIT, ReadMark, Save, SyncState, Target,
    counts_as_read,
};
pub use crate::domain::pull::{
    Merge, Pull, PullAnswer, PullError, PullFuture, PulledRow, RowState, SyncServer, adopted, merge,
};
pub use crate::domain::scope::{Scope, ScopeSource};
pub use crate::domain::stamp::Stamp;
pub use crate::domain::user::UserKey;
