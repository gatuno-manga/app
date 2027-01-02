//! A request over many chapters, as a screen asks it (#464).
//!
//! [`Downloads::apply`] stops at the first chapter that fails and tells its watchers after each
//! one. A selection of thousands of chapters wants neither: one chapter that cannot be queued must
//! not keep back the rest, and one action is one change for who watches.

use gatuno_core::{BookId, ChapterId};

use crate::application::downloads::{Asking, Downloads, listed};
use crate::application::intent::Intent;
use crate::application::watch::Changes;
use crate::domain::{
    BookHolding, ByteCount, Change, CutShort, DownloadError, Listed, Owner, Record, Request,
    Selection, StoreFailure, cut_short,
};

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
    /// Applies a request to each of `chapters`, as [`Downloads::apply`] does to one, while
    /// `goes_on` says so: it is asked before every chapter, so that a session that ends in the
    /// middle stops the request. The one chapter it may have reached by then is read and written
    /// as the owner of the request, never as the next user. A chapter the intent does not want any
    /// more is left as it is, and one that fails is counted while the rest go on. Watchers are
    /// told once, at the end.
    ///
    /// It writes the store once per chapter and does not yield: a caller with many chapters runs
    /// it on a thread that may block.
    pub fn apply_each(
        &self,
        (asking, chapters): (&Asking<'_>, &[ChapterId]),
        goes_on: impl Fn() -> bool,
    ) -> Bulk {
        let reached = chapters.iter().take_while(|_| goes_on());
        let each = reached.map(|chapter| self.change_one(asking, chapter));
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

    /// The owner of the records now: the user of the session, or the guest.
    #[must_use]
    pub fn owner(&self) -> Owner {
        self.ports.records.owner()
    }

    /// Notes a request at the moment it is asked for, for a caller that carries it out later
    /// ([`Intents::begin`](crate::Intents::begin)). It touches memory only.
    #[must_use]
    pub fn begin(&self, asked: (Request, &Selection), book: Option<&BookId>) -> Intent {
        self.intents.begin(asked, book)
    }

    /// The chapters of `book` that have a record now. A write that was under way when it is called
    /// is waited for, so what a request that was just stopped wrote last is there.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn recorded(&self, book: &BookId) -> Result<Vec<ChapterId>, DownloadError> {
        let _writing = self.writing();
        let found = self.ports.records.of_book(book)?;
        Ok(found.into_iter().map(|record| record.chapter).collect())
    }

    /// As [`Downloads::recorded`], the chapters of `language` alone (#1044).
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn recorded_in(
        &self,
        book: &BookId,
        language: &str,
    ) -> Result<Vec<ChapterId>, DownloadError> {
        let found = self.recorded(book)?.into_iter();
        let of_language = found.map(|chapter| self.if_of(chapter, language));
        let of_language = of_language.filter_map(Result::transpose);
        Ok(of_language.collect::<Result<_, StoreFailure>>()?)
    }

    /// `chapter`, when it is of `language`.
    fn if_of(&self, chapter: ChapterId, language: &str) -> Result<Option<ChapterId>, StoreFailure> {
        let found = self.ports.catalog.language_of(&chapter)?;
        Ok((found.as_deref() == Some(language)).then_some(chapter))
    }

    /// [`Downloads::begin`] for what `owner` asks of every book at once: a pause or a delete of
    /// everything also stops every whole book that is being listed.
    #[must_use]
    pub fn begin_all(&self, asked: Request) -> Intent {
        self.intents.begin_all(asked)
    }

    /// The chapters of `owner` that `asked` does something to now, of `book` or of every book,
    /// those of one book together: the work of a request on all of them goes through no chapter
    /// it leaves as it is. A write under way is waited for, as in [`Downloads::recorded`].
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn fitting(
        &self,
        target: (&Owner, Option<&BookId>),
        asked: Request,
    ) -> Result<Vec<ChapterId>, DownloadError> {
        let _writing = self.writing();
        Ok(self.ports.records.fitting(target, asked)?)
    }

    /// What `owner` has of each book with a download (#986), the book a chapter was queued for last
    /// first. It is one query, and it reads the records as they are stored: until the files were
    /// checked at start (#852), a chapter that lost one still counts as done.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn by_book(&self, owner: &Owner) -> Result<Vec<BookHolding>, DownloadError> {
        Ok(self.ports.records.by_book(owner)?)
    }

    /// The free space where the downloads are, `None` when the system does not say. It reads the
    /// disk.
    #[must_use]
    pub fn free_space(&self) -> Option<ByteCount> {
        self.ports.files.free()
    }

    /// Every chapter of `book` the server lists, loaded on a screen or not, and whether it can be
    /// downloaded yet (`DOWN-C3`): what a download of the whole book queues, for a caller that
    /// applies it by itself.
    ///
    /// # Errors
    /// [`DownloadError::NeedsConnection`] while the server cannot be reached (`DOWN-O2`);
    /// [`DownloadError::Catalog`] otherwise.
    pub async fn listed(&self, book: &BookId) -> Result<Vec<Listed>, DownloadError> {
        listed(&*self.ports.catalog, book).await
    }

    /// The one language the user chose to see of `book` (#1044); none is every language.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn chosen_language(&self, book: &BookId) -> Result<Option<String>, DownloadError> {
        Ok(self.ports.catalog.chosen_language(book)?)
    }

    /// Whether `listed` is shorter than the server says `book` is, asked for now.
    pub(super) async fn shortage(&self, book: &BookId, listed: &[Listed]) -> Option<CutShort> {
        cut_short(listed, self.ports.catalog.stated(book).await)
    }

    /// Every write to a record of any book and any user, from now on.
    #[must_use]
    pub fn changes(&self) -> Changes {
        Changes::new(self.subscribe())
    }

    /// The records of `book` as a reader sees them, with the files checked (#852), in the order the
    /// chapters were first queued: one read gives the
    /// states and the size of the files.
    ///
    /// # Errors
    /// [`DownloadError::Store`].
    pub fn records_of(&self, book: &BookId) -> Result<Vec<Record>, DownloadError> {
        Ok(self.seen.of_book(book)?)
    }
}
