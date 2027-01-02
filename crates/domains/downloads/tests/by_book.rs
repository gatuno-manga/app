//! Every book with a download, in one query (#986): its counts and size, whose they are, the
//! chapters a request on all of them reaches, and that it stays fast with many books.

#![cfg(test)]

pub mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gatuno_content::Content;
use gatuno_downloads::adapters::MIGRATIONS;
use gatuno_downloads::{
    BookHolding, ByteCount, Failure, FileRecord, Intents, Owner, Progress, Queued, Record, Records,
    Request, Selection, State, StoredRecords, Waiting, by_book, fitting,
};
use gatuno_store::{Database, Migration, MigrationSet, Migrations, Tier};

use common::{AKIRA, BERSERK, Users, book, chapter, name, store, user};

const KINDS: [State; 9] = [
    State::QUEUED,
    State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)),
    State::Queued(Queued::Waiting(Waiting::Connection)),
    State::Paused,
    State::Failed(Failure::TimedOut),
    State::Failed(Failure::TimedOut),
    State::Done,
    State::Done,
    State::Done,
];

const REQUESTS: [Request; 5] = [
    Request::Download,
    Request::Pause,
    Request::Resume,
    Request::Retry,
    Request::Delete,
];

fn ana() -> Owner {
    Owner::User(user('1'))
}

fn file(text: &str, length: Option<u64>) -> FileRecord {
    FileRecord {
        name: name(text),
        length: length.map(ByteCount::new),
    }
}

/// A record of two files, one of them finished with `size` bytes.
fn record(number: u32, (text, state): (&str, State), size: u64) -> Record {
    Record {
        state,
        files: vec![file("1.webp", Some(size)), file("2.webp", None)],
        ..Record::queued(chapter(number), book(text))
    }
}

fn records() -> StoredRecords {
    StoredRecords::new(store(), Users::guest())
}

/// A guest with a chapter of Akira in every state and a running one of Berserk, queued last, and Ana
/// with one that failed for another reason and with one the guest has too.
fn filled() -> StoredRecords {
    let records = records();
    let each = |(number, state)| record(number, (AKIRA, state), u64::from(number));
    let akira = (1_u32..).zip(KINDS).map(each);
    let running = State::Running(Progress::new(2, 5));
    let berserk = record(20, (BERSERK, running), 1_000);
    let hers = [
        record(1, (AKIRA, State::Done), 7_000),
        record(30, (BERSERK, State::Failed(Failure::Server)), 9_000),
    ];
    let hers = hers.map(|each| Record {
        owner: ana(),
        ..each
    });
    for each in akira.chain([berserk]).chain(hers) {
        records.save(&each).expect("save");
    }
    records
}

fn held_by(records: &StoredRecords, owner: &Owner) -> Vec<BookHolding> {
    records.by_book(owner).expect("holdings")
}

#[test]
fn a_book_has_its_counts_and_the_size_of_its_finished_files() {
    let found = held_by(&filled(), &Owner::Guest);
    let books: Vec<_> = found.iter().map(|each| each.book.clone()).collect();
    assert_eq!(books, [book(BERSERK), book(AKIRA)], "the last queued first");
    let akira = found.last().expect("akira");
    let chapters = akira.summary.chapters;
    assert_eq!((chapters.queued, chapters.running), (3, 0));
    assert_eq!((chapters.paused, chapters.failed, chapters.done), (1, 2, 3));
    let held = akira.summary.held;
    assert_eq!((held.unmetered_network, held.connection), (1, 1));
    assert_eq!(akira.size, ByteCount::new(45));
    assert_eq!(akira.failure, Some(Failure::TimedOut));
    let berserk = found.first().expect("berserk");
    assert_eq!(berserk.summary.progress, Progress::new(2, 5));
}

#[test]
fn the_query_says_what_the_records_say_for_each_owner() {
    let records = filled();
    let everyone = records.everyone().expect("records");
    for owner in [Owner::Guest, ana()] {
        let own = everyone.iter().filter(|each| each.owner == owner);
        let own: Vec<Record> = own.cloned().collect();
        assert_eq!(held_by(&records, &owner), by_book(&own));
        let found = REQUESTS.map(|asked| records.fitting((&owner, None), asked));
        let mut wanted = own;
        wanted.sort_by_key(|each| each.book.as_str().to_owned());
        assert_eq!(found, REQUESTS.map(|asked| Ok(fitting(&wanted, asked))));
    }
}

#[test]
fn a_request_on_one_book_reaches_that_book_alone() {
    let records = filled();
    let of_book = |asked| {
        let berserk = book(BERSERK);
        let target = (&Owner::Guest, Some(&berserk));
        records.fitting(target, asked).expect("chapters")
    };
    assert_eq!(of_book(Request::Pause), [chapter(20)]);
    assert_eq!(of_book(Request::Delete), [chapter(20)]);
    assert!(of_book(Request::Retry).is_empty());
}

#[test]
fn another_user_is_neither_shown_nor_counted() {
    let records = filled();
    let hers = held_by(&records, &ana());
    let sizes: Vec<_> = hers.iter().map(|each| each.size.get()).collect();
    assert_eq!(sizes, [9_000, 7_000]);
    assert!(held_by(&records, &Owner::User(user('2'))).is_empty());
}

#[test]
fn reasons_that_differ_are_no_one_reason() {
    let records = records();
    for (number, why) in [(1, Failure::TimedOut), (2, Failure::Server)] {
        let failed = record(number, (AKIRA, State::Failed(why)), 1);
        records.save(&failed).expect("save");
    }
    let found = held_by(&records, &Owner::Guest);
    assert_eq!(found.first().expect("akira").failure, None);
}

#[test]
fn a_size_follows_every_write_of_the_record() {
    let records = records();
    records
        .save(&record(1, (AKIRA, State::Paused), 10))
        .expect("save");
    records
        .save(&record(1, (AKIRA, State::Paused), 25))
        .expect("save");
    let size = || {
        held_by(&records, &Owner::Guest)
            .first()
            .map(|each| each.size)
    };
    assert_eq!(size(), Some(ByteCount::new(25)));
    records.remove(&chapter(1)).expect("remove");
    assert_eq!(size(), None);
}

#[test]
fn a_pause_of_everything_stops_what_is_being_listed_and_a_resume_does_not() {
    let intents = Intents::default();
    let listing = |text| {
        let whole = Selection::Book(book(text));
        intents.begin((Request::Download, &whole), None)
    };
    let (akira, berserk) = (listing(AKIRA), listing(BERSERK));
    drop(intents.begin_all(Request::Resume));
    assert!(!akira.is_stopped() && !berserk.is_stopped());
    drop(intents.begin_all(Request::Pause));
    assert!(akira.is_stopped() && berserk.is_stopped());
    let after = listing(AKIRA);
    assert!(!after.is_stopped(), "what is asked for later goes on");
}

/// The set as it was before the size was on the row.
fn before() -> &'static [Migration] {
    let kept = MIGRATIONS.iter().take_while(|each| each.version < 7);
    MIGRATIONS.split_at(kept.count()).0
}

fn opened(path: &Path, downloads: &'static [Migration]) -> Database {
    let set = MigrationSet::new("gatuno-downloads", Tier::Domain, downloads);
    let sets = [Content::set(), set.after_sets(&["gatuno-content"])];
    Database::open(path, &sets).expect("store")
}

#[test]
fn a_store_from_before_gets_the_sizes_of_its_files() {
    let directory = tempfile::tempdir().expect("directory");
    let old = opened(directory.path(), before());
    let rows = format!(
        "INSERT INTO downloads_chapters (seq, chapter_id, book_id, state) \
             VALUES (1, '{}', '{AKIRA}', 'done'), (2, '{}', '{AKIRA}', 'queued'); \
         INSERT INTO downloads_files (record_seq, position, name, length) \
             VALUES (1, 0, '1.webp', 30), (1, 1, '2.webp', 12), (2, 0, '1.webp', NULL);",
        chapter(1),
        chapter(2)
    );
    old.connection().execute_batch(&rows).expect("rows");
    drop(old);
    let database = Arc::new(opened(directory.path(), MIGRATIONS));
    let records = StoredRecords::new(database, Users::guest());
    let found = held_by(&records, &Owner::Guest);
    assert_eq!(found.first().expect("akira").size, ByteCount::new(42));
}

const BOOKS: u32 = 200;
const CHAPTERS: u32 = 60;
/// What a change costs at most. It took about 15 ms on a desktop that was busy, and the sum over the
/// files ten times that (#986). The limit is wide, so that a slow machine does not fail it.
const LIMIT: Duration = Duration::from_millis(100);

/// 200 books of 60 chapters of 40 pages: 480,000 files.
fn crowd(database: &Database) {
    let fill = format!(
        "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < {}) \
         INSERT INTO downloads_chapters (chapter_id, book_id, state, bytes) \
         SELECT printf('c0000000-0000-4000-8000-%012d', i), \
                printf('b0000000-0000-4000-8000-%012d', i % {BOOKS}), 'done', 40000 FROM n; \
         WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i + 1 FROM n WHERE i < 39) \
         INSERT INTO downloads_files (record_seq, position, name, length) \
         SELECT c.seq, n.i, printf('%d.webp', n.i), 1000 FROM downloads_chapters c, n;",
        BOOKS.saturating_mul(CHAPTERS).saturating_sub(1)
    );
    database.connection().execute_batch(&fill).expect("rows");
}

#[test]
fn two_hundred_books_are_read_in_a_few_milliseconds() {
    let database = store();
    crowd(&database);
    let records = StoredRecords::new(database, Users::guest());
    let timed = || {
        let start = Instant::now();
        let found = held_by(&records, &Owner::Guest);
        let took = start.elapsed();
        assert_eq!(found.len(), 200);
        let first = found.first().expect("a book");
        assert_eq!(first.size, ByteCount::new(2_400_000));
        took
    };
    let best = (0..5).map(|_| timed()).min().expect("a run");
    println!("200 books, 12,000 chapters, 480,000 files: {best:?}");
    assert!(best < LIMIT, "{best:?}");
}
