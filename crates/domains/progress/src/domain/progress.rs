//! The rows and the local save rules (`READ-C23`, `READ-C24`, `READ-C25`, `SYNC-C6`).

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
    /// How the chapter is delivered: a text chapter is completed on open.
    pub kind: ChapterKind,
    /// The number of pages, when known. The last page of an image chapter completes it.
    pub total_pages: Option<u32>,
}

impl Target {
    /// What reaching `page` means for this chapter: a text chapter is completed on open, and the
    /// last page of a paged chapter completes it. Only the total of this target counts; a save
    /// that omits it is judged over the stored row's total by [`ChapterProgress::after`].
    #[must_use]
    pub fn completion_at(&self, page: u32) -> Completion {
        completion_over(self.kind, self.total_pages, page)
    }
}

fn completion_over(kind: ChapterKind, total_pages: Option<u32>, page: u32) -> Completion {
    let last = total_pages.is_some_and(|total| total > 0 && page.saturating_add(1) >= total);
    let done = kind == ChapterKind::Text || last;
    [Completion::Reading, Completion::Completed]
        .get(usize::from(done))
        .copied()
        .unwrap_or(Completion::Reading)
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
    /// The page index reached.
    pub page: u32,
}

/// The progress of one chapter for one user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChapterProgress {
    /// The book of the chapter.
    pub book: BookId,
    /// The chapter.
    pub chapter: ChapterId,
    /// The highest page index reached.
    pub page: u32,
    /// The number of pages, when it was ever known.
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
    /// The row after `save`, over the `existing` one (`None` for a first save). The highest page
    /// wins and completed never goes back to reading; the revision rises and the row is
    /// unsynced. The server stamp the row already has is kept.
    #[must_use]
    pub fn after(existing: Option<&Self>, save: &Save) -> Self {
        let target = &save.target;
        let total_pages = target
            .total_pages
            .or_else(|| existing.and_then(|row| row.total_pages));
        let reached = completion_over(target.kind, total_pages, save.page);
        let completion = match (existing.map(|row| row.completion), reached) {
            (Some(Completion::Completed), _) | (_, Completion::Completed) => Completion::Completed,
            _ => Completion::Reading,
        };
        Self {
            book: target.book.clone(),
            chapter: target.chapter.clone(),
            page: existing.map_or(save.page, |row| row.page.max(save.page)),
            total_pages,
            completion,
            revision: existing.map_or(1, |row| row.revision.saturating_add(1)),
            sync: SyncState::Unsynced,
            server_stamp: existing.and_then(|row| row.server_stamp.clone()),
        }
    }

    /// Whether this chapter counts as read (`READ-C25`).
    #[must_use]
    pub fn counts_as_read(&self) -> bool {
        counts_as_read(self.page, self.total_pages.unwrap_or(0), self.completion)
    }
}

/// The read rule (`READ-C25`): a chapter is read when completed or at 80% of its pages.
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
