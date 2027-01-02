//! The record of a chapter and the summary of a book.

use gatuno_core::{BookId, ChapterId, UserId};

use crate::domain::file::{ByteCount, FileRecord};
use crate::domain::state::{Completeness, Progress, Queued, State, Waiting};
use crate::domain::transfer::Source;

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

    /// Whether the chapter is queued, held or running.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        matches!(self.state, State::Queued(_) | State::Running(_))
    }

    /// The bytes of the files that are finished, whatever the state: what a delete frees, unless
    /// another owner holds the chapter too.
    #[must_use]
    pub fn size(&self) -> ByteCount {
        let lengths = self.files.iter().filter_map(|file| file.length);
        lengths.fold(ByteCount::default(), ByteCount::plus)
    }

    /// Whether every file has its length stored.
    #[must_use]
    pub fn completeness(&self) -> Completeness {
        let missing = self.files.iter().find(|file| file.length.is_none());
        missing.map_or(Completeness::Complete, |_| Completeness::Incomplete)
    }

    /// Whether the record finished exactly the files `sources` names, each with the size the
    /// manifest states. A manifest that leaves a size out proves nothing, so it matches none.
    #[must_use]
    pub fn finished_all(&self, sources: &[Source]) -> bool {
        let mut pairs = self.files.iter().zip(sources);
        self.files.len() == sources.len() && pairs.all(|(file, source)| is_whole(file, source))
    }
}

/// Whether the file is finished under the name of the source, with the size it states.
fn is_whole(file: &FileRecord, source: &Source) -> bool {
    file.name == source.name && file.length.is_some() && file.length == source.size
}

/// What a caller selects: chapters by id, or a whole book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Selection {
    /// These chapters, which may be of any books.
    Chapters(Vec<ChapterId>),
    /// Every chapter of the book: for a download, those the server lists, loaded or not
    /// (`DOWN-C3`); for any other request, those that have a record.
    Book(BookId),
    /// The chapters of one language of a book (#1044), as [`Selection::Book`] chooses them. A
    /// pause of it also stops what is still being queued of that language.
    Language {
        /// The book.
        book: BookId,
        /// The language, as the server names it.
        language: String,
    },
}

impl Selection {
    /// The book and the language of a selection of one language.
    #[must_use]
    pub const fn one_language(&self) -> Option<(&BookId, &str)> {
        match self {
            Self::Language { book, language } => Some((book, language.as_str())),
            Self::Chapters(_) | Self::Book(_) => None,
        }
    }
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

    /// The sum of two summaries, of different chapters.
    #[must_use]
    pub const fn plus(self, other: Self) -> Self {
        let (own, more) = (self.chapters, other.chapters);
        Self {
            chapters: Tally {
                queued: own.queued.saturating_add(more.queued),
                running: own.running.saturating_add(more.running),
                paused: own.paused.saturating_add(more.paused),
                failed: own.failed.saturating_add(more.failed),
                done: own.done.saturating_add(more.done),
            },
            held: self.held.plus(other.held),
            progress: self.progress.plus(other.progress),
        }
    }

    /// The summary with one more chapter in `state`.
    #[must_use]
    pub const fn with(self, state: State) -> Self {
        self.with_many(state, 1)
    }

    /// The summary with `count` more chapters in `state`, which has the progress of all of them.
    #[must_use]
    pub const fn with_many(self, state: State, count: u32) -> Self {
        Self {
            chapters: self.chapters.with(state, count),
            held: self.held.with(state, count),
            progress: self.progress.plus(state.progress()),
        }
    }
}

impl Tally {
    const fn with(self, state: State, count: u32) -> Self {
        match state {
            State::Queued(_) => Self {
                queued: self.queued.saturating_add(count),
                ..self
            },
            State::Running(_) => Self {
                running: self.running.saturating_add(count),
                ..self
            },
            State::Paused => Self {
                paused: self.paused.saturating_add(count),
                ..self
            },
            State::Failed(_) => Self {
                failed: self.failed.saturating_add(count),
                ..self
            },
            State::Done => Self {
                done: self.done.saturating_add(count),
                ..self
            },
        }
    }
}

impl Held {
    const fn plus(self, other: Self) -> Self {
        let by_network = self.unmetered_network;
        Self {
            unmetered_network: by_network.saturating_add(other.unmetered_network),
            connection: self.connection.saturating_add(other.connection),
        }
    }

    const fn with(self, state: State, count: u32) -> Self {
        match state {
            State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)) => Self {
                unmetered_network: self.unmetered_network.saturating_add(count),
                ..self
            },
            State::Queued(Queued::Waiting(Waiting::Connection)) => Self {
                connection: self.connection.saturating_add(count),
                ..self
            },
            _ => self,
        }
    }
}

/// What the queue asks of a run (#569).
///
/// A chapter queued and ready, or running, is [`Work::Pending`]: a run, with its foreground
/// notification, is worth it. A chapter held by the connection or by the rule of its book type is
/// not: a service that stays up for a chapter that cannot start would run until the system times
/// it out, over and over. It is [`Work::HeldByConnection`] or [`Work::HeldByNetwork`] instead,
/// which tells the shell what to wait for: the engine re-reads the network and the rules only
/// inside a run, so the shell starts a short run when the system says the cause may have passed
/// (`DOWN-O3`, `DOWN-G3`), and that run ends by itself if it did not. A paused, failed or done
/// chapter is not work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Work {
    /// Nothing is queued or running.
    #[default]
    Idle,
    /// At least one chapter is ready to start or running.
    Pending,
    /// No chapter is ready, and one waits for the server to be reachable.
    HeldByConnection,
    /// No chapter is ready, and one waits for the unmetered network its rule asks for.
    HeldByNetwork,
}

impl Work {
    /// The work the given states leave; a run beats a wait, and the connection comes before the
    /// rule, as it does for the engine.
    #[must_use]
    pub fn of(states: impl IntoIterator<Item = State>) -> Self {
        let each = states.into_iter().map(Self::of_state);
        each.fold(Self::Idle, Self::stronger)
    }

    const fn of_state(state: State) -> Self {
        match state {
            State::Queued(Queued::Ready) | State::Running(_) => Self::Pending,
            State::Queued(Queued::Waiting(Waiting::Connection)) => Self::HeldByConnection,
            State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)) => Self::HeldByNetwork,
            _ => Self::Idle,
        }
    }

    fn stronger(self, other: Self) -> Self {
        std::cmp::max_by_key(self, other, |work| work.rank())
    }

    const fn rank(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::HeldByNetwork => 1,
            Self::HeldByConnection => 2,
            Self::Pending => 3,
        }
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
