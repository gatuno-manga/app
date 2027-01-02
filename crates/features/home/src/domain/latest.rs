//! The state of the reading history (#132), behind "View all" of continue reading, and what is
//! still to be asked of the server for it.
//!
//! The entries are the ones of `progress`, one per book and day. The title and the cover of a book
//! and the number of a chapter are what this device has stored; what it lacks is asked for in one
//! request for the books and one for the chapters, never one per chapter.

use std::collections::{HashMap, HashSet};

use gatuno_content::ChapterKind;
use gatuno_core::{BookId, ChapterId};
use gatuno_progress::{Completion, HistoryEntry, UserKey};

/// How many entries a page of the history holds at least.
pub const LATEST_PAGE: usize = 20;

/// The most ids of one request.
pub const LATEST_BATCH: usize = 50;

/// Whose history it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Viewer {
    /// Not signed in: the history stays on this device.
    Guest,
    /// A signed-in user.
    Account,
}

impl Viewer {
    /// The viewer a user key stands for.
    #[must_use]
    pub const fn of(user: &UserKey) -> Self {
        match user {
            UserKey::Guest => Self::Guest,
            UserKey::User(_) => Self::Account,
        }
    }
}

/// What the page is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatestPhase {
    /// The first read has not ended.
    Loading,
    /// There is nothing read.
    Empty,
    /// There are entries.
    Shown,
    /// The history could not be read from the device and there is nothing to show.
    Failed,
}

/// What follows the entries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatestMore {
    /// Nothing: the history ends here.
    End,
    /// Older days, read when asked.
    Older,
    /// Older days that could not be read.
    Failed,
}

/// Where the chapter was left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LatestPlace {
    /// On a page.
    Page {
        /// Its number, from 1.
        number: u32,
    },
    /// Finished.
    Completed,
}

/// One book on one day.
#[derive(Debug, Clone, PartialEq)]
pub struct LatestRead {
    /// The book.
    pub book_id: BookId,
    /// The chapter of it read last that day.
    pub chapter_id: ChapterId,
    /// The title; `None` while the book is not saved on this device.
    pub title: Option<String>,
    /// The URL of the cover.
    pub cover: Option<String>,
    /// The number of the chapter, when this device knows it.
    pub number: Option<f64>,
    /// Where it was left.
    pub place: LatestPlace,
    /// When it was read, in milliseconds since the Unix epoch.
    pub read_at_millis: i64,
    /// The day, in days since 1970-01-01 in the time zone of the device.
    pub day: i64,
    /// How many more chapters of the book were read that day.
    pub others: u32,
}

/// The state of the screen.
#[derive(Debug, Clone, PartialEq)]
pub struct Latest {
    /// Whose history it is.
    pub viewer: Viewer,
    /// What the page is.
    pub phase: LatestPhase,
    /// The entries, the most recent first.
    pub reads: Vec<LatestRead>,
    /// What follows them.
    pub more: LatestMore,
}

impl Latest {
    /// The state before anything was read.
    #[must_use]
    pub const fn loading(viewer: Viewer) -> Self {
        Self {
            viewer,
            phase: LatestPhase::Loading,
            reads: Vec::new(),
            more: LatestMore::End,
        }
    }
}

/// What is stored or answered of a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    /// The title.
    pub title: String,
    /// The URL of the cover.
    pub cover: Option<String>,
}

/// What is stored or answered of a chapter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Facts {
    /// Its number.
    pub number: f64,
    /// How it is delivered, which says when it is finished.
    pub kind: ChapterKind,
}

/// Books and chapters by their ids.
#[derive(Debug, Clone, Default)]
pub struct Found {
    /// The books.
    pub books: HashMap<BookId, Face>,
    /// The chapters.
    pub chapters: HashMap<ChapterId, Facts>,
}

/// What to ask the server for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Missing {
    /// The books with no title.
    pub books: Vec<BookId>,
    /// The chapters with no number.
    pub chapters: Vec<ChapterId>,
}

impl Missing {
    /// Whether there is nothing to ask.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.books.is_empty() && self.chapters.is_empty()
    }
}

/// What a screen knows of the books and chapters of its entries, for one user.
#[derive(Debug, Default)]
pub struct Known {
    /// What is stored or was answered.
    pub found: Found,
    /// The books the server does not let the user see: their entries are not shown.
    pub hidden: HashSet<BookId>,
    /// The books that could not be asked for: they show as not saved, also while asked again.
    pub unsaved: HashSet<BookId>,
    /// The books asked for that got no answer, not asked again until something says to.
    pub unanswered_books: HashSet<BookId>,
    /// The chapters asked for that got no answer.
    pub unanswered_chapters: HashSet<ChapterId>,
}

impl Known {
    /// Adds what a read found.
    pub fn add(&mut self, found: Found) {
        self.found.books.extend(found.books);
        self.found.chapters.extend(found.chapters);
    }

    /// The entries as the screen shows them. One whose book is being asked for the first time
    /// is not among them yet: nothing true can be said of it, and it may be one to hide.
    #[must_use]
    pub fn reads(&self, entries: &[HistoryEntry]) -> Vec<LatestRead> {
        entries
            .iter()
            .filter(|entry| !self.hidden.contains(&entry.row.book))
            .filter(|entry| !self.is_asking(&entry.row.book))
            .map(|entry| self.read(entry))
            .collect()
    }

    fn read(&self, entry: &HistoryEntry) -> LatestRead {
        let row = &entry.row;
        let face = self.found.books.get(&row.book);
        let facts = self.found.chapters.get(&row.chapter);
        LatestRead {
            book_id: row.book.clone(),
            chapter_id: row.chapter.clone(),
            title: face.map(|face| face.title.clone()),
            cover: face.and_then(|face| face.cover.clone()),
            number: facts.map(|facts| facts.number),
            place: place(entry, facts.map(|facts| facts.kind)),
            read_at_millis: entry.read_at_millis,
            day: entry.day,
            others: entry.others,
        }
    }

    /// Whether the book of any of `entries` is still being asked for the first time.
    #[must_use]
    pub fn asks(&self, entries: &[HistoryEntry]) -> bool {
        entries.iter().any(|entry| self.is_asking(&entry.row.book))
    }

    fn is_asking(&self, book: &BookId) -> bool {
        let told = self.found.books.contains_key(book)
            || self.hidden.contains(book)
            || self.unsaved.contains(book);
        !told
    }

    /// What of `entries` is neither known, hidden nor unanswered, each once.
    #[must_use]
    pub fn missing(&self, entries: &[HistoryEntry]) -> Missing {
        let mut seen = HashSet::new();
        let books = entries.iter().map(|entry| &entry.row.book);
        let books = books.filter(|book| !self.settled(book) && seen.insert(*book));
        let chapters = entries.iter().filter(|entry| self.wants(entry));
        Missing {
            books: books.cloned().collect(),
            chapters: chapters.map(|entry| entry.row.chapter.clone()).collect(),
        }
    }

    /// Whether there is nothing more to ask of a book now.
    fn settled(&self, book: &BookId) -> bool {
        self.found.books.contains_key(book)
            || self.hidden.contains(book)
            || self.unanswered_books.contains(book)
    }

    /// Whether the chapter of an entry is to be asked for.
    fn wants(&self, entry: &HistoryEntry) -> bool {
        let chapter = &entry.row.chapter;
        !self.hidden.contains(&entry.row.book)
            && !self.found.chapters.contains_key(chapter)
            && !self.unanswered_chapters.contains(chapter)
    }
}

/// "Completed" by the rule every screen asks, which needs the kind of the chapter. With the kind
/// not known, the state of the row says it.
fn place(entry: &HistoryEntry, kind: Option<ChapterKind>) -> LatestPlace {
    let row = &entry.row;
    let finished = kind.map_or(row.completion == Completion::Completed, |kind| {
        row.is_finished(kind)
    });
    if finished {
        LatestPlace::Completed
    } else {
        LatestPlace::Page {
            number: row.page.saturating_add(1),
        }
    }
}
