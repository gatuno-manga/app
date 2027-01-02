//! The port of the reader over `progress`: what the session reports and the page it resumes at.
//! No message string and no Boolean: each answer is a variant.

use std::fmt;
use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};
use gatuno_progress::ChapterProgress;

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

/// `progress` as the reader uses it. The reader never reads the auth state: the scope comes
/// from `progress` when a session begins.
pub trait ProgressLog: Send + Sync + fmt::Debug {
    /// Starts the reports of one opened chapter, registered under the current scope so that a
    /// cancel of the scope stops them.
    fn begin(&self) -> Arc<dyn ProgressWriter>;

    /// The row of `chapter` for the current user or guest, which says where it resumes once the
    /// number of its pages is known. `None` when there is none or the store failed.
    fn kept(&self, chapter: &ChapterId) -> Option<ChapterProgress>;
}
