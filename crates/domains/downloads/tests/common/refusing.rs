//! A store that refuses what a test names: a write once or some times, or the read of the queue.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::{BookId, ChapterId};
use gatuno_downloads::{Owner, Place, Record, Records, Snapshot, State, StoreFailure};

/// What the test wants refused.
#[derive(Debug, Default)]
pub struct Refusals {
    states: Mutex<Vec<(State, u32)>>,
    refused: AtomicU32,
    unreadable: AtomicBool,
}

impl Refusals {
    /// Refuses the next `times` writes of a record in `state`.
    pub fn writes(&self, state: State, times: u32) {
        let mut states = self.states.lock().unwrap_or_else(PoisonError::into_inner);
        states.push((state, times));
    }

    /// How many writes were refused.
    #[must_use]
    pub fn refused(&self) -> u32 {
        self.refused.load(Ordering::SeqCst)
    }

    /// Makes the queue impossible to read, or possible again.
    pub fn reads(&self, reads: Reads) {
        self.unreadable
            .store(reads == Reads::Fail, Ordering::SeqCst);
    }

    fn take(&self, state: State) -> bool {
        let mut states = self.states.lock().unwrap_or_else(PoisonError::into_inner);
        let mut left = states.iter_mut().filter(|(refused, _)| *refused == state);
        let took = left.find_map(|(_, times)| times.checked_sub(1).map(|less| *times = less));
        let refused = u32::from(took.is_some());
        drop(states);
        self.refused.fetch_add(refused, Ordering::SeqCst);
        took.is_some()
    }
}

/// Whether the queue can be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reads {
    /// It can.
    Work,
    /// It cannot.
    Fail,
}

/// The records of `inner`, with the refusals of the test.
#[derive(Debug)]
pub struct Refusing {
    /// The store.
    pub inner: Arc<dyn Records>,
    /// What is refused.
    pub refusals: Arc<Refusals>,
}

impl Records for Refusing {
    fn owner(&self) -> Owner {
        self.inner.owner()
    }

    fn everyone(&self) -> Result<Vec<Record>, StoreFailure> {
        self.inner.everyone()
    }

    fn done_from(&self, place: Place, most: u32) -> Result<Vec<(Place, Record)>, StoreFailure> {
        self.inner.done_from(place, most)
    }

    fn get_of(&self, owner: &Owner, chapter: &ChapterId) -> Result<Option<Record>, StoreFailure> {
        self.inner.get_of(owner, chapter)
    }

    fn of_book(&self, book: &BookId) -> Result<Vec<Record>, StoreFailure> {
        self.inner.of_book(book)
    }

    fn all(&self) -> Result<Vec<Record>, StoreFailure> {
        let fails = self.refusals.unreadable.load(Ordering::SeqCst);
        let read = (!fails).then(|| self.inner.all());
        read.unwrap_or(Err(StoreFailure))
    }

    fn waiting(&self) -> Result<Vec<Record>, StoreFailure> {
        self.inner.waiting()
    }

    fn save(&self, record: &Record) -> Result<(), StoreFailure> {
        let refused = self.refusals.take(record.state);
        let written = (!refused).then(|| self.inner.save(record));
        written.unwrap_or(Err(StoreFailure))
    }

    fn keep(&self, key: (&Owner, &ChapterId), snapshot: &Snapshot) -> Result<(), StoreFailure> {
        self.inner.keep(key, snapshot)
    }

    fn kept(&self, owner: &Owner, chapter: &ChapterId) -> Result<Option<Snapshot>, StoreFailure> {
        self.inner.kept(owner, chapter)
    }

    fn remove_of(&self, owner: &Owner, chapter: &ChapterId) -> Result<(), StoreFailure> {
        self.inner.remove_of(owner, chapter)
    }
}
