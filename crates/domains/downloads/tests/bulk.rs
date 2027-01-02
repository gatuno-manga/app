//! A request over many chapters (#464): the chapters after one that fails go on, the watchers are
//! told once, a session that ends stops it, and it never reads every record for each chapter.

#![cfg(test)]

pub mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use gatuno_core::{BookId, ChapterId};
use gatuno_downloads::{
    Asking, Bulk, DiskFiles, Downloads, Event, Failure, Intent, Owner, Place, Ports, Record,
    Records, Request, Selection, Snapshot, State, StoreFailure, StoredRecords,
};

use common::{
    AKIRA, BERSERK, Fixture, Library, Pins, Users, book, chapter, run, shelved, store, user,
};

fn chapters(numbers: impl IntoIterator<Item = u32>) -> Vec<ChapterId> {
    numbers.into_iter().map(chapter).collect()
}

/// Carries `asked` out as a screen does: noted first, as the owner of the session then.
fn each(
    downloads: &Downloads,
    (asked, chapters): (Request, &[ChapterId]),
    goes_on: impl Fn() -> bool,
) -> Bulk {
    let owner = downloads.owner();
    let selection = Selection::Chapters(chapters.to_vec());
    let intent = downloads.begin((asked, &selection), Some(&book(AKIRA)));
    let asking = Asking {
        asked,
        owner: &owner,
        intent: &intent,
    };
    downloads.apply_each((&asking, chapters), goes_on)
}

const fn bulk(changed: u32, failed: u32) -> Bulk {
    Bulk { changed, failed }
}

#[test]
fn a_chapter_that_fails_is_counted_and_the_rest_go_on() {
    let fixture = shelved();
    let asked = chapters([1, 9, 2]);
    let done = each(&fixture.downloads, (Request::Download, &asked), || true);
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
    let ask = |asked_for| each(&fixture.downloads, (asked_for, &asked), || true);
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
    each(&downloads, (Request::Download, &all), || true);
    users.sign_in(&user('1'));
    each(&downloads, (Request::Download, &all), || true);
    let left = AtomicU32::new(1);
    let done = each(&downloads, (Request::Delete, &all), || {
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
    let ids = listed.map(|all| all.into_iter().map(|each| each.chapter).collect());
    assert_eq!(ids, Ok(chapters([1, 2, 3])));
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
    fn keep(&self, key: (&Owner, &ChapterId), snapshot: &Snapshot) -> Result<(), StoreFailure> {
        self.inner.keep(key, snapshot)
    }

    fn kept(&self, owner: &Owner, chapter: &ChapterId) -> Result<Option<Snapshot>, StoreFailure> {
        self.inner.kept(owner, chapter)
    }

    fn holders(&self, chapter: &ChapterId) -> Result<Vec<Record>, StoreFailure> {
        self.inner.holders(chapter)
    }

    fn owner(&self) -> Owner {
        self.inner.owner()
    }

    fn done_from(&self, place: Place, most: u32) -> Result<Vec<(Place, Record)>, StoreFailure> {
        self.inner.done_from(place, most)
    }

    fn waiting(&self) -> Result<Vec<Record>, StoreFailure> {
        self.inner.waiting()
    }

    fn everyone(&self) -> Result<Vec<Record>, StoreFailure> {
        self.count(self.inner.everyone())
    }

    fn get_of(&self, owner: &Owner, chapter: &ChapterId) -> Result<Option<Record>, StoreFailure> {
        self.inner.get_of(owner, chapter)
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

    fn remove_of(&self, owner: &Owner, chapter: &ChapterId) -> Result<(), StoreFailure> {
        self.inner.remove_of(owner, chapter)
    }

    fn is_held(&self, chapter: &ChapterId) -> Result<bool, StoreFailure> {
        self.inner.is_held(chapter)
    }

    fn has_book(&self, owner: &Owner, book: &BookId) -> Result<bool, StoreFailure> {
        self.inner.has_book(owner, book)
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
    each(&downloads, (Request::Download, &all), || true);
    // A chapter that ended leaves a count, and the queue is asked about it at every request.
    let stopped = Event::Stopped(Failure::Server);
    downloads.report(&chapter(1), stopped).expect("failed");
    let failed = each(&downloads, (Request::Pause, &all), || true);
    assert_eq!(failed, bulk(299, 0));
    assert_eq!(pins.held().len(), 1);
    let removed = each(&downloads, (Request::Delete, &all), || true);
    assert_eq!(removed, bulk(300, 0));
    assert_eq!(whole.load(Ordering::SeqCst), 0);
    assert!(pins.held().is_empty(), "the last delete unpins the cover");
}

/// Notes that `asked` is asked for the chapters or the book, as a screen does.
fn noted(fixture: &Fixture, asked: Request, selection: &Selection) -> Intent {
    let intents = &fixture.downloads;
    intents.begin((asked, selection), Some(&book(AKIRA)))
}

/// Queues chapters 1 to 3 under an intent noted before.
fn queue_under(fixture: &Fixture, intent: &Intent) -> Bulk {
    let owner = fixture.downloads.owner();
    let asking = Asking {
        asked: Request::Download,
        owner: &owner,
        intent,
    };
    let all = chapters(1..=3);
    fixture.downloads.apply_each((&asking, &all), || true)
}

#[test]
fn a_book_paused_or_deleted_after_it_was_asked_for_is_not_queued() {
    let whole = Selection::Book(book(AKIRA));
    for asked in [Request::Pause, Request::Delete] {
        let fixture = shelved();
        let first = noted(&fixture, Request::Download, &whole);
        let _marked = noted(&fixture, asked, &whole);
        assert!(first.is_stopped());
        assert_eq!(queue_under(&fixture, &first), bulk(0, 0));
        // What is asked for afterwards is wanted.
        let later = noted(&fixture, Request::Download, &whole);
        assert_eq!(queue_under(&fixture, &later), bulk(3, 0));
    }
}

#[test]
fn a_pause_of_the_book_interrupts_the_request_that_is_being_written() {
    let fixture = shelved();
    let whole = Selection::Book(book(AKIRA));
    let (all, reached) = (chapters(1..=3), AtomicU32::new(0));
    let paused = || {
        let second = reached.fetch_add(1, Ordering::SeqCst) == 1;
        second.then(|| drop(noted(&fixture, Request::Pause, &whole)));
        true
    };
    let done = each(&fixture.downloads, (Request::Download, &all), paused);
    assert_eq!(done, bulk(1, 0));
    assert_eq!(fixture.downloads.state(&chapter(3)), Ok(None));
}

#[test]
fn a_pause_of_another_book_stops_nothing() {
    let fixture = shelved();
    let whole = Selection::Book(book(AKIRA));
    let first = noted(&fixture, Request::Download, &whole);
    let _other = noted(&fixture, Request::Pause, &Selection::Book(book(BERSERK)));
    assert_eq!(queue_under(&fixture, &first), bulk(3, 0));
}

#[test]
fn a_chapter_deleted_after_the_book_was_asked_for_is_not_queued() {
    let fixture = shelved();
    let first = noted(&fixture, Request::Download, &Selection::Book(book(AKIRA)));
    let two = Selection::Chapters(vec![chapter(2)]);
    let _marked = noted(&fixture, Request::Delete, &two);
    assert_eq!(queue_under(&fixture, &first), bulk(2, 0));
    assert_eq!(fixture.downloads.state(&chapter(2)), Ok(None));
}

#[test]
fn the_cancel_of_the_notification_stops_what_is_not_queued_yet() {
    let fixture = shelved();
    fixture.queue(&[1]);
    let first = noted(&fixture, Request::Download, &Selection::Book(book(AKIRA)));
    let paused = run(fixture.downloads.pause_active()).expect("paused");
    assert_eq!(paused.changed, 1);
    assert_eq!(queue_under(&fixture, &first), bulk(0, 0));
    assert_eq!(fixture.downloads.state(&chapter(3)), Ok(None));
}

#[test]
fn a_whole_book_leaves_out_the_chapters_the_server_has_not_ready() {
    let fixture = shelved();
    fixture.library.unready(chapter(2));
    let whole = Selection::Book(book(AKIRA));
    let done = run(fixture.downloads.apply(Request::Download, &whole));
    assert_eq!(done.map(|applied| applied.changed), Ok(2));
    assert_eq!(fixture.downloads.state(&chapter(2)), Ok(None));
}

#[test]
fn a_user_who_comes_after_the_check_of_the_session_is_not_touched() {
    let library = Library::new(2);
    library.shelve(&book(AKIRA), &[chapter(1), chapter(2)]);
    let (users, directory) = (Users::guest(), tempfile::tempdir().expect("directory"));
    let pins = Arc::new(Pins::default());
    let downloads = common::built_for(
        store(),
        (&library, &pins),
        (directory.path(), Arc::clone(&users)),
    );
    let one = [chapter(1)];
    each(&downloads, (Request::Download, &one), || true);
    users.sign_in(&user('1'));
    each(&downloads, (Request::Download, &one), || true);
    // The user leaves right after the check, before the chapter is read and written.
    let left_after = || {
        users.sign_out();
        true
    };
    let deleted = each(&downloads, (Request::Delete, &one), left_after);
    assert_eq!(deleted, bulk(1, 0));
    assert_eq!(downloads.state(&chapter(1)), Ok(Some(State::QUEUED)));
    users.sign_in(&user('1'));
    assert_eq!(downloads.state(&chapter(1)), Ok(None));
    let queued = each(&downloads, (Request::Download, &[chapter(2)]), left_after);
    assert_eq!(queued, bulk(1, 0));
    assert_eq!(downloads.state(&chapter(2)), Ok(None));
}

#[test]
fn what_is_asked_for_each_chapter_is_answered_by_an_index() {
    let database = store();
    let connection = database.connection();
    let plan_of = |condition: &str| {
        let sql = format!(
            "EXPLAIN QUERY PLAN SELECT EXISTS (SELECT 1 FROM downloads_chapters WHERE {condition})"
        );
        let mut statement = connection.prepare(&sql).expect("sql");
        let rows = statement.query_map([], |row| row.get::<_, String>(3));
        let steps: Vec<String> = rows.expect("plan").map(|row| row.expect("step")).collect();
        steps.join("; ")
    };
    let held = plan_of("chapter_id = 'c'");
    assert!(held.contains("SEARCH downloads_chapters USING"), "{held}");
    let active = plan_of("owner = 'guest' AND state IN ('queued', 'running')");
    assert!(active.contains("downloads_chapters_state"), "{active}");
    drop(connection);
}
