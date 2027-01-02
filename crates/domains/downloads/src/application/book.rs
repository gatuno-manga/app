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
use crate::domain::{
    CutShort, DownloadError, Listed, Owner, Request, Scopes, Selection, of_language,
};

/// A book to download, and who asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WholeBook {
    /// The book.
    pub book: BookId,
    /// Who asks: the user the card was shown to.
    pub asked_by: Owner,
}

/// What came of the download of a whole book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookQueued {
    /// Every chapter that is ready has a download now, or had one.
    Whole,
    /// The server listed fewer chapters than it says the book has; those are queued.
    CutShort(CutShort),
    /// Some chapters could not be queued; the others are.
    Incomplete {
        /// How many could not.
        chapters: u32,
    },
    /// The session is not, or is no more, the one of the user who asked: nothing more is queued.
    SessionChanged,
    /// The book was paused or deleted meanwhile, from another screen or the notification: what was
    /// asked for last holds, and there is nothing left to say of this.
    Stopped,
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

/// Why an order ended early.
enum Stop {
    /// With nothing to say of the list or of the chapters.
    Quiet(BookQueued),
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
            Err(Stop::Quiet(why)) => Ok(why),
            Err(Stop::Failed(error)) => Err(error),
        }
    }

    async fn list_and_queue(self) -> Result<BookQueued, Stop> {
        let scope = self.queue.scopes.current();
        let is_theirs = Owner::of(scope.user_id()) == self.asked.asked_by;
        is_theirs
            .then_some(())
            .ok_or(Stop::Quiet(BookQueued::SessionChanged))?;
        self.intent.after_stops().await;
        let found = self.queue.downloads.listed(&self.asked.book).await;
        // Before the answer is looked at: what failed is not of the user who is there now, nor of
        // an order that was stopped.
        self.still_holds(&scope)?;
        let listed = found?;
        // The language chosen on the book page, as its "Download all" takes it (#1044).
        let chosen = self.queue.downloads.chosen_language(&self.asked.book)?;
        let (order, scope, listed, queued) = self.queue_listed(scope, (listed, chosen)).await?;
        order.still_holds(&scope)?;
        let short = order.shortage(queued, &listed).await;
        order.still_holds(&scope)?;
        Ok(short.map_or(queued, BookQueued::CutShort))
    }

    /// Queues what is ready of the list. One write of the store for each chapter would hold a worker
    /// of the runtime for long, so it is done on a thread that may block.
    async fn queue_listed(
        self,
        scope: RequestScope,
        listed: (Vec<Listed>, Option<String>),
    ) -> Result<(Self, RequestScope, Vec<Listed>, BookQueued), Stop> {
        let work = spawn_blocking(move || self.queued_with(scope, listed));
        // A thread that died queued nothing it can tell of.
        let died = |_| Stop::Quiet(BookQueued::Incomplete { chapters: 1 });
        work.await.map_err(died)
    }

    /// Queues, and gives back what it was given for the count that follows.
    fn queued_with(
        self,
        scope: RequestScope,
        (listed, chosen): (Vec<Listed>, Option<String>),
    ) -> (Self, RequestScope, Vec<Listed>, BookQueued) {
        let wanted = of_language(listed.clone(), chosen.as_deref());
        let queued = self.queue_each(&scope, &ready(wanted));
        (self, scope, listed, queued)
    }

    /// The count is asked for after the chapters are queued, so that they do not wait for it.
    async fn shortage(&self, queued: BookQueued, listed: &[Listed]) -> Option<CutShort> {
        let (downloads, book) = (&self.queue.downloads, &self.asked.book);
        match queued {
            BookQueued::Whole => downloads.shortage(book, listed).await,
            _ => None,
        }
    }

    fn still_holds(&self, scope: &RequestScope) -> Result<(), Stop> {
        let ended = match (self.queue.is_current(scope), self.intent.is_stopped()) {
            (false, _) => BookQueued::SessionChanged,
            (true, true) => BookQueued::Stopped,
            (true, false) => return Ok(()),
        };
        Err(Stop::Quiet(ended))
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
            0 => BookQueued::Whole,
            chapters => BookQueued::Incomplete { chapters },
        }
    }
}
