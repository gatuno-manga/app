//! What the downloads of one book come to, for a page that lists every book with one (#986).

use gatuno_core::{BookId, ChapterId};

use crate::domain::file::ByteCount;
use crate::domain::record::{Record, Summary};
use crate::domain::state::{Change, Failure, Request, State, request};

/// The downloads an owner has of one book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookHolding {
    /// The book.
    pub book: BookId,
    /// Its chapters by state, the causes that hold some back, and the files of the running ones.
    pub summary: Summary,
    /// The bytes of the finished files of its chapters, whatever their state: what it takes on the
    /// device, and what a delete frees unless another owner holds a chapter too.
    pub size: ByteCount,
    /// Why its failed chapters failed, when all did for one reason.
    pub failure: Option<Failure>,
}

impl BookHolding {
    /// The holding of no chapter yet.
    #[must_use]
    pub fn empty(book: BookId) -> Self {
        Self {
            book,
            summary: Summary::default(),
            size: ByteCount::default(),
            failure: None,
        }
    }

    /// Adds `count` chapters in `state`, which has the progress of all of them, with `size` bytes in
    /// all.
    pub fn add(&mut self, (state, count): (State, u32), size: ByteCount) {
        self.failure = match (self.summary.chapters.failed, self.failure, state) {
            (0, _, State::Failed(why)) => Some(why),
            (_, Some(known), State::Failed(why)) if known != why => None,
            (_, known, _) => known,
        };
        self.summary = self.summary.with_many(state, count);
        self.size = self.size.plus(size);
    }
}

/// The holdings of `records`, given in queue order: the book a chapter was queued for last comes
/// first.
#[must_use]
pub fn by_book(records: &[Record]) -> Vec<BookHolding> {
    let mut books: Vec<BookHolding> = Vec::new();
    for record in records.iter().rev() {
        let known = books.iter().position(|each| each.book == record.book);
        let place = known.unwrap_or(books.len());
        books.extend(
            known
                .is_none()
                .then(|| BookHolding::empty(record.book.clone())),
        );
        let held = books.get_mut(place).into_iter();
        held.for_each(|each| each.add((record.state, 1), record.size()));
    }
    books
}

/// The chapters of `records` that `asked` does something to.
#[must_use]
pub fn fitting(records: &[Record], asked: Request) -> Vec<ChapterId> {
    let fits = |record: &&Record| request(Some(record.state), asked) != Change::Keep;
    let found = records.iter().filter(fits);
    found.map(|record| record.chapter.clone()).collect()
}
