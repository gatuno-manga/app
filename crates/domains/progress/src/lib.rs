//! The progress domain crate: reading progress and read marks, kept on this device first.
//!
//! A row is keyed by (user, chapter) and carries the page, a completion state (reading or
//! completed), a local revision, a sync state (unsynced or synced) and a slot for the server's
//! stamp. A guest has a key of their own ([`UserKey::Guest`]); every call takes the key from
//! its caller and none reads the auth state. A save bumps the revision and sets the row
//! unsynced.
//!
//! The local save rules (`READ-C23`, `READ-C24`, `SYNC-C6`): progress is saved on open and on
//! every page change; the highest page wins and completed never goes back to reading; a text
//! chapter is completed on open and the last page of an image chapter completes it. The read
//! rule (`READ-C25`) is [`counts_as_read`], in integers: completed, or `(page + 1) * 5 >=
//! total * 4`. The once-per-opened-session guard is the reader's. Read marks are rows of their
//! own with a revision, one per (user, chapter), and a guest's mark stays under the guest key and
//! is never queued: [`Progress::unsynced_read_marks`] and [`Progress::unsynced_progress`] are empty
//! for a guest (`READ-G5`; adoption at sign-in is the pull's).
//!
//! Queries: the last-read chapter of a book, all progress of a book and up to 10 most recent
//! books (`READ-C27`). Nothing here calls the server, so a save succeeds with it unreachable.
//! Chapters belong to `content`, which stores no `read`, `completed` or page.
//!
//! The tables are the crate's own migration set ([`Progress::set`]); they live in the store
//! directory, so a server change removes them with no code here, and sign-out keeps them, a
//! second user seeing none of the first's rows. The crate has no wipe hook and exports nothing
//! over `UniFFI`.

pub mod adapters;
pub mod application;
pub mod domain;

pub use adapters::StoredProgress;
pub use application::Progress;
pub use domain::{
    ChapterProgress, ChapterRef, Completion, ProgressError, ProgressStore, RECENT_BOOKS_LIMIT,
    ReadMark, Save, SyncState, Target, UserKey, counts_as_read,
};

use std::sync::Arc;

use gatuno_store::{Database, MigrationSet, Migrations, Tier};

use crate::adapters::MIGRATIONS;

impl Progress {
    /// The progress object over the store, which the crate's set ([`Progress::set`]) migrated.
    #[must_use]
    pub fn build(database: Arc<Database>) -> Self {
        Self::new(Arc::new(StoredProgress::new(database)))
    }
}

impl Migrations for Progress {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-progress", Tier::Domain, MIGRATIONS)
    }
}
