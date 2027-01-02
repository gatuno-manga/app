//! Automatic download of new chapters (`DOWN-C14` to `DOWN-C17`): the value of a book, the ledger
//! of the chapters already seen, the pure rule of what is new, and the ports the check reads.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::fmt;

use gatuno_core::{BookId, ChapterId, ErrorCode};

use crate::domain::error::StoreFailure;
use crate::domain::ports::PortFuture;

/// Whether a book downloads its new chapters by itself (`DOWN-C14`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Setting {
    /// It does not; the default.
    #[default]
    Disabled,
    /// It does.
    Enabled,
}

/// Whether some book of the user has automatic download on: what the periodic check of the shell
/// is scheduled for (`DOWN-C17`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Wanted {
    /// No book has it on.
    #[default]
    NotWanted,
    /// At least one book has it on.
    Wanted,
}

/// Whether the server has the content of a chapter, so that it can be downloaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Readiness {
    /// The server has it, or has nothing to scrape.
    Ready,
    /// The server is still scraping it, or the scraping failed.
    Pending,
}

/// A chapter as the check sees it on the server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The chapter.
    pub chapter: ChapterId,
    /// Whether it can be downloaded yet.
    pub readiness: Readiness,
    /// The language of the chapter, when the list says it (#1044).
    pub language: Option<String>,
}

/// The most chapters the list of many books gives of one: one that long can be cut.
const LISTING_CAP: usize = 200;

/// `listed` of the language `chosen` (#1044). Every one when none is chosen, and when not one of
/// them is of it: a choice the book no longer answers to must not stop its downloads for good.
#[must_use]
pub fn of_language(listed: Vec<Listed>, chosen: Option<&str>) -> Vec<Listed> {
    let has = listed.iter().any(|each| is_of(each, chosen));
    let chosen = chosen.filter(|_| has);
    listed
        .into_iter()
        .filter(|each| chosen.is_none() || is_of(each, chosen))
        .collect()
}

fn is_of(listed: &Listed, language: Option<&str>) -> bool {
    listed.language.as_deref() == language
}

/// A chapter list of a whole book that is shorter than the book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CutShort {
    /// The chapters listed.
    pub listed: u32,
    /// The chapters the server says there are.
    pub total: u32,
}

/// Whether the server gave fewer chapters than the `total` it states.
///
/// It gives at most 200 and says they are all (`gatuno-manga/api#111`). The count it states is of the language that has the most,
/// so a whole list is never shorter. A count from the cache can be old: pass `None` for it.
#[must_use]
pub fn cut_short(listed: &[Listed], total: Option<u32>) -> Option<CutShort> {
    let distinct: HashSet<_> = listed.iter().map(|each| &each.chapter).collect();
    let listed = u32::try_from(distinct.len()).unwrap_or(u32::MAX);
    let total = total.filter(|total| listed < *total)?;
    Some(CutShort { listed, total })
}

/// Whether the chapters that existed when automatic download was turned on are recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Baseline {
    /// Not yet: the next check records what is listed and queues nothing.
    Missing,
    /// Recorded: a chapter not seen is new.
    Taken,
}

/// The turn-on of a book: a number no other turn-on of the same owner has, so that a check can
/// tell that the book was turned off, or off and on again, while it ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Since(u64);

impl Since {
    /// Wraps the number the ledger gave a turn-on.
    #[must_use]
    pub const fn new(number: u64) -> Self {
        Self(number)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> u64 {
        self.0
    }
}

/// A book with automatic download on, with what the ledger knows of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tracked {
    /// The book.
    pub book: BookId,
    /// Whether its baseline is recorded.
    pub baseline: Baseline,
    /// Its turn-on.
    pub since: Since,
}

/// What a book already has: the chapters seen, and the ones with a download.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Known {
    /// Chapters seen by an earlier check: never queued by it.
    pub seen: HashSet<ChapterId>,
    /// Chapters that have a record of the user, queued by hand or paused: only recorded.
    pub held: HashSet<ChapterId>,
    /// The one language the user chose to see of the book (#1044); none is every language.
    pub language: Option<String>,
}

impl Known {
    /// The language the new chapters of `listed` must be of; none for every one. A list that
    /// is whole and has none of the chosen language counts as no choice, as in
    /// [`of_language`]; one that can be cut says nothing of what it lacks.
    fn chosen_in(&self, listed: &[Listed]) -> Option<&str> {
        let chosen = self.language.as_deref();
        let has = listed.iter().any(|each| is_of(each, chosen));
        chosen.filter(|_| has || listed.len() >= LISTING_CAP)
    }
}

/// What one book's check does with the chapters the server listed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Decision {
    /// The new chapters to queue, ready, in the server's order.
    pub queue: Vec<ChapterId>,
    /// The chapters to add to the seen set.
    pub record: BTreeSet<ChapterId>,
}

/// Picks the chapters of one book to queue (`DOWN-C14`, `DOWN-C15`).
///
/// Without a baseline every listed chapter is recorded and none is queued. Afterwards a chapter
/// not seen is new: queued and recorded once ready, one still being scraped waits for a later
/// check, and one that already has a download is only recorded, never resumed.
#[must_use]
pub fn decide(tracked: &Tracked, listed: &[Listed], known: &Known) -> Decision {
    match tracked.baseline {
        Baseline::Missing => Decision {
            queue: Vec::new(),
            record: listed.iter().map(|each| each.chapter.clone()).collect(),
        },
        Baseline::Taken => listed
            .iter()
            .filter(|each| !known.seen.contains(&each.chapter))
            .fold(Decision::default(), |decision, each| {
                take(decision, each, (known, known.chosen_in(listed)))
            }),
    }
}

fn take(
    mut decision: Decision,
    each: &Listed,
    (known, chosen): (&Known, Option<&str>),
) -> Decision {
    if known.held.contains(&each.chapter) || chosen.is_some_and(|_| !is_of(each, chosen)) {
        // Of another language than the chosen one: seen, so that choosing all of them later
        // does not queue what came out meanwhile.
        decision.record.insert(each.chapter.clone());
    } else if each.readiness == Readiness::Ready && decision.record.insert(each.chapter.clone()) {
        decision.queue.push(each.chapter.clone());
    }
    decision
}

/// Whether a write of the ledger applied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Recorded {
    /// It was written.
    Written,
    /// Nothing was written: the book was turned off, or off and on again, since the check read it.
    Stale,
}

/// The per-book values and the chapters seen, of the owner of the session now.
pub trait Ledger: Send + Sync + fmt::Debug {
    /// The books with automatic download on, never checked first, then the least recently
    /// checked (`DOWN-C16`).
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn tracked(&self) -> Result<Vec<Tracked>, StoreFailure>;

    /// A book, when it has automatic download on.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn find(&self, book: &BookId) -> Result<Option<Tracked>, StoreFailure>;

    /// Turns the book on, with no baseline and never checked; a book already on is left as it is.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not write it.
    fn turn_on(&self, book: &BookId) -> Result<(), StoreFailure>;

    /// Turns the book off and forgets what it had seen.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not write it.
    fn turn_off(&self, book: &BookId) -> Result<(), StoreFailure>;

    /// The chapters seen of a book.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn seen(&self, tracked: &Tracked) -> Result<HashSet<ChapterId>, StoreFailure>;

    /// Records a check of the book: `chapters` join its seen set, or replace it when the baseline
    /// was missing, which is then taken; the book counts as the most recently checked.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not write it.
    fn record(
        &self,
        tracked: &Tracked,
        chapters: &BTreeSet<ChapterId>,
    ) -> Result<Recorded, StoreFailure>;

    /// Records that the book was looked for and not found: it counts as checked, the seen set and
    /// the baseline stay as they were.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not write it.
    fn touch(&self, tracked: &Tracked) -> Result<Recorded, StoreFailure>;
}

/// The chapters of many books, as the server lists them.
pub type Listings = HashMap<BookId, Vec<Listed>>;

/// Why the chapters could not be listed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ListingError {
    /// The server could not be reached: the check did not happen (`DOWN-O5`).
    #[error("the server cannot be reached")]
    Offline,
    /// The request failed with a shared code.
    #[error("the chapters could not be listed: {0}")]
    Failed(ErrorCode),
}

/// The chapters of many books in one request (`DOWN-C16`).
pub trait Listing: Send + Sync + fmt::Debug {
    /// Lists the chapters of `books`, up to [`BATCH`] of them. A book the server does not return,
    /// or whose chapters it could not resolve, is not in the answer.
    fn list<'port>(
        &'port self,
        books: &'port [BookId],
    ) -> PortFuture<'port, Result<Listings, ListingError>>;
}

/// How many books one request lists (`DOWN-C16`).
pub const BATCH: usize = 50;

/// What stops a check before it starts (`DOWN-C17`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Standing {
    /// Nobody is signed in.
    SignedOut,
    /// A user is signed in and no server is set.
    NoServer,
    /// A user is signed in and a server is set.
    Ready,
}

/// Whether a check may run.
pub trait Standings: Send + Sync + fmt::Debug {
    /// The standing now.
    fn standing(&self) -> Standing;
}

/// What makes a check due.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signal {
    /// The app came to the foreground.
    Foreground,
    /// The server is reachable again.
    Reachable,
}

/// The signals that make a check due, as a value that changes.
pub trait Signals: Send + Sync + fmt::Debug {
    /// A handle that sees the signals from now on.
    fn watch(&self) -> Box<dyn SignalWatch>;
}

/// A handle on the signals.
pub trait SignalWatch: Send + fmt::Debug {
    /// Waits for the next signal; `None` when the sources are gone.
    fn next(&mut self) -> PortFuture<'_, Option<Signal>>;
}
