//! The record of a chapter and the summary of a book.

use gatuno_core::{BookId, ChapterId, UserId};

use crate::domain::file::{ByteCount, FileRecord};
use crate::domain::state::{Completeness, Progress, Queued, State, Waiting};

/// Whose download a record is: the guest, or a signed-in account. A record is of one owner, and
/// only that owner, while it is the user of the session, sees it, runs it or counts it (#761).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Owner {
    /// Not signed in.
    Guest,
    /// A signed-in account.
    User(UserId),
}

impl Owner {
    /// The text stored in the `owner` column: the same as the progress crate's user key, the
    /// word `guest` or the user id (a hyphenated UUID, so never the word).
    const GUEST: &'static str = "guest";

    /// The owner of a request scope's user: `None` is the guest.
    #[must_use]
    pub fn of(user: Option<&UserId>) -> Self {
        user.map_or(Self::Guest, |account| Self::User(account.clone()))
    }

    /// The text stored.
    #[must_use]
    pub fn as_text(&self) -> &str {
        match self {
            Self::Guest => Self::GUEST,
            Self::User(account) => account.as_str(),
        }
    }

    /// The owner a stored text names; `None` for a text that is neither the guest nor an id.
    #[must_use]
    pub fn from_text(text: &str) -> Option<Self> {
        let account = || UserId::new(text).ok().map(Self::User);
        (text == Self::GUEST)
            .then_some(Self::Guest)
            .or_else(account)
    }
}

/// What is stored of one chapter's download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    /// Whose download it is.
    pub owner: Owner,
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
    /// A chapter just queued, for the guest; a caller sets the owner when it is another.
    #[must_use]
    pub const fn queued(chapter: ChapterId, book: BookId) -> Self {
        Self {
            owner: Owner::Guest,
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

/// Whether the queue has chapters that a run could work on now (#569).
///
/// One is queued and ready, or running. A chapter held by the rule of its book type or by the connection, a paused, a
/// failed and a done one are not work: a foreground service that stays up for a chapter that
/// cannot start would run until the system times it out, over and over. A held chapter is let go
/// again by the next run, which re-reads the network and the rules when it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Work {
    /// Nothing is queued or running.
    #[default]
    Idle,
    /// At least one chapter is ready to start or running.
    Pending,
}

impl Work {
    /// The work the given states leave.
    #[must_use]
    pub fn of(states: impl IntoIterator<Item = State>) -> Self {
        let mut pending = states
            .into_iter()
            .filter(|state| matches!(state, State::Queued(Queued::Ready) | State::Running(_)));
        pending.next().map_or(Self::Idle, |_| Self::Pending)
    }
}

/// What is downloaded (`DOWN-C20`).
///
/// The chapters that are done, and the bytes of their files as stored when each got its final
/// name. A file being written is not counted, whatever it holds so far, and neither is a chapter
/// that is not done.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Totals {
    /// Chapters done.
    pub chapters: u32,
    /// Files of those chapters, each under its final name.
    pub files: u32,
    /// The bytes of those files.
    pub size: ByteCount,
}

impl Totals {
    /// The totals of the given records.
    #[must_use]
    pub fn of(records: impl IntoIterator<Item = Record>) -> Self {
        let done = records
            .into_iter()
            .filter(|record| record.state == State::Done);
        done.fold(Self::default(), |sum, record| sum.with(&record))
    }

    fn with(self, record: &Record) -> Self {
        let lengths: Vec<_> = record.files.iter().filter_map(|file| file.length).collect();
        Self {
            chapters: self.chapters.saturating_add(1),
            files: self
                .files
                .saturating_add(u32::try_from(lengths.len()).unwrap_or(u32::MAX)),
            size: lengths.into_iter().fold(self.size, ByteCount::plus),
        }
    }
}
