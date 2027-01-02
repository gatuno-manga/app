//! The ports of the crate. `adapters` implements them over the store, `content` and the disk.

use std::fmt;
use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;

use gatuno_core::{BookId, ChapterId};

use crate::domain::auto::Listed;
use crate::domain::by_book::{BookHolding, by_book, fitting};
use crate::domain::error::{CatalogError, StoreFailure};
use crate::domain::file::{ByteCount, FileName};
use crate::domain::record::{Owner, Record};
use crate::domain::snapshot::Snapshot;
use crate::domain::state::Request;

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// The place of a record in the queue of every owner, for a read in pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Place(i64);

impl Place {
    /// The place `seq` names.
    #[must_use]
    pub const fn new(seq: i64) -> Self {
        Self(seq)
    }

    /// The number of the place.
    #[must_use]
    pub const fn get(self) -> i64 {
        self.0
    }

    /// The place after this one.
    #[must_use]
    pub const fn next(self) -> Self {
        Self(self.0.saturating_add(1))
    }
}

/// The records of the downloads.
///
/// Every record is of one owner, and every read and write below, except [`Records::everyone`] and
/// [`Records::done_from`], sees only the records of the owner of the session now ([`Records::owner`]): another user's
/// queue is neither run nor counted nor read, and it is there again when that user is back.
pub trait Records: Send + Sync + fmt::Debug {
    /// Who the session is now: the owner of the records the other calls see.
    fn owner(&self) -> Owner;

    /// Every record of every owner, in queue order: for the sweeps of the start, which must not
    /// treat another owner's files as left over.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn everyone(&self) -> Result<Vec<Record>, StoreFailure>;

    /// At most `most` done records of every owner, from `place` on, in queue order: the check of the
    /// files at start reads them in pages, so that it never holds the store for long.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn done_from(&self, place: Place, most: u32) -> Result<Vec<(Place, Record)>, StoreFailure>;

    /// The record of a chapter.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn get(&self, chapter: &ChapterId) -> Result<Option<Record>, StoreFailure> {
        self.get_of(&self.owner(), chapter)
    }

    /// The record `owner` has of a chapter: for a request that was made as that owner, whoever
    /// the session has by now.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn get_of(&self, owner: &Owner, chapter: &ChapterId) -> Result<Option<Record>, StoreFailure>;

    /// The records of a book, in queue order.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn of_book(&self, book: &BookId) -> Result<Vec<Record>, StoreFailure>;

    /// Every record, in queue order: the order in which chapters were first queued.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn all(&self) -> Result<Vec<Record>, StoreFailure>;

    /// The queued records that wait for a cause, in queue order. It is read at each change of the
    /// network with no run live, so it does not go through the done ones.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn waiting(&self) -> Result<Vec<Record>, StoreFailure>;

    /// Writes the record whole, under its own owner, its files with it. A chapter keeps its place
    /// in the queue, and the record another owner has of it is left alone (#765).
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not write it.
    fn save(&self, record: &Record) -> Result<(), StoreFailure>;

    /// Removes the record and its files; a record that is not there is not an error.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not remove it.
    fn remove(&self, chapter: &ChapterId) -> Result<(), StoreFailure> {
        self.remove_of(&self.owner(), chapter)
    }

    /// Removes the record `owner` has of a chapter, as [`Records::get_of`] reads it.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not remove it.
    fn remove_of(&self, owner: &Owner, chapter: &ChapterId) -> Result<(), StoreFailure>;

    /// Keeps what the download of `chapter` by `owner` was made from, with the record, which
    /// takes it away when it is removed. A write of the record leaves it.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not write it.
    fn keep(&self, key: (&Owner, &ChapterId), snapshot: &Snapshot) -> Result<(), StoreFailure>;

    /// What [`Records::keep`] kept; `None` for a download from before it was.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn kept(&self, owner: &Owner, chapter: &ChapterId) -> Result<Option<Snapshot>, StoreFailure>;

    /// The records every owner has of `chapter`: they share its files.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn holders(&self, chapter: &ChapterId) -> Result<Vec<Record>, StoreFailure> {
        let everyone = self.everyone()?.into_iter();
        Ok(everyone
            .filter(|record| record.chapter == *chapter)
            .collect())
    }

    /// Whether any owner has a record of `chapter`. Asked for every chapter that is deleted, so
    /// the store answers it without reading the records.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn is_held(&self, chapter: &ChapterId) -> Result<bool, StoreFailure> {
        let everyone = self.everyone()?;
        Ok(everyone.iter().any(|record| record.chapter == *chapter))
    }

    /// Whether `owner` has a record of `book`. Asked as [`Records::is_held`] is.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn has_book(&self, owner: &Owner, book: &BookId) -> Result<bool, StoreFailure> {
        let everyone = self.everyone()?;
        let mut own = everyone.iter().filter(|record| record.owner == *owner);
        Ok(own.any(|record| record.book == *book))
    }

    /// Whether a chapter is queued, held or running. Asked as [`Records::is_held`] is, for a
    /// chapter that is queued.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn is_active(&self) -> Result<bool, StoreFailure> {
        Ok(self.all()?.iter().any(Record::is_active))
    }

    /// What `owner` has of each book with a record, the book a chapter was queued for last first
    /// (#986). Asked at every change while a page shows it, so the store answers it in one query that
    /// reads no file of a chapter.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn by_book(&self, owner: &Owner) -> Result<Vec<BookHolding>, StoreFailure> {
        Ok(by_book(&owned(self.everyone()?, (owner, None))))
    }

    /// The chapters of `owner` that `asked` does something to, of `book` or of every book, those of
    /// one book together.
    ///
    /// # Errors
    /// [`StoreFailure`] when the store could not answer.
    fn fitting(
        &self,
        (owner, book): (&Owner, Option<&BookId>),
        asked: Request,
    ) -> Result<Vec<ChapterId>, StoreFailure> {
        let mut records = owned(self.everyone()?, (owner, book));
        records.sort_by(|one, other| one.book.as_str().cmp(other.book.as_str()));
        Ok(fitting(&records, asked))
    }
}

/// The records of `owner`, of `book` when it is given.
fn owned(everyone: Vec<Record>, (owner, book): (&Owner, Option<&BookId>)) -> Vec<Record> {
    let theirs = |record: &Record| {
        record.owner == *owner && book.is_none_or(|wanted| record.book == *wanted)
    };
    everyone.into_iter().filter(theirs).collect()
}

/// One page of the chapter ids of a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CatalogPage {
    /// The chapters of the page, and whether each can be downloaded yet.
    pub chapters: Vec<Listed>,
    /// The cursor of the next page, `None` on the last.
    pub next: Option<String>,
}

/// What the crate needs to know of the chapters of `content`.
pub trait Catalog: Send + Sync + fmt::Debug {
    /// The book of a chapter this device has seen, from the cache.
    ///
    /// # Errors
    /// [`StoreFailure`] when the cache could not answer.
    fn book_of(&self, chapter: &ChapterId) -> Result<Option<BookId>, StoreFailure>;

    /// The one language the user of the session chose to see of a book (#1044); none is every
    /// language.
    ///
    /// # Errors
    /// [`StoreFailure`] when the cache could not answer.
    fn chosen_language(&self, book: &BookId) -> Result<Option<String>, StoreFailure>;

    /// The language of a chapter this device has seen, from the cache.
    ///
    /// # Errors
    /// [`StoreFailure`] when the cache could not answer.
    fn language_of(&self, chapter: &ChapterId) -> Result<Option<String>, StoreFailure>;

    /// Whether this device has the book in its cache: a book the check of new chapters queues for
    /// must still be there when the record is written.
    ///
    /// # Errors
    /// [`StoreFailure`] when the cache could not answer.
    fn knows_book(&self, book: &BookId) -> Result<bool, StoreFailure>;

    /// A page of the chapter list of a book, from `cursor` (`None`: the first page). A list that
    /// came from the cache because the server was unreachable is
    /// [`CatalogError::NeedsConnection`]: it may be a part.
    fn page<'port>(
        &'port self,
        book: &'port BookId,
        cursor: Option<&'port str>,
    ) -> PortFuture<'port, Result<CatalogPage, CatalogError>>;

    /// How many chapters the server says the book has, asked for now. `None` when it does not say or
    /// does not answer: a count from the cache can be old and says nothing.
    fn stated<'port>(&'port self, book: &'port BookId) -> PortFuture<'port, Option<u32>>;
}

/// The files on the disk.
///
/// Their lengths are read from the metadata alone, and the sweeps remove what no record asks for.
/// Every sweep is best effort: a file that cannot be removed is logged and the next reconcile
/// tries again.
pub trait Files: Send + Sync + fmt::Debug {
    /// The length of a file under its final name, `None` when there is none.
    ///
    /// It reads the disk synchronously, from the metadata, and is for the reconcile of the start,
    /// not for a hot path.
    fn length(&self, chapter: &ChapterId, name: &FileName) -> Option<ByteCount>;

    /// The path of a file under its final name: the download directory, the chapter id and the
    /// validated name, so it cannot leave the directory. It says nothing of whether the file is
    /// there.
    fn path(&self, chapter: &ChapterId, name: &FileName) -> PathBuf;

    /// Deletes the temporary files of the download directory but the bytes saved of the chapters
    /// `unfinished`, from which their next transfer goes on. It is for the start of a run, before
    /// anything is written.
    fn remove_temporaries(&self, unfinished: &[ChapterId]);

    /// Deletes the directory of every chapter not in `listed`: what a delete or a crash left
    /// after the record went.
    fn remove_unlisted(&self, listed: &[ChapterId]);

    /// Deletes the directory of a chapter, with its files, and the bytes saved of one that was cut
    /// off.
    fn remove_chapter(&self, chapter: &ChapterId);

    /// The names of the files a chapter has on the disk, in any folder of it.
    fn names(&self, chapter: &ChapterId) -> Vec<FileName>;

    /// Deletes one file of a chapter, for one no record names any more while others of the
    /// chapter stay.
    fn remove_file(&self, chapter: &ChapterId, name: &FileName);

    /// The free space where the files are, `None` when the system does not say.
    fn free(&self) -> Option<ByteCount> {
        None
    }
}
