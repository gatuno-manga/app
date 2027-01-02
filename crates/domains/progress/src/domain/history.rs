//! The reading history (#132): one entry per book and day, newest first, read from the rows in
//! pages of whole days.
//!
//! A row has the last place of a chapter, not every visit. So the entry of a day is the chapter
//! of the book read last on that day, and the other chapters of it read that day are counted.

use std::collections::HashMap;

use gatuno_core::BookId;

use crate::domain::error::ProgressError;
use crate::domain::progress::ChapterProgress;
use crate::domain::user::UserKey;

/// The time zone the days are cut in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Zone {
    /// The one of the device, with its rules for each date.
    Device,
    /// A fixed distance from UTC.
    Offset {
        /// Minutes east of UTC.
        minutes: i32,
    },
}

/// Where a page of the history ended: the next one holds what was read before. A page ends with a
/// whole day, so no row of this millisecond is left for the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistoryCursor {
    /// When the last row of the page was read, in milliseconds since the Unix epoch.
    pub read_at_millis: i64,
}

/// What of the history is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HistoryQuery {
    /// The `next` of the page before; `None` for the newest days.
    pub before: Option<HistoryCursor>,
    /// The entries wanted, at least, unless the history ends.
    pub wanted: usize,
    /// Where midnight is.
    pub zone: Zone,
}

/// A row as the history reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadRow {
    /// The row.
    pub row: ChapterProgress,
    /// Where it stands in the order of the history.
    pub cursor: HistoryCursor,
    /// The day it was read, in days since 1970-01-01 in the zone asked for.
    pub day: i64,
}

/// One book on one day.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    /// The row of the chapter read last that day.
    pub row: ChapterProgress,
    /// When it was read, in milliseconds since the Unix epoch.
    pub read_at_millis: i64,
    /// The day, in days since 1970-01-01 in the zone asked for.
    pub day: i64,
    /// How many more chapters of the book were read that day.
    pub others: u32,
}

/// Some whole days of the history.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryPage {
    /// The entries, the most recent first.
    pub entries: Vec<HistoryEntry>,
    /// Where the next page starts; `None` at the end of the history.
    pub next: Option<HistoryCursor>,
}

/// Puts rows, given newest first, into a page of at least `wanted` entries that ends with a whole
/// day, so that a book has one entry a day over all the pages.
#[derive(Debug)]
pub struct Days {
    wanted: usize,
    page: HistoryPage,
    places: HashMap<(i64, BookId), usize>,
    last: Option<(i64, HistoryCursor)>,
}

impl Days {
    /// A page of at least `wanted` entries.
    #[must_use]
    pub fn new(wanted: usize) -> Self {
        Self {
            wanted,
            page: HistoryPage::default(),
            places: HashMap::new(),
            last: None,
        }
    }

    /// Takes the next older row. `false` when the page is full and `row` starts another day: it
    /// is not taken, and nothing after it is wanted.
    pub fn take(&mut self, row: ReadRow) -> bool {
        self.page.next = self.end_before(row.day);
        let taken = self.page.next.is_none();
        taken.then(|| self.keep(row));
        taken
    }

    fn keep(&mut self, row: ReadRow) {
        self.last = Some((row.day, row.cursor));
        self.put(row);
    }

    /// Where the page ends, when a row of `day` does not belong to it any more.
    fn end_before(&self, day: i64) -> Option<HistoryCursor> {
        let full = self.page.entries.len() >= self.wanted;
        let last = self.last.filter(|(kept, _)| full && *kept != day);
        last.map(|(_, cursor)| cursor)
    }

    fn put(&mut self, read: ReadRow) {
        let book = (read.day, read.row.book.clone());
        let index = *self.places.entry(book).or_insert(self.page.entries.len());
        match self.page.entries.get_mut(index) {
            Some(entry) => entry.others = entry.others.saturating_add(1),
            None => self.page.entries.push(entry_of(read)),
        }
    }

    /// The page.
    #[must_use]
    pub fn into_page(self) -> HistoryPage {
        self.page
    }
}

fn entry_of(read: ReadRow) -> HistoryEntry {
    HistoryEntry {
        row: read.row,
        read_at_millis: read.cursor.read_at_millis,
        day: read.day,
        others: 0,
    }
}

/// The history of the users.
pub trait HistoryStore {
    /// The days of `user` that `query` asks for.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    fn history(&self, user: &UserKey, query: HistoryQuery) -> Result<HistoryPage, ProgressError>;
}
