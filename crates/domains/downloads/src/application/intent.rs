//! What was asked to be queued and is not queued yet, so that a later delete or pause reaches it
//! whoever asked (#464).
//!
//! To queue a whole book is to read its list from the server and then write a record for each
//! chapter, which takes seconds. The user can delete or pause the book meanwhile, from another
//! screen or from the notification, and the last thing asked for is the one that holds. So what
//! starts downloads carries an [`Intent`], which the delete or the pause marks at the moment it is
//! asked for, and which is looked at before each chapter is written.
//!
//! The other way round, a pause or a delete that was asked for before may still be on its way when
//! chapters are asked for: another screen deletes a long book while this one queues it again. What
//! starts downloads waits for those first ([`Intent::after_stops`], #864), or it would leave alone a
//! chapter that is still there and is deleted a moment later.
//!
//! The marks are memory under a lock of their own, which is never held during any other work: a
//! command of the main thread can take it.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::{BookId, ChapterId};
use tokio::sync::watch;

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
    /// The chapters deleted since, by each delete; shared, since a check of new chapters holds an
    /// intent for each book.
    spared: Vec<Arc<HashSet<ChapterId>>>,
    /// The languages of its book paused since (#1044): a chapter of one is not queued.
    paused: Vec<String>,
}

impl Held {
    fn wish(&self, chapter: &ChapterId) -> Wish {
        let deleted = self.spared.iter().any(|each| each.contains(chapter));
        match (deleted, self.standing) {
            (true, _) => Wish::Deleted,
            (false, Standing::Stopped) => Wish::Stopped,
            (false, Standing::Live) => Wish::Wanted,
        }
    }
}

/// What became of the wish to queue a chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Wish {
    /// It is still wanted.
    Wanted,
    /// The chapter was deleted since.
    Deleted,
    /// Its book was paused or deleted, or the notification cancelled, since.
    Stopped,
}

#[derive(Debug, Default)]
struct Ledger {
    last: u64,
    /// What starts downloads.
    held: HashMap<u64, Held>,
    /// The pauses and the deletes that are not carried out yet.
    stops: BTreeSet<u64>,
}

#[derive(Debug, Default)]
struct Board {
    ledger: Mutex<Ledger>,
    /// Told when a pause or a delete is carried out.
    stopped: watch::Sender<()>,
}

/// The intents of this process that are not over.
#[derive(Debug, Clone, Default)]
pub struct Intents(Arc<Board>);

impl Intents {
    fn ledger(&self) -> MutexGuard<'_, Ledger> {
        self.0.ledger.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Notes that `asked` was asked for `selection`, chapters of `book` when that is known. A
    /// delete or a pause of a book stops the intents about it, and a delete of chapters takes them
    /// out of every one. The request is on its way until its intent is dropped.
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
            // Of a part of the book alone: it stops no intent whole.
            Selection::Chapters(_) | Selection::Language { .. } => None,
        };
        let about = match selection {
            Selection::Language { book, .. } => Some(book),
            _ => None,
        };
        let part = match asked {
            Request::Pause | Request::Delete => Part::Stops(self.open_stop(asked, selection)),
            _ => Part::Starts(self.open(whole.or(about).or(book))),
        };
        Intent {
            part,
            intents: self.clone(),
        }
    }

    /// [`Intents::begin`] for a request on every book: a pause or a delete stops every intent, in
    /// the same step that gives it its place among the others.
    #[must_use]
    pub fn begin_all(&self, asked: Request) -> Intent {
        let part = match asked {
            Request::Pause | Request::Delete => Part::Stops(self.noted_stop(stop_every)),
            _ => Part::Starts(self.open(None)),
        };
        Intent {
            part,
            intents: self.clone(),
        }
    }

    /// Stops every intent, whatever its book.
    pub(super) fn stop_all(&self) {
        stop_every(&mut self.ledger());
    }

    fn open(&self, book: Option<&BookId>) -> u64 {
        let mut ledger = self.ledger();
        let number = ledger.next();
        let held = Held {
            book: book.cloned(),
            standing: Standing::Live,
            spared: Vec::new(),
            paused: Vec::new(),
        };
        ledger.held.insert(number, held);
        drop(ledger);
        number
    }

    /// Marks what was asked for before and notes the stop as one step: what is asked for beside it is
    /// either before it and marked, or after it and waits for it.
    fn open_stop(&self, asked: Request, selection: &Selection) -> u64 {
        self.noted_stop(|ledger| marked(ledger, asked, selection))
    }

    fn noted_stop(&self, mark: impl FnOnce(&mut Ledger)) -> u64 {
        let mut ledger = self.ledger();
        mark(&mut ledger);
        let number = ledger.next();
        ledger.stops.insert(number);
        drop(ledger);
        number
    }

    /// Whether a pause or a delete asked for before `number` is not carried out yet.
    fn is_behind(&self, number: u64) -> bool {
        let ledger = self.ledger();
        ledger.stops.range(..number).next().is_some()
    }

    fn end(&self, part: Part) {
        match part {
            Part::Starts(number) => drop(self.ledger().held.remove(&number)),
            Part::Stops(number) => self.end_stop(number),
            Part::Unnoted => (),
        }
    }

    fn end_stop(&self, number: u64) {
        self.ledger().stops.remove(&number);
        self.0.stopped.send_replace(());
    }
}

impl Ledger {
    const fn next(&mut self) -> u64 {
        self.last = self.last.saturating_add(1);
        self.last
    }
}

fn marked(ledger: &mut Ledger, asked: Request, selection: &Selection) {
    match (selection, asked) {
        (Selection::Book(book), Request::Pause | Request::Delete) => stop_about(ledger, book),
        (Selection::Chapters(chapters), Request::Delete) => spare(ledger, chapters),
        (Selection::Language { book, language }, Request::Pause) => {
            pause_language(ledger, book, language);
        }
        // A chapter that is paused has a record, which a download leaves as it is.
        _ => (),
    }
}

fn pause_language(ledger: &mut Ledger, book: &BookId, language: &str) {
    let about = ledger
        .held
        .values_mut()
        .filter(|held| held.book.as_ref() == Some(book));
    about.for_each(|held| held.paused.push(language.to_owned()));
}

fn stop_about(ledger: &mut Ledger, book: &BookId) {
    stop(ledger, |each| each.as_ref() == Some(book));
}

fn stop_every(ledger: &mut Ledger) {
    stop(ledger, |_| true);
}

fn stop(ledger: &mut Ledger, is_about: impl Fn(&Option<BookId>) -> bool) {
    let about = ledger.held.values_mut().filter(|held| is_about(&held.book));
    about.for_each(|held| held.standing = Standing::Stopped);
}

fn spare(ledger: &mut Ledger, chapters: &[ChapterId]) {
    let deleted: Arc<HashSet<ChapterId>> = Arc::new(chapters.iter().cloned().collect());
    let each = ledger.held.values_mut();
    each.for_each(|held| held.spared.push(Arc::clone(&deleted)));
}

/// What a request does, with its number in the order they were asked for.
#[derive(Debug, Clone, Copy)]
enum Part {
    /// It starts downloads.
    Starts(u64),
    /// It pauses or deletes, which nothing stops.
    Stops(u64),
    /// It was not noted, and nothing stops it either.
    Unnoted,
}

/// A request on its way. Dropping it ends it.
#[derive(Debug)]
pub struct Intent {
    part: Part,
    intents: Intents,
}

impl Intent {
    /// Of a request that was not noted, which nothing stops.
    pub(super) fn unmarked() -> Self {
        Self {
            part: Part::Unnoted,
            intents: Intents::default(),
        }
    }

    /// Whether `chapter` is still wanted: the book was not paused or deleted since, nor the chapter
    /// deleted.
    #[must_use]
    pub fn wants(&self, chapter: &ChapterId) -> bool {
        self.wish(chapter) == Wish::Wanted
    }

    pub(super) fn wish(&self, chapter: &ChapterId) -> Wish {
        self.held(|held| held.wish(chapter)).unwrap_or(Wish::Wanted)
    }

    /// Whether the book was paused or deleted since, so that nothing more is wanted.
    #[must_use]
    pub fn is_stopped(&self) -> bool {
        self.held(|held| held.standing == Standing::Stopped)
            .unwrap_or(false)
    }

    /// The languages of the book that were paused since (#1044): no chapter of one is to be
    /// queued. Only the intent of what starts downloads has any.
    #[must_use]
    pub fn paused_languages(&self) -> Vec<String> {
        self.held(|held| held.paused.clone()).unwrap_or_default()
    }

    /// Waits until every pause and every delete that was asked for before this one is carried out,
    /// whatever it is about; at once for a request that starts nothing. It is for who is about to
    /// carry the request out.
    ///
    /// Two requests never wait for each other: one waits only for those asked for before it.
    pub async fn after_stops(&self) {
        match self.part {
            Part::Starts(number) => until_first(&self.intents, number).await,
            Part::Stops(_) | Part::Unnoted => (),
        }
    }

    /// What `read` says of the marks of a request that starts downloads.
    fn held<T>(&self, read: impl Fn(&Held) -> T) -> Option<T> {
        match self.part {
            Part::Starts(number) => self.intents.ledger().held.get(&number).map(read),
            Part::Stops(_) | Part::Unnoted => None,
        }
    }
}

async fn until_first(intents: &Intents, number: u64) {
    // Made before the marks are read, so that an end in between is not missed. The sender lives as
    // long as `intents`.
    let mut stopped = intents.0.stopped.subscribe();
    while intents.is_behind(number) {
        stopped.changed().await.unwrap_or_default();
    }
}

impl Drop for Intent {
    fn drop(&mut self) {
        self.intents.end(self.part);
    }
}
