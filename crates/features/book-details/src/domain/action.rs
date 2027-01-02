//! The primary action (`BOOK-C13`), as one pure function of what is known: [`decide`] says what
//! to offer and what to ask the server to be sure of it.
//!
//! What the server said in this screen is final. What this device kept (a cached neighbour, a
//! cached status) is provisional: it can be offered, and is asked for all the same.

use std::cmp::Ordering;
use std::collections::HashMap;

use gatuno_content::{Chapter, ChapterKind, ChapterPage};
use gatuno_core::ChapterId;
use gatuno_progress::ChapterProgress;

use crate::domain::model::{Openable, Primary};

/// The first chapter of the book, as the server said it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum First {
    /// The server has not said.
    #[default]
    Unknown,
    /// The book has no chapter.
    Nothing,
    /// The first chapter.
    Chapter(ChapterId),
}

/// The chapter after another, in its language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Follow {
    /// The chapter that comes next.
    Next(ChapterId),
    /// There is none: the chapter is the last.
    Last,
}

/// What the server said while the screen is open. Nothing read from the cache enters it.
#[derive(Debug, Clone, Default)]
pub struct Learned {
    first: First,
    follows: HashMap<ChapterId, Follow>,
    openable: HashMap<ChapterId, Openable>,
    kinds: HashMap<ChapterId, ChapterKind>,
    numbers: HashMap<ChapterId, f64>,
}

impl Learned {
    /// Takes a page of the list the server answered.
    pub fn take_page(&mut self, page: &ChapterPage) {
        page.chapters.iter().for_each(|each| self.take_status(each));
    }

    /// Takes the first page of the ascending list, in every language, the server answered: it
    /// says which chapter is the first.
    pub fn take_first_page(&mut self, page: &ChapterPage) {
        self.take_page(page);
        let lowest = page
            .chapters
            .iter()
            .min_by(|left, right| place(left, right));
        let first = lowest.map(|each| First::Chapter(each.chapter_id.clone()));
        self.first = first.unwrap_or(First::Nothing);
    }

    /// Takes a chapter the server answered on its own, with its neighbours.
    pub fn take_chapter(&mut self, chapter: &Chapter) {
        self.take_status(chapter);
        let next = chapter.neighbours.iter().map(|each| each.next.clone());
        let follow = next.map(|each| each.map_or(Follow::Last, Follow::Next));
        self.follows
            .extend(follow.map(|each| (chapter.chapter_id.clone(), each)));
    }

    /// Which chapter is the first, as far as it was learned.
    #[must_use]
    pub const fn first(&self) -> &First {
        &self.first
    }

    /// Forgets which chapter is the first, which is of the languages listed (#1044).
    pub fn forget_first(&mut self) {
        self.first = First::Unknown;
    }

    /// Forgets what may have changed since, for a user who asks again: which chapter follows,
    /// that the book is empty and that a chapter is not ready.
    pub fn refresh(&mut self) {
        self.follows.clear();
        self.openable.retain(|_, each| *each == Openable::Ready);
        self.first = match std::mem::take(&mut self.first) {
            First::Nothing => First::Unknown,
            known => known,
        };
    }

    /// The chapter the server said comes after `chapter`; none when it said nothing or that
    /// there is none.
    #[must_use]
    pub fn next_of(&self, chapter: &ChapterId) -> Option<&ChapterId> {
        match self.follows.get(chapter) {
            Some(Follow::Next(next)) => Some(next),
            Some(Follow::Last) | None => None,
        }
    }

    /// The number the server gave `chapter`.
    #[must_use]
    pub fn number(&self, chapter: &ChapterId) -> Option<f64> {
        self.numbers.get(chapter).copied()
    }

    fn take_status(&mut self, chapter: &Chapter) {
        self.numbers
            .insert(chapter.chapter_id.clone(), chapter.index);
        let openable = Openable::of(chapter.status);
        self.openable.insert(chapter.chapter_id.clone(), openable);
        self.kinds.insert(chapter.chapter_id.clone(), chapter.kind);
    }
}

/// The order of the chapters of a book: by index and, where two languages have the same index,
/// by language code and then id. The server leaves such a tie open and the cache sorts it this
/// way, so the first chapter is the same one every time.
fn place(left: &Chapter, right: &Chapter) -> Ordering {
    let index = left.index.total_cmp(&right.index);
    let language = left.language_code.cmp(&right.language_code);
    index
        .then(language)
        .then_with(|| left.chapter_id.as_str().cmp(right.chapter_id.as_str()))
}

/// How far the listed chapters say which one follows another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Run {
    /// No chapter is missing between two others. Where it ends says nothing: the server can call
    /// a list whole that goes on (gatuno-manga/api#111), and a chapter can be released after it
    /// was read.
    Unbroken,
    /// Chapters can be missing between two others: nothing follows from their places.
    Gapped,
}

/// What [`decide`] decides from.
#[derive(Debug, Clone, Copy)]
pub struct Evidence<'data> {
    /// The progress of the book, the one saved last first.
    pub progress: &'data [ChapterProgress],
    /// What the server said.
    pub learned: &'data Learned,
    /// The chapters listed, in any order and in every language.
    pub listed: &'data [Chapter],
    /// What the places of `listed` are worth.
    pub run: Run,
    /// The last list without a gap that was put away to load another, such as the other order.
    /// What follows from it is offered, and asked for, until the new pages say it.
    pub before: &'data [Chapter],
    /// What the cache holds of the chapter read last and of the one after it.
    pub cached: &'data [Chapter],
}

/// What to ask the server, to make an action possible or sure.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub enum Ask {
    /// Nothing: the action is settled.
    #[default]
    Nothing,
    /// The first page of the ascending list.
    First,
    /// A chapter on its own: its status and its neighbours.
    Chapter(ChapterId),
    /// The languages of these chapters, which are read and this device does not know (#1044).
    Languages(Vec<ChapterId>),
}

/// The action, and what would settle it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decision {
    /// What to offer now.
    pub primary: Primary,
    /// What to ask next.
    pub ask: Ask,
}

impl Decision {
    const fn settled(primary: Primary) -> Self {
        Self {
            primary,
            ask: Ask::Nothing,
        }
    }
}

/// The primary action.
///
/// With no progress it starts at the real first chapter, which only the server says, whatever
/// order or pages are listed. A chapter being read is continued at its saved page, also
/// a completed one that is read again. A finished chapter (its saved page is the last) is never
/// offered again: the action is the next chapter in its language, where that was left, or [`Primary::Finished`] when
/// the server says there is none. A chapter that cannot be opened is
/// never offered, and another is never offered in its place.
#[must_use]
pub fn decide(evidence: &Evidence<'_>) -> Decision {
    match evidence.progress.first() {
        None => start(evidence),
        Some(row) if row.is_finished(kind_of(evidence, &row.chapter)) => {
            after(evidence, &row.chapter)
        }
        Some(row) => resume(evidence, row),
    }
}

fn start(evidence: &Evidence<'_>) -> Decision {
    match &evidence.learned.first {
        First::Unknown => Decision {
            primary: Primary::Unavailable,
            ask: Ask::First,
        },
        First::Nothing => Decision::settled(Primary::Unavailable),
        First::Chapter(chapter) => {
            let action = Primary::Start {
                chapter: chapter.clone(),
            };
            offer(status(evidence, chapter), chapter, action)
        }
    }
}

/// A chapter with a saved page was open before, so it is offered while nothing is known of it.
fn resume(evidence: &Evidence<'_>, row: &ChapterProgress) -> Decision {
    let action = Primary::Continue {
        chapter: row.chapter.clone(),
        page: row.page,
    };
    let known = match status(evidence, &row.chapter) {
        Status::Unknown => Status::Kept(Openable::Ready),
        other => other,
    };
    offer(known, &row.chapter, action)
}

fn after(evidence: &Evidence<'_>, done: &ChapterId) -> Decision {
    match follow(evidence, done) {
        Some(Follow::Next(next)) => go_on(evidence, &next),
        Some(Follow::Last) => Decision::settled(Primary::Finished),
        None => Decision {
            primary: listed_follow(evidence.before, done)
                .or_else(|| kept_next(evidence, done))
                .map_or(Primary::Unavailable, |next| go_on(evidence, &next).primary),
            ask: Ask::Chapter(done.clone()),
        },
    }
}

fn go_on(evidence: &Evidence<'_>, next: &ChapterId) -> Decision {
    let kept = evidence.progress.iter().find(|row| row.chapter == *next);
    let action = Primary::Continue {
        chapter: next.clone(),
        page: kept.map_or(0, |row| row.resume_page(kind_of(evidence, next))),
    };
    offer(status(evidence, next), next, action)
}

/// The kind of `chapter`, which says what finishes it. While nothing is known of the chapter it
/// is judged as text, the rule that finishes the least: it is then continued where it was left,
/// and is asked for.
fn kind_of(evidence: &Evidence<'_>, chapter: &ChapterId) -> ChapterKind {
    let said = evidence.learned.kinds.get(chapter).copied();
    let kept = || {
        find(evidence.listed, chapter)
            .or_else(|| find(evidence.cached, chapter))
            .map(|each| each.kind)
    };
    said.or_else(kept).unwrap_or(ChapterKind::Text)
}

/// What the server says comes after `done`. Its own word wins over the places in the list,
/// except that a list which goes on is newer than its word that nothing follows.
fn follow(evidence: &Evidence<'_>, done: &ChapterId) -> Option<Follow> {
    let listed = || match evidence.run {
        Run::Unbroken => listed_follow(evidence.listed, done).map(Follow::Next),
        Run::Gapped => None,
    };
    match evidence.learned.follows.get(done) {
        Some(Follow::Last) => {
            let gone = || listed_follow(evidence.before, done).map(Follow::Next);
            listed().or_else(gone).or(Some(Follow::Last))
        }
        Some(next) => Some(next.clone()),
        None => listed(),
    }
}

/// The next chapter of `chapters` in the language of `done`; none when they hold none, which
/// is never the word that `done` is the last.
fn listed_follow(chapters: &[Chapter], done: &ChapterId) -> Option<ChapterId> {
    let from = find(chapters, done)?;
    let later =
        |each: &&Chapter| each.language_code == from.language_code && each.index > from.index;
    let next = chapters
        .iter()
        .filter(later)
        .min_by(|left, right| place(left, right));
    next.map(|each| each.chapter_id.clone())
}

/// The next chapter the cache keeps. That it keeps none says nothing: a chapter may have been
/// released since.
fn kept_next(evidence: &Evidence<'_>, done: &ChapterId) -> Option<ChapterId> {
    let neighbours = find(evidence.cached, done)?.neighbours.as_ref()?;
    neighbours.next.clone()
}

fn find<'data>(chapters: &'data [Chapter], wanted: &ChapterId) -> Option<&'data Chapter> {
    chapters.iter().find(|each| each.chapter_id == *wanted)
}

/// Whether a chapter can be opened, and who says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    /// The server, while the screen is open.
    Said(Openable),
    /// What was kept from before.
    Kept(Openable),
    Unknown,
}

fn status(evidence: &Evidence<'_>, chapter: &ChapterId) -> Status {
    let said = evidence.learned.openable.get(chapter).copied();
    let kept = || {
        find(evidence.listed, chapter)
            .or_else(|| find(evidence.cached, chapter))
            .map(|each| Status::Kept(Openable::of(each.status)))
    };
    said.map(Status::Said)
        .or_else(kept)
        .unwrap_or(Status::Unknown)
}

/// `action` on `chapter`, if its status allows it.
fn offer(status: Status, chapter: &ChapterId, action: Primary) -> Decision {
    let primary = match status {
        Status::Said(Openable::Ready) | Status::Kept(Openable::Ready) => action,
        _ => Primary::Unavailable,
    };
    let ask = match status {
        Status::Said(_) => Ask::Nothing,
        Status::Kept(_) | Status::Unknown => Ask::Chapter(chapter.clone()),
    };
    Decision { primary, ask }
}
