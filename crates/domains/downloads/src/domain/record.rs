//! The record of a chapter and the summary of a book.

use gatuno_core::{BookId, ChapterId};

use crate::domain::file::FileRecord;
use crate::domain::state::{Completeness, Progress, Queued, State, Waiting};

/// What is stored of one chapter's download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// The chapter.
    pub chapter: ChapterId,
    /// Its book.
    pub book: BookId,
    /// Where the download is.
    pub state: State,
    /// The files of the chapter, in order; empty until the chapter is planned.
    pub files: Vec<FileRecord>,
}

impl Record {
    /// A chapter just queued.
    #[must_use]
    pub const fn queued(chapter: ChapterId, book: BookId) -> Self {
        Self {
            chapter,
            book,
            state: State::QUEUED,
            files: Vec::new(),
        }
    }

    /// Whether every file has its length stored.
    #[must_use]
    pub fn completeness(&self) -> Completeness {
        let missing = self.files.iter().find(|file| file.length.is_none());
        missing.map_or(Completeness::Complete, |_| Completeness::Incomplete)
    }
}

/// What a caller selects: chapters by id, or a whole book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// These chapters, which may be of any books.
    Chapters(Vec<ChapterId>),
    /// Every chapter of the book: for a download, those the server lists, loaded or not
    /// (`DOWN-C3`); for any other request, those that have a record.
    Book(BookId),
}

/// How many chapters of a book are in each state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tally {
    /// Chapters in the queue, held or not.
    pub queued: u32,
    /// Chapters being transferred.
    pub running: u32,
    /// Chapters paused.
    pub paused: u32,
    /// Chapters failed.
    pub failed: u32,
    /// Chapters done.
    pub done: u32,
}

/// How many queued chapters each cause holds back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Held {
    /// Held by the network rule.
    pub unmetered_network: u32,
    /// Held by the connection to the server.
    pub connection: u32,
}

/// The download summary of a book (`DOWN-C5`): the counts, the causes holding chapters back,
/// and the progress over the files of the chapters that are active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Summary {
    /// Chapters by state.
    pub chapters: Tally,
    /// Queued chapters by cause.
    pub held: Held,
    /// Files finished over files planned, of queued and running chapters.
    pub progress: Progress,
}

impl Summary {
    /// The summary of the given states.
    #[must_use]
    pub fn of(states: impl IntoIterator<Item = State>) -> Self {
        states.into_iter().fold(Self::default(), Self::with)
    }

    /// The summary with one more chapter in `state`.
    #[must_use]
    pub const fn with(self, state: State) -> Self {
        Self {
            chapters: self.chapters.with(state),
            held: self.held.with(state),
            progress: self.progress.plus(state.progress()),
        }
    }
}

impl Tally {
    const fn with(self, state: State) -> Self {
        match state {
            State::Queued(_) => Self {
                queued: self.queued.saturating_add(1),
                ..self
            },
            State::Running(_) => Self {
                running: self.running.saturating_add(1),
                ..self
            },
            State::Paused => Self {
                paused: self.paused.saturating_add(1),
                ..self
            },
            State::Failed(_) => Self {
                failed: self.failed.saturating_add(1),
                ..self
            },
            State::Done => Self {
                done: self.done.saturating_add(1),
                ..self
            },
        }
    }
}

impl Held {
    const fn with(self, state: State) -> Self {
        match state {
            State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)) => Self {
                unmetered_network: self.unmetered_network.saturating_add(1),
                ..self
            },
            State::Queued(Queued::Waiting(Waiting::Connection)) => Self {
                connection: self.connection.saturating_add(1),
                ..self
            },
            _ => self,
        }
    }
}
