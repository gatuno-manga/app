//! What was asked to be queued and is not queued yet, so that a later delete or pause reaches it
//! whoever asked (#464).
//!
//! To queue a whole book is to read its list from the server and then write a record for each
//! chapter, which takes seconds. The user can delete or pause the book meanwhile, from another
//! screen or from the notification, and the last thing asked for is the one that holds. So what
//! starts downloads carries an [`Intent`], which the delete or the pause marks at the moment it is
//! asked for, and which is looked at before each chapter is written.
//!
//! The marks are memory under a lock of their own, which is never held during any other work: a
//! command of the main thread can take it.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::{BookId, ChapterId};

use crate::domain::{Request, Selection};

/// Whether an intent still holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Live,
    Stopped,
}

#[derive(Debug)]
struct Held {
    /// The book it is about; none when the caller did not say.
    book: Option<BookId>,
    standing: Standing,
    /// The chapters deleted since.
    spared: HashSet<ChapterId>,
}

#[derive(Debug, Default)]
struct Ledger {
    last: u64,
    held: HashMap<u64, Held>,
}

/// The intents of this process that are not over.
#[derive(Debug, Clone, Default)]
pub struct Intents(Arc<Mutex<Ledger>>);

impl Intents {
    fn ledger(&self) -> MutexGuard<'_, Ledger> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes that `asked` was asked for `selection`, chapters of `book` when that is known. A
    /// delete or a pause of a book stops the intents about it, and a delete of chapters takes them
    /// out of every one. What starts downloads gets an intent that lives until it is dropped.
    ///
    /// It touches memory only.
    #[must_use]
    pub fn begin(
        &self,
        (asked, selection): (Request, &Selection),
        book: Option<&BookId>,
    ) -> Intent {
        let whole = match selection {
            Selection::Book(whole) => Some(whole),
            Selection::Chapters(_) => None,
        };
        self.mark(asked, selection);
        let starts = matches!(asked, Request::Download | Request::Resume | Request::Retry);
        Intent {
            number: starts.then(|| self.open(whole.or(book).cloned())),
            intents: self.clone(),
        }
    }

    /// Stops every intent, whatever its book.
    pub(super) fn stop_all(&self) {
        stop(&mut self.ledger(), |_| true);
    }

    fn open(&self, book: Option<BookId>) -> u64 {
        let mut ledger = self.ledger();
        ledger.last = ledger.last.saturating_add(1);
        let number = ledger.last;
        let held = Held {
            book,
            standing: Standing::Live,
            spared: HashSet::new(),
        };
        ledger.held.insert(number, held);
        drop(ledger);
        number
    }

    fn mark(&self, asked: Request, selection: &Selection) {
        let mut ledger = self.ledger();
        marked(&mut ledger, asked, selection);
        drop(ledger);
    }
}

fn marked(ledger: &mut Ledger, asked: Request, selection: &Selection) {
    match (selection, asked) {
        (Selection::Book(book), Request::Pause | Request::Delete) => stop_about(ledger, book),
        (Selection::Chapters(chapters), Request::Delete) => spare(ledger, chapters),
        // What starts downloads stops nothing, and a chapter that is paused has a record, which a
        // download leaves as it is.
        _ => (),
    }
}

fn stop_about(ledger: &mut Ledger, book: &BookId) {
    stop(ledger, |each| each.as_ref() == Some(book));
}

fn stop(ledger: &mut Ledger, is_about: impl Fn(&Option<BookId>) -> bool) {
    let about = ledger.held.values_mut().filter(|held| is_about(&held.book));
    about.for_each(|held| held.standing = Standing::Stopped);
}

fn spare(ledger: &mut Ledger, chapters: &[ChapterId]) {
    for held in ledger.held.values_mut() {
        held.spared.extend(chapters.iter().cloned());
    }
}

/// A request on its way. Dropping it ends it.
#[derive(Debug)]
pub struct Intent {
    /// None for a request that starts nothing, which nothing stops.
    number: Option<u64>,
    intents: Intents,
}

impl Intent {
    /// Of a request that was not noted, which nothing stops.
    pub(super) fn unmarked() -> Self {
        Self {
            number: None,
            intents: Intents::default(),
        }
    }

    /// Whether `chapter` is still wanted: the book was not paused or deleted since, nor the chapter
    /// deleted.
    #[must_use]
    pub fn wants(&self, chapter: &ChapterId) -> bool {
        self.holds(|held| held.standing == Standing::Live && !held.spared.contains(chapter))
    }

    /// Whether the book was paused or deleted since, so that nothing more is wanted.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        !self.holds(|held| held.standing == Standing::Live)
    }

    fn holds(&self, does: impl Fn(&Held) -> bool) -> bool {
        let ledger = self.intents.ledger();
        self.number
            .is_none_or(|number| ledger.held.get(&number).is_some_and(does))
    }
}

impl Drop for Intent {
    fn drop(&mut self) {
        let ended = self.number;
        let mut ledger = self.intents.ledger();
        ended.map(|number| ledger.held.remove(&number));
    }
}
