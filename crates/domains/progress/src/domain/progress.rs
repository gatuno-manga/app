//! The rows and the local save rules (`READ-C23`, `READ-C24`, `READ-C25`, `SYNC-C6`).

use std::cmp::Ordering;

use gatuno_content::ChapterKind;
use gatuno_core::{BookId, ChapterId};

/// The most books the recent list returns (`READ-C27`).
pub const RECENT_BOOKS_LIMIT: usize = 10;

/// Whether the chapter is still being read or has been read to its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Completion {
    /// Opened, not read to the end.
    Reading,
    /// Read to the end. A local save never takes it back.
    Completed,
}

impl Completion {
    /// The name stored in the row.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Reading => "reading",
            Self::Completed => "completed",
        }
    }

    /// The state of a stored name; `None` for one this build does not know.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Reading, Self::Completed]
            .into_iter()
            .find(|each| each.name() == name)
    }
}

/// Whether a row still has to be sent to the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SyncState {
    /// Changed on this device since the server last acknowledged it.
    Unsynced,
    /// The server has this revision.
    Synced,
}

impl SyncState {
    /// The name stored in the row.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Unsynced => "unsynced",
            Self::Synced => "synced",
        }
    }

    /// The state of a stored name; `None` for one this build does not know.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Unsynced, Self::Synced]
            .into_iter()
            .find(|each| each.name() == name)
    }
}

/// The chapter being read, as the reader knows it when it saves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    /// The book of the chapter.
    pub book: BookId,
    /// The chapter.
    pub chapter: ChapterId,
    /// How the chapter is delivered. A page of any kind is stored the same way; the kind only
    /// says what completes the chapter: a page of a text chapter is a part of the text (#942),
    /// so reaching the last one is not reaching the end.
    pub kind: ChapterKind,
    /// The number of pages, when known. The last page completes the chapter.
    pub total_pages: Option<u32>,
}

impl Target {
    /// What reaching `page` means for this chapter: its last page completes it, and a text
    /// chapter is completed only by its number of pages, which stands for its end. Only the total
    /// of this target counts; a save that omits it is judged over the stored row's total by
    /// [`ChapterProgress::after`].
    #[must_use]
    pub fn completion_at(&self, page: u32) -> Completion {
        completion_of(self.kind, self.total_pages, page)
    }
}

/// Where a page is in its chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    Before,
    Last,
    /// The total is not known.
    Unknown,
}

/// The place of `page` in a chapter of `total_pages`; a total of 0 says nothing.
fn place_of(page: u32, total_pages: Option<u32>) -> Place {
    match total_pages.filter(|total| *total > 0) {
        None => Place::Unknown,
        Some(total) if page.saturating_add(1) >= total => Place::Last,
        Some(_) => Place::Before,
    }
}

/// The completion that reaching `page` gives a chapter of `kind`.
fn completion_of(kind: ChapterKind, total_pages: Option<u32>, page: u32) -> Completion {
    let page = match kind {
        ChapterKind::Text => page.checked_sub(1),
        ChapterKind::Image | ChapterKind::Document => Some(page),
    };
    page.map_or(Completion::Reading, |page| {
        completion_over(total_pages, page)
    })
}

fn completion_over(total_pages: Option<u32>, page: u32) -> Completion {
    match place_of(page, total_pages) {
        Place::Last => Completion::Completed,
        Place::Before | Place::Unknown => Completion::Reading,
    }
}

/// A chapter named by its book and its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterRef {
    /// The book of the chapter.
    pub book: BookId,
    /// The chapter.
    pub chapter: ChapterId,
}

/// One local save: the chapter and the page reached. The user it is for is the scope it is
/// saved under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Save {
    /// The chapter.
    pub target: Target,
    /// The page index the reader is on: the one that is kept.
    pub page: u32,
    /// The furthest page reached since the save before, when pages in between were not saved on
    /// their own; else the page itself. It completes the chapter when it is the last page, and is
    /// not kept otherwise. For a text chapter it completes when it is the number of pages: the end
    /// of the text was reached.
    pub furthest: u32,
}

impl Save {
    /// The furthest page this save tells of, never below its own page.
    #[must_use]
    pub fn reached(&self) -> u32 {
        self.furthest.max(self.page)
    }
}

/// The progress of one chapter for one user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterProgress {
    /// The book of the chapter.
    pub book: BookId,
    /// The chapter.
    pub chapter: ChapterId,
    /// The page index saved last, which going back lowers.
    pub page: u32,
    /// The number of pages, when it was ever known. 0 is "not known" too: the api stores it for
    /// a save without a total, which most saves of the website are.
    pub total_pages: Option<u32>,
    /// Reading or completed.
    pub completion: Completion,
    /// Local revision: it rises on every save, so an acknowledgement can tell whether the row
    /// changed during a push.
    pub revision: u64,
    /// Whether the row waits to be sent.
    pub sync: SyncState,
    /// The stamp the server gave the row when it accepted it; empty until the first push or
    /// pull stores one.
    pub server_stamp: Option<String>,
}

impl ChapterProgress {
    /// The row after `save`, over the `existing` one (`None` for a first save). The newest save
    /// wins: its page is stored, also a lower one. Completed never goes back to reading, the
    /// revision rises and the row is unsynced. The server stamp the row already has is kept. No
    /// clock takes part: the newest save is the one that is applied last.
    #[must_use]
    pub fn after(existing: Option<&Self>, save: &Save) -> Self {
        let target = &save.target;
        let total_pages = target
            .total_pages
            .or_else(|| existing.and_then(|row| row.total_pages));
        let reached = completion_of(target.kind, total_pages, save.reached());
        let completion = match (existing.map(|row| row.completion), reached) {
            (Some(Completion::Completed), _) | (_, Completion::Completed) => Completion::Completed,
            _ => Completion::Reading,
        };
        Self {
            book: target.book.clone(),
            chapter: target.chapter.clone(),
            page: save.page,
            total_pages,
            completion,
            revision: existing.map_or(1, |row| row.revision.saturating_add(1)),
            sync: SyncState::Unsynced,
            server_stamp: existing.and_then(|row| row.server_stamp.clone()),
        }
    }

    /// Whether the chapter, of `kind`, is finished (`BOOK-C13`, `BOOK-C15`): it opens at the top
    /// and the next one is offered. Every screen asks this; the row does not know its kind.
    ///
    /// An image chapter is finished when its kept page is the last one, or when it is completed
    /// and its total is not known. A completed chapter that is read again is not finished until
    /// it reaches its last page again. A page of a text chapter is a part of it (#942), so the
    /// last page may be kept with the end not read: a text chapter is finished only when its kept
    /// page is the last one and it is completed.
    #[must_use]
    pub fn is_finished(&self, kind: ChapterKind) -> bool {
        let completed = self.completion == Completion::Completed;
        let text = kind == ChapterKind::Text;
        match place_of(self.page, self.total_pages) {
            Place::Last => !text || completed,
            Place::Before => false,
            Place::Unknown => !text && completed,
        }
    }

    /// The page the chapter opens at (`BOOK-C15`), as far as the row knows: the kept page, or
    /// the top of a finished one. The reader, which has the chapter itself, asks
    /// [`ChapterProgress::resume_page_in`].
    #[must_use]
    pub fn resume_page(&self, kind: ChapterKind) -> u32 {
        resume_page_of(self, kind)
    }

    /// The page the chapter opens at when it has `pages` pages now. That number says what the
    /// last page is, not the total of the row: a chapter that grew goes on at the kept page, and
    /// a finished one whose last page is kept opens at the top. A page past the end is the last
    /// page, or the top when the row was finished. With no page to count, the row decides alone.
    #[must_use]
    pub fn resume_page_in(&self, kind: ChapterKind, pages: u32) -> u32 {
        let last = pages.checked_sub(1);
        last.map_or_else(|| self.resume_page(kind), |last| resumed(self, kind, last))
    }

    /// Whether the chapter, of `kind`, counts as read by its row (`READ-C25`). A text chapter
    /// does only when completed: its pages say nothing of its end. A read mark counts on its
    /// own, and the row does not hold it.
    #[must_use]
    pub fn counts_as_read(&self, kind: ChapterKind) -> bool {
        let pages = self.total_pages.unwrap_or(0);
        let by_pages = counts_as_read(self.page, pages, self.completion);
        match kind {
            ChapterKind::Text => self.completion == Completion::Completed,
            ChapterKind::Image | ChapterKind::Document => by_pages,
        }
    }
}

/// Where a chapter of `last + 1` pages opens.
fn resumed(row: &ChapterProgress, kind: ChapterKind, last: u32) -> u32 {
    let read_to_the_end = kind != ChapterKind::Text || row.completion == Completion::Completed;
    match row.page.cmp(&last) {
        Ordering::Less => row.page,
        Ordering::Equal if read_to_the_end => 0,
        Ordering::Greater if row.is_finished(kind) => 0,
        Ordering::Equal | Ordering::Greater => last,
    }
}

fn resume_page_of(row: &ChapterProgress, kind: ChapterKind) -> u32 {
    if row.is_finished(kind) { 0 } else { row.page }
}

/// The read rule of page images (`READ-C25`): read when completed or at 80% of the pages.
///
/// In integers, `(page + 1) * 5 >= total * 4`; with no known total only completion counts.
/// The once-per-opened-session guard is the reader's.
#[must_use]
pub fn counts_as_read(page: u32, total_pages: u32, completion: Completion) -> bool {
    let reached = u64::from(page).saturating_add(1).saturating_mul(5);
    let needed = u64::from(total_pages).saturating_mul(4);
    completion == Completion::Completed || (total_pages > 0 && reached >= needed)
}

/// A read mark of one chapter for one user: the table half of `READ-O7`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadMark {
    /// The book of the chapter.
    pub book: BookId,
    /// The chapter.
    pub chapter: ChapterId,
    /// Local revision, with the same rule as the progress row's.
    pub revision: u64,
    /// Whether the mark waits to be sent.
    pub sync: SyncState,
    /// The stamp the server gave the mark, when it has one.
    pub server_stamp: Option<String>,
}

impl ReadMark {
    /// The mark after one more local mark, over the `existing` one.
    #[must_use]
    pub fn after(existing: Option<&Self>, chapter: &ChapterRef) -> Self {
        Self {
            book: chapter.book.clone(),
            chapter: chapter.chapter.clone(),
            revision: existing.map_or(1, |mark| mark.revision.saturating_add(1)),
            sync: SyncState::Unsynced,
            server_stamp: existing.and_then(|mark| mark.server_stamp.clone()),
        }
    }
}
