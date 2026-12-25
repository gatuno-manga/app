//! A request over many chapters (#464): the chapters after one that fails go on, the watchers are
//! told once, a session that ends stops it, and it never reads every record for each chapter.

#![cfg(test)]

pub mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use gatuno_core::{BookId, ChapterId};
use gatuno_downloads::{
    Bulk, DiskFiles, Downloads, Event, Failure, Owner, Ports, Record, Records, Request, State,
    StoreFailure, StoredRecords,
};

use common::{AKIRA, Library, Pins, Users, book, chapter, run, shelved, store, user};

fn chapters(numbers: impl IntoIterator<Item = u32>) -> Vec<ChapterId> {
    numbers.into_iter().map(chapter).collect()
}

const fn bulk(changed: u32, failed: u32) -> Bulk {
    Bulk { changed, failed }
}

#[test]
fn a_chapter_that_fails_is_counted_and_the_rest_go_on() {
    let fixture = shelved();
    let asked = chapters([1, 9, 2]);
    let done = fixture
        .downloads
        .apply_each((Request::Download, &asked), || true);
    assert_eq!(done, bulk(2, 1));
    let state = |number| fixture.downloads.state(&chapter(number)).expect("state");
    assert_eq!(state(2), Some(State::QUEUED));
    assert_eq!(state(9), None);
}

#[test]
fn the_watchers_are_told_once_and_only_of_a_change() {
    let fixture = shelved();
    let mut watch = fixture.downloads.watch_book(&book(AKIRA));
    let asked = chapters([1, 2, 3]);
    let ask = |asked_for| fixture.downloads.apply_each((asked_for, &asked), || true);
    assert_eq!(ask(Request::Download), bulk(3, 0));
    let told = run(watch.changed()).expect("told");
    assert_eq!(told.chapters.queued, 3);
    assert_eq!(ask(Request::Download), bulk(0, 0));
    assert_eq!(ask(Request::Resume), bulk(0, 0));
}

#[test]
fn a_session_that_ends_in_the_middle_leaves_the_records_of_the_next_user_alone() {
    let library = Library::new(2);
    library.shelve(&book(AKIRA), &chapters(1..=3));
    let (users, directory) = (Users::guest(), tempfile::tempdir().expect("directory"));
    let pins = Arc::new(Pins::default());
    let downloads = common::built_for(
        store(),
        (&library, &pins),
        (directory.path(), Arc::clone(&users)),
    );
    let all = chapters(1..=3);
    downloads.apply_each((Request::Download, &all), || true);
    users.sign_in(&user('1'));
    downloads.apply_each((Request::Download, &all), || true);
    let left = AtomicU32::new(1);
    let done = downloads.apply_each((Request::Delete, &all), || {
        let same = left.fetch_sub(1, Ordering::SeqCst) > 0;
        (!same).then(|| users.sign_out());
        same
    });
    assert_eq!(done, bulk(1, 0));
    let of_guest = downloads.records_of(&book(AKIRA)).expect("records");
    assert_eq!(of_guest.len(), 3, "the guest kept every download");
}

#[test]
fn the_whole_list_is_every_page_of_the_server() {
    let fixture = shelved();
    let listed = run(fixture.downloads.listed(&book(AKIRA)));
    assert_eq!(listed, Ok(chapters([1, 2, 3])));
}

/// The stored records, counting the reads that take every record of the user, of a book or of all.
#[derive(Debug)]
struct Counted {
    inner: StoredRecords,
    whole: Arc<AtomicU32>,
}

impl Counted {
    fn count<T>(&self, read: T) -> T {
        self.whole.fetch_add(1, Ordering::SeqCst);
        read
    }
}

impl Records for Counted {
    fn owner(&self) -> Owner {
        self.inner.owner()
    }

    fn everyone(&self) -> Result<Vec<Record>, StoreFailure> {
        self.count(self.inner.everyone())
    }

    fn get(&self, chapter: &ChapterId) -> Result<Option<Record>, StoreFailure> {
        self.inner.get(chapter)
    }

    fn of_book(&self, book: &BookId) -> Result<Vec<Record>, StoreFailure> {
        self.count(self.inner.of_book(book))
    }

    fn all(&self) -> Result<Vec<Record>, StoreFailure> {
        self.count(self.inner.all())
    }

    fn save(&self, record: &Record) -> Result<(), StoreFailure> {
        self.inner.save(record)
    }

    fn remove(&self, chapter: &ChapterId) -> Result<(), StoreFailure> {
        self.inner.remove(chapter)
    }

    fn is_held(&self, chapter: &ChapterId) -> Result<bool, StoreFailure> {
        self.inner.is_held(chapter)
    }

    fn has_book(&self, book: &BookId) -> Result<bool, StoreFailure> {
        self.inner.has_book(book)
    }

    fn is_active(&self) -> Result<bool, StoreFailure> {
        self.inner.is_active()
    }
}

#[test]
fn a_request_over_many_chapters_reads_the_records_of_none_of_the_others() {
    let library = Library::new(100);
    let all = chapters(1..=300);
    library.shelve(&book(AKIRA), &all);
    let directory = tempfile::tempdir().expect("directory");
    let whole = Arc::new(AtomicU32::new(0));
    let pins = Arc::new(Pins::default());
    let downloads = Downloads::new(Ports {
        records: Arc::new(Counted {
            inner: StoredRecords::new(store(), Users::guest()),
            whole: Arc::clone(&whole),
        }),
        catalog: library,
        files: Arc::new(DiskFiles::new(directory.path().to_path_buf())),
        covers: Arc::<Pins>::clone(&pins),
    });
    downloads.apply_each((Request::Download, &all), || true);
    // A chapter that ended leaves a count, and the queue is asked about it at every request.
    let stopped = Event::Stopped(Failure::Server);
    downloads.report(&chapter(1), stopped).expect("failed");
    let failed = downloads.apply_each((Request::Pause, &all), || true);
    assert_eq!(failed, bulk(299, 0));
    assert_eq!(pins.held().len(), 1);
    let removed = downloads.apply_each((Request::Delete, &all), || true);
    assert_eq!(removed, bulk(300, 0));
    assert_eq!(whole.load(Ordering::SeqCst), 0);
    assert!(pins.held().is_empty(), "the last delete unpins the cover");
}
