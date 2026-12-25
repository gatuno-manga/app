//! The download of a whole book asked for away from its screen (#611): the quick actions of a book
//! card, whichever screen shows the card.
//!
//! It is the "Download all" of the book details (`DOWN-C3`) over the same calls: the intent is noted
//! when it is asked for, the list comes from the server, and what is ready is queued for the user
//! who asked.

use std::sync::Arc;

use gatuno_core::{BookId, ChapterId, RequestScope};
use tokio::task::spawn_blocking;

use crate::application::bulk::Bulk;
use crate::application::downloads::{Asking, Downloads, ready};
use crate::application::intent::Intent;
use crate::domain::{DownloadError, Owner, Request, Scopes, Selection};

/// A book to download: who asks, and how many chapters the list the user looks at says it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WholeBook {
    /// The book.
    pub book: BookId,
    /// Who asks: the user the card was shown to.
    pub asked_by: Owner,
    /// The chapters the book is said to have, when that is known.
    pub stated: Option<u32>,
}

/// What came of the download of a whole book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookQueued {
    /// Every chapter that is ready has a download now, or had one.
    Whole,
    /// The server listed fewer chapters than the book has: it gives at most 200 and says they are
    /// all (`gatuno-manga/api#111`). Those are queued.
    CutShort {
        /// The chapters listed.
        listed: u32,
        /// The chapters the book is said to have.
        stated: u32,
    },
    /// Some chapters could not be queued; the others are.
    Incomplete {
        /// How many could not.
        chapters: u32,
    },
    /// The session is not, or is no more, the one of the user who asked: nothing more is queued.
    SessionChanged,
}

/// Queues whole books, for the callers that show no chapters.
#[derive(Debug, Clone)]
pub struct BookQueue {
    downloads: Arc<Downloads>,
    scopes: Arc<dyn Scopes>,
}

/// A download of a whole book that was asked for and is not carried out yet.
#[derive(Debug)]
pub struct BookOrder {
    queue: BookQueue,
    asked: WholeBook,
    intent: Intent,
}

/// Why an order ended before it queued anything.
enum Stop {
    SessionChanged,
    Failed(DownloadError),
}

impl From<DownloadError> for Stop {
    fn from(error: DownloadError) -> Self {
        Self::Failed(error)
    }
}

impl BookQueue {
    /// The queue over the downloads, for the user `scopes` says the session has.
    #[must_use]
    pub fn new(downloads: Arc<Downloads>, scopes: Arc<dyn Scopes>) -> Self {
        Self { downloads, scopes }
    }

    /// Notes that the download is asked for, so that a pause or a delete of the book from now on
    /// stops it. It touches memory only.
    #[must_use]
    pub fn begin(&self, asked: WholeBook) -> BookOrder {
        let whole = Selection::Book(asked.book.clone());
        BookOrder {
            intent: self.downloads.begin((Request::Download, &whole), None),
            queue: self.clone(),
            asked,
        }
    }

    fn is_current(&self, scope: &RequestScope) -> bool {
        scope.is_current(&self.scopes.current())
    }
}

impl BookOrder {
    /// Reads the list of the book from the server and queues what is ready.
    ///
    /// # Errors
    /// [`DownloadError::NeedsConnection`] while the server cannot be reached (`DOWN-O2`), and
    /// [`DownloadError::Catalog`] when the list failed: nothing is queued then.
    pub async fn carry_out(self) -> Result<BookQueued, DownloadError> {
        match self.list_and_queue().await {
            Ok(queued) => Ok(queued),
            Err(Stop::SessionChanged) => Ok(BookQueued::SessionChanged),
            Err(Stop::Failed(error)) => Err(error),
        }
    }

    async fn list_and_queue(self) -> Result<BookQueued, Stop> {
        let scope = self.queue.scopes.current();
        let is_theirs = Owner::of(scope.user_id()) == self.asked.asked_by;
        is_theirs.then_some(()).ok_or(Stop::SessionChanged)?;
        let found = self.queue.downloads.listed(&self.asked.book).await;
        // Before the answer is looked at: what failed is not of the user who is there now.
        let goes_on = self.queue.is_current(&scope);
        goes_on.then_some(()).ok_or(Stop::SessionChanged)?;
        let listed = found?;
        let short = cut_short(listed.len(), self.asked.stated);
        // One write of the store for each chapter: it would hold a worker of the runtime for long.
        let work = spawn_blocking(move || self.queue_each(&scope, &ready(listed)));
        // A thread that died queued nothing it can tell of.
        let queued = work.await.unwrap_or(BookQueued::Incomplete { chapters: 1 });
        Ok(match (queued, short) {
            (BookQueued::Whole, Some(cut)) => cut,
            _ => queued,
        })
    }

    fn queue_each(&self, scope: &RequestScope, chapters: &[ChapterId]) -> BookQueued {
        let asking = Asking {
            asked: Request::Download,
            owner: &self.asked.asked_by,
            intent: &self.intent,
        };
        let goes_on = || self.queue.is_current(scope);
        let Bulk { failed, .. } = self
            .queue
            .downloads
            .apply_each((&asking, chapters), goes_on);
        match failed {
            _ if !goes_on() => BookQueued::SessionChanged,
            0 => BookQueued::Whole,
            chapters => BookQueued::Incomplete { chapters },
        }
    }
}

fn cut_short(listed: usize, stated: Option<u32>) -> Option<BookQueued> {
    let listed = u32::try_from(listed).unwrap_or(u32::MAX);
    let stated = stated.filter(|stated| listed < *stated)?;
    Some(BookQueued::CutShort { listed, stated })
}
