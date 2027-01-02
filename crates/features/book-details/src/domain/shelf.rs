//! What the screen shows and offers of the downloads of the book: the tap of a chapter, the
//! selection, the summary strip and the book options. Pure functions of the records of
//! `downloads` and of the chapters loaded; every count is over the states the rows show.

use gatuno_core::{ChapterId, ErrorCode};
use gatuno_downloads::{ByteCount, Failure, Queued, Request, Setting, State, Summary, Waiting};

use crate::domain::model::{ChapterRow, Openable};

/// The record of one chapter, as the screen reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Saved {
    /// The chapter.
    pub chapter: ChapterId,
    /// The state of its download.
    pub state: State,
    /// The bytes of its finished files: what a delete frees.
    pub size: ByteCount,
}

/// Whether the server answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// It does.
    Online,
    /// It does not.
    Offline,
}

/// The records as they are shown (`DOWN-O2`).
///
/// With the server out of reach a chapter that is ready waits for the connection, also before a run of the queue has said so. A chapter held by
/// the network rule keeps that cause, as it does in the queue, and a running one is left to its
/// tries.
#[must_use]
pub fn shown(records: Vec<Saved>, link: Link) -> Vec<Saved> {
    let state = |state| match (state, link) {
        (State::QUEUED, Link::Offline) => State::Queued(Queued::Waiting(Waiting::Connection)),
        (other, _) => other,
    };
    let as_shown = |each: Saved| Saved {
        state: state(each.state),
        ..each
    };
    records.into_iter().map(as_shown).collect()
}

/// What a tap on the download indicator of a chapter does (`DOWN-C1`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tap {
    /// It asks for this: download, pause or resume.
    Ask(Request),
    /// It opens the options of a failed chapter: why it failed, Try again and Delete
    /// (`DOWN-C6`).
    FailedOptions(Failure),
    /// It opens the options of a downloaded chapter: its size, and Delete (`DOWN-C7`).
    DoneOptions(ByteCount),
}

/// The tap of a chapter; none for one with no download that the server has not ready, which has
/// no indicator (`BOOK-C16`).
#[must_use]
pub fn tap_of(saved: Option<&Saved>, openable: Openable) -> Option<Tap> {
    match (saved.map(|each| (each.state, each.size)), openable) {
        (None, Openable::NotReady(_)) => None,
        (None, Openable::Ready) => Some(Tap::Ask(Request::Download)),
        (Some((State::Queued(_) | State::Running(_), _)), _) => Some(Tap::Ask(Request::Pause)),
        (Some((State::Paused, _)), _) => Some(Tap::Ask(Request::Resume)),
        (Some((State::Failed(reason), _)), _) => Some(Tap::FailedOptions(reason)),
        (Some((State::Done, size)), _) => Some(Tap::DoneOptions(size)),
    }
}

/// Whether `asked` does something to the chapter of a row, as it is shown.
#[must_use]
pub fn fits(row: &ChapterRow, asked: Request) -> bool {
    match (asked, row.tap) {
        (Request::Retry, Some(Tap::FailedOptions(_))) => true,
        (Request::Delete, _) => row.download.is_some(),
        (_, tap) => tap == Some(Tap::Ask(asked)),
    }
}

/// Where a chapter stands in the selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    /// It cannot be picked: no action fits a chapter with no download that is not ready.
    Unavailable,
    /// Not picked.
    Unpicked,
    /// Picked.
    Picked,
}

/// `rows` with the picked ones marked, but those that cannot be.
#[must_use]
pub fn marked(rows: Vec<ChapterRow>, is_picked: impl Fn(&ChapterId) -> bool) -> Vec<ChapterRow> {
    let mark = |row: ChapterRow| match row.pick {
        Pick::Unpicked if is_picked(&row.chapter_id) => ChapterRow {
            pick: Pick::Picked,
            ..row
        },
        _ => row,
    };
    rows.into_iter().map(mark).collect()
}

/// What a delete takes away: what the screen says when it asks for the confirmation. The core
/// only describes it; the delete itself asks nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Removal {
    /// Chapters with a download, in any state.
    pub chapters: u32,
    /// The bytes of their files.
    pub size: ByteCount,
}

impl Removal {
    const fn with(self, size: ByteCount) -> Self {
        Self {
            chapters: self.chapters.saturating_add(1),
            size: self.size.plus(size),
        }
    }

    /// The removal of `sizes`; none when there is nothing to remove.
    fn of(sizes: impl Iterator<Item = ByteCount>) -> Option<Self> {
        let all = sizes.fold(Self::default(), Self::with);
        (all.chapters > 0).then_some(all)
    }
}

/// The chapters picked (`DOWN-C4`), and how many of them each action fits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Selected {
    /// Chapters picked, of those loaded.
    pub chapters: u32,
    /// Those Download queues.
    pub download: u32,
    /// Those Pause stops.
    pub pause: u32,
    /// Those Resume queues again.
    pub resume: u32,
    /// Those Retry queues again.
    pub retry: u32,
    /// What Delete takes away; none when no picked chapter has a download.
    pub removal: Option<Removal>,
}

impl Selected {
    const fn with(self, tap: Tap) -> Self {
        let more = Self {
            chapters: self.chapters.saturating_add(1),
            ..self
        };
        match tap {
            Tap::Ask(Request::Download) => Self {
                download: more.download.saturating_add(1),
                ..more
            },
            Tap::Ask(Request::Pause) => Self {
                pause: more.pause.saturating_add(1),
                ..more
            },
            Tap::Ask(Request::Resume) => Self {
                resume: more.resume.saturating_add(1),
                ..more
            },
            Tap::FailedOptions(_) => Self {
                retry: more.retry.saturating_add(1),
                ..more
            },
            Tap::Ask(_) | Tap::DoneOptions(_) => more,
        }
    }

    /// The selection of the rows that are picked. The action that fits a chapter is the one of
    /// its tap, so the bar and the indicators never disagree.
    #[must_use]
    pub fn of(rows: &[ChapterRow]) -> Self {
        let picked = || rows.iter().filter(|row| row.pick == Pick::Picked);
        let counted = picked()
            .filter_map(|row| row.tap)
            .fold(Self::default(), Self::with);
        let held = picked().filter(|row| row.download.is_some());
        Self {
            removal: Removal::of(held.map(|row| row.size)),
            ..counted
        }
    }
}

/// What the summary strip says of the downloads of the book (`DOWN-C5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Chapters are queued or being transferred.
    Downloading {
        /// How many, those held included.
        chapters: u32,
    },
    /// Every active chapter waits for the unmetered network of its rule (`DOWN-G3`).
    WaitingForUnmeteredNetwork {
        /// How many.
        chapters: u32,
    },
    /// Every active chapter is held, one at least by the connection.
    WaitingForConnection {
        /// How many.
        chapters: u32,
    },
    /// Nothing is active and some are paused.
    Paused {
        /// How many.
        chapters: u32,
    },
    /// Nothing is active or paused, and some failed.
    Failed {
        /// How many.
        chapters: u32,
    },
    /// Every one is done.
    Done,
}

impl Phase {
    const fn of(summary: &Summary) -> Self {
        let (all, held) = (summary.chapters, summary.held);
        let active = all.queued.saturating_add(all.running);
        let waiting = held.connection.saturating_add(held.unmetered_network);
        match (active, waiting, held.connection) {
            (0, _, _) => Self::at_rest(all.paused, all.failed),
            (chapters, waiting, _) if chapters != waiting => Self::Downloading { chapters },
            (chapters, _, 0) => Self::WaitingForUnmeteredNetwork { chapters },
            (chapters, _, _) => Self::WaitingForConnection { chapters },
        }
    }

    const fn at_rest(paused: u32, failed: u32) -> Self {
        match (paused, failed) {
            (0, 0) => Self::Done,
            (0, chapters) => Self::Failed { chapters },
            (chapters, _) => Self::Paused { chapters },
        }
    }

    /// The one action of the strip, asked for the whole book.
    const fn action(self) -> Option<Request> {
        match self {
            Self::Downloading { .. }
            | Self::WaitingForUnmeteredNetwork { .. }
            | Self::WaitingForConnection { .. } => Some(Request::Pause),
            Self::Paused { .. } => Some(Request::Resume),
            Self::Failed { .. } => Some(Request::Retry),
            Self::Done => None,
        }
    }
}

/// The summary strip (`DOWN-C5`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strip {
    /// Chapters downloaded.
    pub done: u32,
    /// Chapters of the book, never fewer than those with a download; none when nobody said.
    pub total: Option<u32>,
    /// The bytes of the chapters downloaded.
    pub size: ByteCount,
    /// What the downloads are doing.
    pub phase: Phase,
    /// Files finished of the active chapters.
    pub finished: u32,
    /// Files planned of the active chapters; 0 until one is planned.
    pub planned: u32,
    /// The one action that applies, for the whole book; none when all are done.
    pub action: Option<Request>,
}

impl Strip {
    /// The strip of the records of a book whose server states `total` chapters; none for a book
    /// with no download.
    #[must_use]
    pub fn of(records: &[Saved], total: Option<u32>) -> Option<Self> {
        let summary = Summary::of(records.iter().map(|each| each.state));
        let phase = Phase::of(&summary);
        let done = records.iter().filter(|each| each.state == State::Done);
        let held = u32::try_from(records.len()).unwrap_or(u32::MAX);
        (held > 0).then(|| Self {
            done: summary.chapters.done,
            total: total.map(|stated| stated.max(held)),
            size: done
                .map(|each| each.size)
                .fold(ByteCount::default(), ByteCount::plus),
            phase,
            finished: summary.progress.finished(),
            planned: summary.progress.planned(),
            action: phase.action(),
        })
    }
}

/// Whether the whole book can be asked for (`DOWN-C3`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DownloadAll {
    /// It can.
    Available,
    /// The chapter list is being read for one: asking again does nothing.
    Listing,
    /// Not now: the chapter list needs the server (`DOWN-O2`).
    NeedsServer,
}

/// Why an action did not do what was asked, until the screen dismisses it or another action is
/// asked for. Never a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// The automatic download is of a signed-in user: nothing was turned on (`DOWN-R2`).
    SignInNeeded,
    /// The whole book needs the server, which does not answer: nothing was queued (`DOWN-O2`).
    ServerNeeded,
    /// These many chapters could not be changed; the others were.
    Incomplete {
        /// The chapters.
        chapters: u32,
    },
    /// The server listed fewer chapters than it says the book has, so the whole book was not
    /// queued: only what it listed was.
    ListCutShort {
        /// The chapters listed.
        listed: u32,
        /// The chapters the server says there are.
        total: u32,
    },
    /// Nothing was done, for a shared code.
    Failed(ErrorCode),
}

/// The downloads of the book as the screen shows them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shelf {
    /// The summary strip; none for a book with no download.
    pub strip: Option<Strip>,
    /// The selection; none outside the selection mode.
    pub selected: Option<Selected>,
    /// The book option "Download all".
    pub download_all: DownloadAll,
    /// What the book option "Delete all downloads" takes away; none when there is nothing.
    pub removal: Option<Removal>,
    /// The book option "Auto download new chapters" (`DOWN-C14`).
    pub automatic: Setting,
    /// What the last action could not do.
    pub notice: Option<Notice>,
}

/// What the shelf is made of beside the rows.
#[derive(Debug, Clone, Copy)]
pub struct Holding<'data> {
    /// The records of the book, as they are shown.
    pub records: &'data [Saved],
    /// Those the strip counts: every one, or those of the chosen language (#1044).
    pub counted: &'data [Saved],
    /// The chapter count the server states, for the language counted.
    pub total: Option<u32>,
    /// The other values, which are shown as they are.
    pub said: Said,
}

/// The values of the shelf that no record says.
#[derive(Debug, Clone, Copy)]
pub struct Said {
    /// Whether the selection mode is on.
    pub mode: Mode,
    /// Whether the whole book can be asked for.
    pub download_all: DownloadAll,
    /// The value of the automatic download.
    pub automatic: Setting,
    /// What the last action could not do.
    pub notice: Option<Notice>,
}

/// Whether chapters are being picked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A tap opens a chapter.
    Reading,
    /// A tap picks one.
    Selecting,
}

impl Shelf {
    /// The shelf of the book whose loaded chapters are `rows`.
    #[must_use]
    pub fn of(rows: &[ChapterRow], holding: &Holding<'_>) -> Self {
        let said = holding.said;
        let sizes = holding.records.iter().map(|each| each.size);
        Self {
            strip: Strip::of(holding.counted, holding.total),
            selected: (said.mode == Mode::Selecting).then(|| Selected::of(rows)),
            download_all: said.download_all,
            removal: Removal::of(sizes),
            automatic: said.automatic,
            notice: said.notice,
        }
    }
}
