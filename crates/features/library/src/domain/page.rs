//! The state of the downloads page, built from what the user has of each book.

use std::hash::{DefaultHasher, Hash, Hasher};

use gatuno_content::BookFace;
use gatuno_core::{BookId, UserId};
use gatuno_downloads::{BookHolding, ByteCount, Failure, Request, Summary};

/// Less free space than this is said as little: 1 GB, as Android counts one.
pub const LOW_SPACE: ByteCount = ByteCount::new(1_000_000_000);

/// How many books the bar of the space names; the rest are one part.
pub const LARGEST: usize = 3;

/// Whether the server answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Link {
    /// It does.
    Online,
    /// It does not.
    Offline,
}

/// A book with a download, as it is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// What the user has of it.
    pub holding: BookHolding,
    /// Its title and cover; none when this device has the book no more.
    pub face: Option<BookFace>,
}

impl Item {
    /// The title, when it is known.
    #[must_use]
    pub fn title(&self) -> Option<&str> {
        self.face.as_ref().map(|face| face.title.as_str())
    }

    /// The item as it is shown. With the server out of reach a chapter that is ready waits for the
    /// connection, also before a run of the queue has said so, as on the book page (`DOWN-O2`).
    #[must_use]
    pub const fn seen(mut self, link: Link) -> Self {
        let Summary { chapters, held, .. } = self.holding.summary;
        self.holding.summary.held.connection = match link {
            Link::Online => held.connection,
            Link::Offline => chapters.queued.saturating_sub(held.unmetered_network),
        };
        self
    }
}

/// Where the chapters of a book stand, the one thing its row says. A running chapter says more than
/// one that waits, and that more than one that stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// These many are being downloaded.
    Downloading {
        /// The chapters.
        chapters: u32,
    },
    /// These many wait for their turn.
    Queued {
        /// The chapters.
        chapters: u32,
    },
    /// These many wait for the unmetered network of their rule (`DOWN-G3`).
    WaitingForUnmeteredNetwork {
        /// The chapters.
        chapters: u32,
    },
    /// These many wait, one at least for the server.
    WaitingForConnection {
        /// The chapters.
        chapters: u32,
    },
    /// These many failed.
    Failed {
        /// The chapters.
        chapters: u32,
    },
    /// These many are paused.
    Paused {
        /// The chapters.
        chapters: u32,
    },
    /// Every one is done.
    Settled,
}

/// The chapters of a summary that are ready and not running.
const fn ready(summary: &Summary) -> u32 {
    summary.chapters.queued.saturating_sub(waiting(summary))
}

const fn waiting(summary: &Summary) -> u32 {
    let held = summary.held;
    held.connection.saturating_add(held.unmetered_network)
}

impl Standing {
    /// The standing of a summary.
    #[must_use]
    pub const fn of(summary: &Summary) -> Self {
        let (chapters, ready) = (summary.chapters, ready(summary));
        match (chapters.running, ready, waiting(summary)) {
            (0, 0, 0) => Self::at_rest(chapters.failed, chapters.paused),
            (0, 0, waiting) => Self::held(waiting, summary.held.connection),
            (0, ready, _) => Self::Queued { chapters: ready },
            (running, _, _) => Self::Downloading { chapters: running },
        }
    }

    const fn held(chapters: u32, by_server: u32) -> Self {
        match by_server {
            0 => Self::WaitingForUnmeteredNetwork { chapters },
            _ => Self::WaitingForConnection { chapters },
        }
    }

    const fn at_rest(failed: u32, paused: u32) -> Self {
        match (failed, paused) {
            (0, 0) => Self::Settled,
            (0, chapters) => Self::Paused { chapters },
            (chapters, _) => Self::Failed { chapters },
        }
    }
}

/// How many chapters each action does something to; 0 is an action that is not offered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Offers {
    /// Those Pause stops.
    pub pause: u32,
    /// Those Resume queues again.
    pub resume: u32,
    /// Those Try again queues again.
    pub retry: u32,
}

impl Offers {
    const fn of(summary: &Summary) -> Self {
        let chapters = summary.chapters;
        Self {
            pause: chapters.queued.saturating_add(chapters.running),
            resume: chapters.paused,
            retry: chapters.failed,
        }
    }
}

/// What a delete takes away: what the page says when it asks for the confirmation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Removal {
    /// Books that leave the page.
    pub books: u32,
    /// Chapters with a download, in any state.
    pub chapters: u32,
    /// The bytes of their files.
    pub size: ByteCount,
}

impl Removal {
    const fn of(holding: &BookHolding) -> Self {
        Self {
            books: 1,
            chapters: held(&holding.summary),
            size: holding.size,
        }
    }

    const fn plus(self, other: Self) -> Self {
        Self {
            books: self.books.saturating_add(other.books),
            chapters: self.chapters.saturating_add(other.chapters),
            size: self.size.plus(other.size),
        }
    }
}

/// The chapters with a download, in any state.
const fn held(summary: &Summary) -> u32 {
    let chapters = summary.chapters;
    let active = chapters.queued.saturating_add(chapters.running);
    let stopped = chapters.paused.saturating_add(chapters.failed);
    active.saturating_add(stopped).saturating_add(chapters.done)
}

/// The row of a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookRow {
    /// The book.
    pub book: BookId,
    /// Its title; none when this device has the book no more.
    pub title: Option<String>,
    /// The URL of its cover.
    pub cover: Option<String>,
    /// Chapters downloaded.
    pub done: u32,
    /// Chapters of the book, never fewer than those with a download; none when nobody said.
    pub total: Option<u32>,
    /// What its files take, those of a chapter that is not done included.
    pub size: ByteCount,
    /// Where its chapters stand.
    pub standing: Standing,
    /// The actions.
    pub offers: Offers,
    /// What a delete takes away.
    pub removal: Removal,
}

impl From<&Item> for BookRow {
    fn from(item: &Item) -> Self {
        let (holding, face) = (&item.holding, item.face.as_ref());
        let summary = &holding.summary;
        let stated = face.and_then(|face| face.total_chapters);
        Self {
            book: holding.book.clone(),
            title: face.map(|face| face.title.clone()),
            cover: face.and_then(|face| face.cover.clone()),
            done: summary.chapters.done,
            total: stated.map(|total| total.max(held(summary))),
            size: holding.size,
            standing: Standing::of(summary),
            offers: Offers::of(summary),
            removal: Removal::of(holding),
        }
    }
}

/// Whether there is room for more.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Room {
    /// There is, or the device does not say.
    Enough,
    /// Less than [`LOW_SPACE`] is free.
    Low,
}

/// A part of the bar of the space: one book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portion {
    /// The title, when it is known.
    pub title: Option<String>,
    /// What it takes.
    pub size: ByteCount,
}

/// The part of the books the bar does not name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Others {
    /// How many.
    pub books: u32,
    /// What they take.
    pub size: ByteCount,
}

/// The space of the device, and what the downloads take of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Space {
    /// The sum of the sizes of the rows.
    pub used: ByteCount,
    /// What is free; none when the device does not say.
    pub free: Option<ByteCount>,
    /// Whether that is little.
    pub room: Room,
    /// The books that take the most, the largest first.
    pub largest: Vec<Portion>,
    /// The rest of those that take anything.
    pub others: Option<Others>,
}

impl Space {
    fn of(items: &[Item], free: Option<ByteCount>) -> Self {
        let mut sized: Vec<&Item> = items.iter().filter(|each| takes(each)).collect();
        sized.sort_by_key(|each| std::cmp::Reverse(each.holding.size.get()));
        let (named, rest) = sized.split_at(sized.len().min(LARGEST));
        let portion = |each: &&Item| Portion {
            title: each.title().map(str::to_owned),
            size: each.holding.size,
        };
        Self {
            used: sum(&sized),
            free,
            room: room(free),
            largest: named.iter().map(portion).collect(),
            others: (!rest.is_empty()).then(|| Others {
                books: count(rest.len()),
                size: sum(rest),
            }),
        }
    }
}

const fn takes(item: &Item) -> bool {
    item.holding.size.get() > 0
}

fn sum(items: &[&Item]) -> ByteCount {
    let sizes = items.iter().map(|each| each.holding.size);
    sizes.fold(ByteCount::default(), ByteCount::plus)
}

const fn room(free: Option<ByteCount>) -> Room {
    match free {
        Some(left) if left.get() < LOW_SPACE.get() => Room::Low,
        _ => Room::Enough,
    }
}

fn count(length: usize) -> u32 {
    u32::try_from(length).unwrap_or(u32::MAX)
}

/// What the queue does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// Chapters are being downloaded.
    Downloading,
    /// Chapters are ready and none runs yet.
    Queued,
    /// Every active one waits for the unmetered network of its rule.
    WaitingForUnmeteredNetwork,
    /// Every active one waits, one at least for the server.
    WaitingForConnection,
    /// None is active and some are paused.
    Paused,
}

/// What runs, waits or is paused, over every book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Now {
    /// What the queue does.
    pub phase: Phase,
    /// The chapters that do it.
    pub chapters: u32,
    /// The active chapters that are not running, while some run.
    pub behind: u32,
    /// The books of all these chapters.
    pub books: u32,
    /// Files finished of the running chapters.
    pub finished: u32,
    /// Files planned of them; 0 until one is planned.
    pub planned: u32,
    /// The one action, for every book.
    pub action: Request,
}

impl Now {
    fn of(items: &[Item], all: &Summary) -> Option<Self> {
        let active = all.chapters.queued.saturating_add(all.chapters.running);
        let (phase, chapters) = phase(all)?;
        let (action, behind) = match phase {
            Phase::Paused => (Request::Resume, 0),
            Phase::Downloading => (Request::Pause, active.saturating_sub(chapters)),
            _ => (Request::Pause, 0),
        };
        let counts = |each: &&Item| is_in(phase, &each.holding.summary);
        Some(Self {
            phase,
            chapters,
            behind,
            books: count(items.iter().filter(counts).count()),
            finished: all.progress.finished(),
            planned: all.progress.planned(),
            action,
        })
    }
}

/// Whether a book has chapters the phase speaks of.
const fn is_in(phase: Phase, summary: &Summary) -> bool {
    let offers = Offers::of(summary);
    match phase {
        Phase::Paused => offers.resume > 0,
        _ => offers.pause > 0,
    }
}

/// The phase and its chapters; none when nothing is active or paused.
const fn phase(all: &Summary) -> Option<(Phase, u32)> {
    match Standing::of(all) {
        Standing::Downloading { chapters } => Some((Phase::Downloading, chapters)),
        // Those that wait are in the queue too.
        Standing::Queued { .. } => Some((Phase::Queued, all.chapters.queued)),
        Standing::WaitingForUnmeteredNetwork { chapters } => {
            Some((Phase::WaitingForUnmeteredNetwork, chapters))
        }
        Standing::WaitingForConnection { chapters } => {
            Some((Phase::WaitingForConnection, chapters))
        }
        // What failed is said apart, and hides no chapter that is paused.
        _ if all.chapters.paused > 0 => Some((Phase::Paused, all.chapters.paused)),
        _ => None,
    }
}

/// What failed, over every book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attention {
    /// The chapters.
    pub chapters: u32,
    /// Their books.
    pub books: u32,
    /// The title of the book, when it is one and its title is known.
    pub title: Option<String>,
    /// Why they failed, when all did for one reason.
    pub reason: Option<Failure>,
}

impl Attention {
    fn of(items: &[Item]) -> Option<Self> {
        let failed = |each: &&Item| each.holding.summary.chapters.failed > 0;
        let found: Vec<&Item> = items.iter().filter(failed).collect();
        let first = found.first()?;
        let reason = first.holding.failure;
        let is_shared = found.iter().all(|each| each.holding.failure == reason);
        let chapters = found
            .iter()
            .map(|each| each.holding.summary.chapters.failed);
        let title = first.title().filter(|_| found.len() == 1);
        Some(Self {
            chapters: chapters.fold(0, u32::saturating_add),
            books: count(found.len()),
            title: title.map(str::to_owned),
            reason: reason.filter(|_| is_shared),
        })
    }
}

/// What an action did not do, until the page dismisses it or another action is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    /// These many chapters could not be changed; the others were.
    Incomplete {
        /// The chapters.
        chapters: u32,
    },
}

/// Whose page it is, for who has to know that it is another user's now and may have seen nothing in
/// between: a question about the downloads of one user is not one about those of the next.
///
/// It is a digest and not an id: it says only whether two pages are of one user, also across two
/// processes of one build, since a question is there again after the process was recreated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Viewer(u64);

impl Viewer {
    /// The mark of `user`; none is the guest.
    #[must_use]
    pub fn of(user: Option<&UserId>) -> Self {
        // Its keys are fixed, so it gives the same in every process.
        let mut digest = DefaultHasher::new();
        user.map(UserId::as_str).hash(&mut digest);
        Self(digest.finish())
    }

    /// The number of the mark.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// The page with its books. One with no book is the empty view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Whose downloads they are.
    pub viewer: Viewer,
    /// The space.
    pub space: Space,
    /// What runs; none when nothing is active or paused.
    pub now: Option<Now>,
    /// What failed; none when nothing did.
    pub attention: Option<Attention>,
    /// The rows, in the order of the arrangement.
    pub books: Vec<BookRow>,
    /// What a delete of everything takes away.
    pub removal: Removal,
    /// What the last action did not do.
    pub notice: Option<Notice>,
}

/// What the page shows beside the records.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Seen {
    /// Whose downloads they are.
    pub viewer: Viewer,
    /// The free space.
    pub free: Option<ByteCount>,
    /// What the last action did not do.
    pub notice: Option<Notice>,
}

impl Page {
    /// The page of `items`, which are in the order they are shown in and as they are shown
    /// ([`Item::seen`]).
    #[must_use]
    pub fn of(items: &[Item], seen: Seen) -> Self {
        let summaries = items.iter().map(|each| each.holding.summary);
        let all = summaries.fold(Summary::default(), Summary::plus);
        let removals = items.iter().map(|each| Removal::of(&each.holding));
        Self {
            viewer: seen.viewer,
            space: Space::of(items, seen.free),
            now: Now::of(items, &all),
            attention: Attention::of(items),
            books: items.iter().map(BookRow::from).collect(),
            removal: removals.fold(Removal::default(), Removal::plus),
            notice: seen.notice,
        }
    }
}

/// What the screen shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum State {
    /// The records were not read yet for the user of the session.
    #[default]
    Loading,
    /// They could not be read.
    Failed,
    /// The page.
    Loaded(Box<Page>),
}
