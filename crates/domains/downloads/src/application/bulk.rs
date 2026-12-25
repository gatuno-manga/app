//! A request over many chapters, as a screen asks it (#464).
//!
//! [`Downloads::apply`] stops at the first chapter that fails and tells its watchers after each
//! one. A selection of thousands of chapters wants neither: one chapter that cannot be queued must
//! not keep back the rest, and one action is one change for who watches.

use gatuno_core::{BookId, ChapterId};

use crate::application::downloads::{Downloads, listed};
use crate::application::watch::Changes;
use crate::domain::{Change, DownloadError, Record, Request};

/// What [`Downloads::apply_each`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Bulk {
    /// How many chapters changed state or were created or removed.
    pub changed: u32,
    /// How many could not be: the store failed, or the chapter is not known.
    pub failed: u32,
}

/// Counts what one chapter of a request came to.
fn counted(bulk: Bulk, done: Result<Change, DownloadError>) -> Bulk {
    match done {
        Ok(Change::Keep) => bulk,
        Ok(_) => Bulk {
            changed: bulk.changed.saturating_add(1),
            ..bulk
        },
        Err(error) => with_failure(bulk, error),
    }
}

fn with_failure(bulk: Bulk, error: DownloadError) -> Bulk {
    tracing::warn!(%error, "a chapter of a request failed");
    Bulk {
        failed: bulk.failed.saturating_add(1),
        ..bulk
    }
}

impl Downloads {
    /// Applies `asked` to each of `chapters`, as [`Downloads::apply`] does to one, while
    /// `goes_on` says so: it is asked before every chapter, so that a session that ends in the
    /// middle stops the request before it reaches the records of the next user. A chapter that
    /// fails is counted and the rest go on. Watchers are told once, at the end.
    ///
    /// It writes the store once per chapter and does not yield: a caller with many chapters runs
    /// it on a thread that may block.
    pub fn apply_each(
        &self,
        (asked, chapters): (Request, &[ChapterId]),
        goes_on: impl Fn() -> bool,
    ) -> Bulk {
        let reached = chapters.iter().take_while(|_| goes_on());
        let each = reached.map(|chapter| self.change_one(asked, chapter));
        let done = each.fold(Bulk::default(), counted);
        // A chapter that failed may have changed first: a delete that could not unpin the cover.
        match done {
            Bulk {
                changed: 0,
                failed: 0,
            } => (),
            _ => self.touched(),
        }
        done
    }

    /// Every chapter of `book` the server lists, loaded on a screen or not (`DOWN-C3`): what a
    /// download of the whole book queues, for a caller that applies it by itself.
    ///
    /// # Errors
    /// [`DownloadError::NeedsConnection`] while the server cannot be reached (`DOWN-O2`);
    /// [`DownloadError::Catalog`] otherwise.
    pub async fn listed(&self, book: &BookId) -> Result<Vec<ChapterId>, DownloadError> {
        listed(&*self.ports.catalog, book).await
    }

    /// Every write to a record of any book and any user, from now on.
    #[must_use]
    pub fn changes(&self) -> Changes {
        Changes::new(self.subscribe())
    }

    /// The records of `book`, in the order the chapters were first queued: one read gives the
    /// states and the size of the files.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn records_of(&self, book: &BookId) -> Result<Vec<Record>, DownloadError> {
        Ok(self.ports.records.of_book(book)?)
    }
}
