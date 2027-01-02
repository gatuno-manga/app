//! What a run sends, what the server answers per row, and what each answer does to the row
//! (`SYNC-C2`, `SYNC-C15`). [`settle`] is the whole rule, over values only.

use gatuno_content::ChapterKind;
use gatuno_core::{BookId, ChapterId};

use crate::domain::progress::{ChapterProgress, Completion, SyncState};
use crate::domain::pull::{PullAnswer, PulledRow, RowState};
use crate::domain::stamp::Stamp;

/// The most rows of one request, the limit of the api.
pub const ROWS_PER_PUSH: usize = 500;

/// Whether a conflict of a row may be answered by sending it again on the stamp of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Resend {
    /// The chapter is being read and the reader knew the server's position when the row was sent.
    Reader,
    /// Nobody is reading it from the server's position, or the row was already sent again.
    Never,
}

/// One row of a request, as it was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sent {
    /// The row when the request was made: its content, revision and base.
    pub row: ChapterProgress,
    /// What a conflict may do.
    pub resend: Resend,
}

/// The content of a push that got no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unanswered {
    /// The page sent.
    pub page: u32,
    /// The total sent, if one was.
    pub total_pages: Option<u32>,
    /// The completion sent.
    pub completion: Completion,
    /// The revision of the row then.
    pub revision: u64,
}

impl Unanswered {
    /// What a push of `row` sends.
    #[must_use]
    pub fn of(row: &ChapterProgress) -> Self {
        Self {
            page: row.page,
            total_pages: row.total_pages.filter(|total| *total > 0),
            completion: row.completion,
            revision: row.revision,
        }
    }

    /// Whether `server` is the row this push would have left: a live one with the same page and,
    /// when they were sent, the total and the end of the chapter. A push that did not say
    /// `completed` left whatever the server had.
    ///
    /// `row` is the row as it is pushed now. While it never had a stamp of the server, a push of
    /// its opening (a first page, not at the end) is matched more closely: only a row that is
    /// not completed, with the total sent or none. Every device writes such a row when it opens
    /// a chapter, so another's can be taken for it, and no place is lost by that.
    fn wrote(&self, row: &ChapterProgress, server: &PulledRow) -> bool {
        let opening =
            row.server_stamp.is_none() && self.page == 0 && self.completion == Completion::Reading;
        let total = server.total_pages;
        let as_sent = self.total_pages.is_none_or(|sent| total == Some(sent));
        let sent_or_none = total.is_none() || total == self.total_pages;
        let counted = (opening && sent_or_none) || (!opening && as_sent);
        let ended = server.completion == self.completion
            || (!opening && self.completion == Completion::Reading);
        server.state == RowState::Live && self.page == server.page && counted && ended
    }
}

/// What the server did with one row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// Written, or equal to what it has: its row.
    Accepted(PulledRow),
    /// Not written, the base being old or missing: its row, which may be a deleted one.
    Conflict(PulledRow),
    /// The server has no such chapter.
    NotFound,
    /// Refused as invalid, or for a reason this build does not know.
    Refused,
}

/// The answer to a push: one outcome per row sent, in its order, and what was pulled with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PushAnswer {
    /// Per row sent.
    pub outcomes: Vec<Outcome>,
    /// The rows that changed besides, and the cursor.
    pub pulled: PullAnswer,
}

/// A position of the server that a reader of the chapter does not have yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Elsewhere {
    /// The server's row.
    Row {
        /// Its page index.
        page: u32,
        /// Its number of pages, when known.
        total_pages: Option<u32>,
        /// Reading or completed.
        completion: Completion,
    },
    /// The progress of the chapter was deleted.
    Deleted,
}

impl Elsewhere {
    /// What `server` says.
    #[must_use]
    pub const fn of(server: &PulledRow) -> Self {
        match server.state {
            RowState::Deleted => Self::Deleted,
            RowState::Live => Self::Row {
                page: server.page,
                total_pages: server.total_pages,
                completion: server.completion,
            },
        }
    }

    /// The page a reader of a chapter of `kind` that has `pages` pages goes to: none for a
    /// delete, which moves no open chapter, and for a finished row the top.
    #[must_use]
    pub fn resume_page_in(
        &self,
        (book, chapter): (&BookId, &ChapterId),
        (kind, pages): (ChapterKind, u32),
    ) -> Option<u32> {
        row_of(self, (book, chapter)).map(|row| row.resume_page_in(kind, pages))
    }

    /// Whether the reader of `local` would learn something from it.
    #[must_use]
    pub fn differs_from(&self, local: Option<&ChapterProgress>) -> bool {
        match *self {
            Self::Deleted => local.is_some(),
            Self::Row {
                page,
                total_pages,
                completion,
            } => local.is_none_or(|row| !holds(row, (page, total_pages, completion))),
        }
    }
}

/// The row of the chapter a live position of the server stands for.
fn row_of(told: &Elsewhere, (book, chapter): (&BookId, &ChapterId)) -> Option<ChapterProgress> {
    match *told {
        Elsewhere::Deleted => None,
        Elsewhere::Row {
            page,
            total_pages,
            completion,
        } => Some(ChapterProgress {
            book: book.clone(),
            chapter: chapter.clone(),
            page,
            total_pages,
            completion,
            revision: 0,
            sync: SyncState::Synced,
            server_stamp: None,
        }),
    }
}

/// Whether `row` is at this page with this completion, and has the total when one is said.
fn holds(row: &ChapterProgress, (page, total, completion): (u32, Option<u32>, Completion)) -> bool {
    let counted = total.is_none_or(|total| row.total_pages == Some(total));
    row.page == page && row.completion == completion && counted
}

/// What is done to the row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    /// Nothing.
    Keep,
    /// The row takes a new base, and is synced when nothing was saved since the push.
    Update(ChapterProgress),
    /// The row of the server takes the place of the local one.
    Replace(ChapterProgress),
    /// The chapter has no row any more; the stamp is the base of the next save of it.
    Remove(Stamp),
    /// The row goes, with its base: the server has no such chapter.
    Drop,
}

/// What one outcome does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settlement {
    /// The row.
    pub write: Write,
    /// The row is sent once more in this run.
    pub again: Again,
    /// What a reader of the chapter is told.
    pub news: Option<Elsewhere>,
}

/// Whether the row of a [`Settlement`] goes into the queue of the run again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Again {
    /// Yes.
    Queue,
    /// No.
    Leave,
}

impl Settlement {
    const fn quiet(write: Write) -> Self {
        Self {
            write,
            again: Again::Leave,
            news: None,
        }
    }
}

/// The server wrote `revision` of the row as `server`: the stamp is the new base, and the row is
/// synced only when that revision is the one it still has (d52). A chapter the server has as
/// completed is completed here too.
fn accepted(current: &ChapterProgress, revision: u64, server: &PulledRow) -> Write {
    let synced = (current.revision == revision).then_some(SyncState::Synced);
    let completed = (server.completion == Completion::Completed).then_some(server.completion);
    Write::Update(ChapterProgress {
        total_pages: current.total_pages.or(server.total_pages),
        completion: completed.unwrap_or(current.completion),
        sync: synced.unwrap_or(SyncState::Unsynced),
        server_stamp: Some(server.stamp.as_str().to_owned()),
        ..current.clone()
    })
}

/// The server has another row. In this order: it is a push of this app whose answer was lost;
/// the chapter is being read from the server's position, so the row is sent once more; or the
/// server's row wins over the row that was sent, and a row saved again since keeps its old base.
fn conflicted(
    current: &ChapterProgress,
    (sent, earlier): (&Sent, &[Unanswered]),
    server: &PulledRow,
) -> Settlement {
    let this = Unanswered::of(&sent.row);
    let own = std::iter::once(&this)
        .chain(earlier)
        .find(|push| push.wrote(&sent.row, server));
    if let Some(push) = own {
        return Settlement::quiet(accepted(current, push.revision, server));
    }
    // A row with no base was never based on anything of the server: it is a chapter opened
    // before the first pull, whose page 0 would replace the real position.
    if sent.resend == Resend::Reader && sent.row.server_stamp.is_some() {
        let rebased = ChapterProgress {
            server_stamp: Some(server.stamp.as_str().to_owned()),
            ..current.clone()
        };
        return Settlement {
            write: Write::Update(rebased),
            again: Again::Queue,
            news: None,
        };
    }
    let told = Elsewhere::of(server);
    Settlement {
        write: replaced(current, sent, server),
        again: Again::Leave,
        news: Some(told).filter(|told| told.differs_from(Some(current))),
    }
}

fn replaced(current: &ChapterProgress, sent: &Sent, server: &PulledRow) -> Write {
    if current.revision != sent.row.revision {
        return Write::Keep;
    }
    if server.state == RowState::Deleted {
        return Write::Remove(server.stamp.clone());
    }
    Write::Replace(ChapterProgress {
        book: server.book.clone(),
        chapter: server.chapter.clone(),
        page: server.page,
        total_pages: server.total_pages.or(current.total_pages),
        completion: server.completion,
        revision: current.revision.saturating_add(1),
        sync: SyncState::Synced,
        server_stamp: Some(server.stamp.as_str().to_owned()),
    })
}

/// What `outcome` of the row `sent` does to the row as it is now, `current`. `earlier` are the
/// pushes of the chapter that got no answer.
#[must_use]
pub fn settle(
    current: Option<&ChapterProgress>,
    (sent, earlier): (&Sent, &[Unanswered]),
    outcome: &Outcome,
) -> Settlement {
    let Some(current) = current else {
        return Settlement::quiet(Write::Keep);
    };
    match outcome {
        Outcome::Accepted(server) => {
            Settlement::quiet(accepted(current, sent.row.revision, server))
        }
        Outcome::Conflict(server) => conflicted(current, (sent, earlier), server),
        Outcome::NotFound if current.revision == sent.row.revision => {
            Settlement::quiet(Write::Drop)
        }
        Outcome::NotFound | Outcome::Refused => Settlement::quiet(Write::Keep),
    }
}
