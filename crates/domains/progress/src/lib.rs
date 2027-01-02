//! The progress domain crate: reading progress and read marks, kept on this device first.
//!
//! A row is keyed by (user, chapter) and carries the page, a completion state (reading or
//! completed), a local revision, a sync state (unsynced or synced) and a slot for the server's
//! stamp. A guest has a key of their own ([`UserKey::Guest`]); a read takes the key from its
//! caller, a write takes the [`Scope`] it started in, and none reads the auth state. A save
//! bumps the revision and sets the row unsynced.
//!
//! Scope and cancel: [`Progress::begin`] reads the session's (generation, user) as a [`Scope`]
//! and registers an [`Operation`] under it. A write under a scope older than the session's
//! stores nothing and returns [`WriteError::Stale`], the check and the write being one store
//! transaction. [`Progress::cancel`] stops every operation of a scope and returns at once; the
//! sign-out sequence calls it after the generation is bumped. A scope read after a new sign-in
//! is another scope, so it is not stopped by the cancel of the first.
//!
//! The local save rules (`READ-C23`, `READ-C24`, `SYNC-C6`): the newest save wins as a whole, so
//! going back lowers the page; only completed is never taken back. Opening a chapter stores its
//! first page when there is no row ([`Progress::open`]) and nothing otherwise. The last page
//! completes a page image chapter, and the end of the text a text chapter. One function says that
//! a chapter of a kind is finished, for its reopening at the top and for the action that goes on
//! to the next ([`ChapterProgress::is_finished`]). The read rule (`READ-C25`) of a row is
//! [`ChapterProgress::counts_as_read`]: for images, in integers, completed or `(page + 1) * 5 >=
//! total * 4` ([`counts_as_read`]); for a text, completed. The once-per-opened-session guard is the reader's. Read marks are rows of their
//! own with a revision, one per (user, chapter), and a guest's mark stays under the guest key and
//! is never queued: [`Progress::unsynced_read_marks`] and [`Progress::unsynced_progress`] are empty
//! for a guest (`READ-G5`).
//!
//! Pull ([`Operation::pull`] over [`HttpSync`]): the rows the server changed since the cursor of
//! the user are merged by its stamps ([`merge`]) in one transaction with the new cursor and the
//! adoption of the guest's rows ([`adopted`]) and read marks (`SYNC-C4`, `READ-C26`, `READ-G5`).
//! An unsynced row keeps the stamp it was read on, and a save
//! of a chapter deleted on the server takes the stamp of that delete: in both cases
//! [`ChapterProgress::server_stamp`] is the base a push sends (#487). Until a pull adopts them, a
//! signed-in user reads the guest's progress rows where they have none, so that opening such a
//! chapter stores nothing ([`Progress::open`]); a user who signs in while reading goes on with a
//! row of their own over it ([`Progress::take_over`]).
//!
//! A run ([`Operation::sync`], `SYNC-C2`, `SYNC-C15`) pushes the rows that wait with their
//! bases, at most [`ROWS_PER_PUSH`] per request, merges what the same answers pull and then sends
//! the read marks (`READ-G6`). [`settle`] is what each result of the server does to its row. A
//! reader says which chapter it has open ([`Progress::follow`]): its conflicts are then sent once
//! more, and it is told of a position of the server before its next move is kept and sent.
//!
//! Triggers (#568): [`Progress::start_sync`] starts the runs by the rule of [`Schedule`]: 10 s
//! after the last save and once a minute while saves go on, at once when a chapter is changed or
//! left ([`Progress::send_now`]) or the app goes to the background, when the user becomes signed
//! in with the server reachable, beside an opened chapter ([`Progress::opened`]), and again after
//! a failure. One run is active per [`Scope`]. A guest is never synced and starts no timer.
//!
//! The history ([`Progress::history`], #132) is one entry per book and day, read in pages from
//! the rows by the time each was read.
//!
//! Queries: the last-read chapter of a book, all progress of a book and up to 10 most recent
//! books (`READ-C27`). Only a run calls the server, so a save succeeds with it unreachable.
//! Chapters belong to `content`, which stores no `read`, `completed` or page.
//!
//! [`Progress::positions`] says how far a user is in many books at once (#952), for the cards and
//! the book page: the chapter read last and how many are read, of the local rows and of what
//! `content` cached of the server's answers.
//!
//! The tables are the crate's own migration set ([`Progress::set`]); they live in the store
//! directory, so a server change removes them with no code here, and sign-out keeps them, a
//! second user seeing none of the first's rows. The crate has no wipe hook and exports nothing
//! over `UniFFI`.

pub mod adapters;
pub mod application;
pub mod domain;

pub use adapters::{AppSignals, HttpSync, SessionScopes, StoredProgress};
pub use application::{
    Attendance, Cancelled, Changes, Held, Opening, Operation, Operations, Progress, Registration,
    Syncing,
};
pub use domain::{
    Again, Answered, Applied, Ask, BatchAnswer, BookPosition, ChapterProgress, ChapterRef,
    Completion, Conditions, Elsewhere, Ended, HistoryCursor, HistoryEntry, HistoryPage,
    HistoryQuery, HistoryStore, Link, MARKS_PER_BATCH, MAX_REFUSALS, MarkOutcome, Merge, Outcome,
    PositionStore, Prepared, ProgressError, ProgressStore, Pull, PullAnswer, PulledRow, PushAnswer,
    RECENT_BOOKS_LIMIT, RETRY_FIRST, RETRY_LIMIT, ROWS_PER_PUSH, ReachedChapter, ReadMark, Reading,
    Resend, RowState, SAVE_LIMIT, SAVE_PAUSE, SINGLES_PER_RUN, Save, Schedule, Scope, ScopeSource,
    Sent, Server, Settlement, Shown, Stamp, Start, SyncError, SyncFuture, SyncServer, SyncSignals,
    SyncState, TRANSITION_GAP, Target, Unanswered, UserKey, Waiting, Write, WriteError, Zone,
    adopted, counts_as_read, merge, settle,
};

use std::sync::Arc;

use gatuno_session::Session;
use gatuno_store::{Database, MigrationSet, Migrations, Tier};

use crate::adapters::MIGRATIONS;

impl Progress {
    /// The progress object over the store, which the crate's set ([`Progress::set`]) migrated,
    /// reading the scope of `session`.
    #[must_use]
    pub fn build(database: Arc<Database>, session: Arc<Session>) -> Self {
        let scopes: Arc<dyn ScopeSource> = Arc::new(SessionScopes::new(session));
        Self::new(
            Arc::new(StoredProgress::new(database, Arc::clone(&scopes))),
            scopes,
        )
    }
}

impl Migrations for Progress {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-progress", Tier::Domain, MIGRATIONS)
    }
}
