//! The port of the reader over `progress`: what the session reports and the page it resumes at.
//! No message string and no Boolean: each answer is a variant.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use gatuno_core::{BookId, ChapterId};
use gatuno_progress::{ChapterProgress, Elsewhere, Held};

use crate::domain::{ContentType, Source, TextReach};

/// A page reached in an opened chapter, with what `progress` needs to judge it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reached {
    /// The book of the chapter.
    pub book: BookId,
    /// The chapter.
    pub chapter: ChapterId,
    /// How the chapter is delivered.
    pub content_type: ContentType,
    /// The number of pages: those of the manifest (an image chapter) or those its words give (a
    /// text chapter).
    pub total_pages: Option<u32>,
    /// The page index the reader is on.
    pub page: u32,
    /// The furthest page the reader was on since the save before, which the chapter is judged by:
    /// pages that came while a save ran are not saved on their own, but they were reached.
    pub furthest: u32,
    /// How much of a text chapter was read, which says whether it is read and completed: a page
    /// of text is a part of it, not a place reached. [`TextReach::Partly`] for the other types.
    pub reach: TextReach,
    /// Where the chapter was opened from: a downloaded copy can be older than the chapter the
    /// row was made on (#983).
    pub source: Source,
}

/// Whether the chapter counts as read after a save: completed, or 80% of the pages by the rule
/// of `progress`, or, for a text chapter, 80% of its read part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ReadState {
    /// Not read yet.
    Unread,
    /// Read: the reader asks for the read mark, once per opened chapter.
    Read,
}

/// What a save that gives way to a row stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Opened {
    /// The page is stored.
    First(ReadState),
    /// The chapter had a row, which is as it was.
    Again,
}

/// Why a report stored nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReportFailure {
    /// The scope was cancelled (a sign-out): no later report of this session is stored either.
    Stopped,
    /// The scope changed under the session (a guest signed in, or the user changed): the writer
    /// is out of date, and a new one under the new scope may store.
    Superseded,
    /// The store failed; a later report may succeed. The text names the error: no page, no
    /// user and no path.
    Failed(String),
}

/// The reports of one opened chapter, all under the scope the session started in.
pub trait ProgressWriter: Send + Sync + fmt::Debug {
    /// Saves the page the chapter was opened at, when it has no row yet.
    ///
    /// # Errors
    ///
    /// [`ReportFailure`] says why nothing was stored.
    fn open(&self, reached: &Reached) -> Result<Opened, ReportFailure>;

    /// Saves the page of a user who arrived while the chapter was being read, when they have no
    /// row of their own.
    ///
    /// # Errors
    ///
    /// [`ReportFailure`] says why nothing was stored.
    fn take_over(&self, reached: &Reached) -> Result<Opened, ReportFailure>;

    /// Saves the page reached, also one below the stored one.
    ///
    /// # Errors
    ///
    /// [`ReportFailure`] says why nothing was stored.
    fn save(&self, reached: &Reached) -> Result<ReadState, ReportFailure>;

    /// Saves the page of a chapter that has only one, which was shown: it is the end of the
    /// chapter. A row that is completed stays as it is.
    ///
    /// # Errors
    ///
    /// [`ReportFailure`] says why nothing was stored.
    fn show_only(&self, reached: &Reached) -> Result<Opened, ReportFailure>;

    /// Asks for the read mark of the chapter.
    ///
    /// # Errors
    ///
    /// [`ReportFailure`] says why nothing was stored.
    fn mark_read(&self, reached: &Reached) -> Result<(), ReportFailure>;
}

/// A position of the server that arrives this long after the chapter is shown, at the latest,
/// moves a reader that has not moved (`READ-C31`).
pub const FOLLOW_WINDOW: Duration = Duration::from_secs(5);

/// The next position [`Following::news`] waits for.
pub type News<'wait> = Pin<Box<dyn Future<Output = Option<Elsewhere>> + Send + 'wait>>;

/// One reader of one chapter, as `progress` knows it: it is told of every position of the server
/// it does not have, and no move of the chapter is kept until it says it has it.
pub trait Following: Send + fmt::Debug {
    /// Waits for such a position; `None` when there can be none any more.
    fn news(&mut self) -> News<'_>;

    /// The reader has the position given last, whether it went there or not. Says whether a move
    /// of it was held back meanwhile, which is then the reader's to save again.
    fn seen(&mut self) -> Held;

    /// What says whether the reader is on the screen.
    fn attendance(&self) -> Box<dyn Attending>;
}

/// Whether a reader is on the screen, or was left for another one.
pub trait Attending: Send + Sync + fmt::Debug {
    /// It was left: what waits is sent now, and the reader counts as read for that send only.
    fn left(&self);

    /// The user is on it again.
    fn back(&self);
}

/// `progress` as the reader uses it. The reader never reads the auth state: the scope comes
/// from `progress` when a session begins.
pub trait ProgressLog: Send + Sync + fmt::Debug {
    /// Starts the reports of one opened chapter, registered under the current scope so that a
    /// cancel of the scope stops them.
    fn begin(&self) -> Arc<dyn ProgressWriter>;

    /// The row of `chapter` for the current user or guest, which says where it resumes once the
    /// number of its pages is known. `None` when there is none or the store failed.
    fn kept(&self, chapter: &ChapterId) -> Option<ChapterProgress>;

    /// Registers a reader of `chapter` for as long as the answer lives. Asked before the kept row
    /// is read, so that no position that arrives between the two is missed.
    fn follow(&self, _chapter: &ChapterId) -> Option<Box<dyn Following>> {
        None
    }

    /// A chapter that has pages was opened: a run starts beside it.
    fn opened(&self) {}

    /// The reader was left or changed chapter: what waits is sent now.
    fn send_now(&self) {}
}
