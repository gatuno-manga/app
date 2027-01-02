//! A chapter two owners both hold (#765, #766): each keeps its own record, the files on disk are
//! the chapter's and stay while any owner has a record, and the cover of a book stays pinned
//! while any owner has a download of it.

#![cfg(test)]

pub mod common;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gatuno_content::Content;
use gatuno_downloads::adapters::MIGRATIONS;
use gatuno_downloads::{
    ByteCount, DiskFiles, Downloads, Event, Finished, Ledger, Owner, Place, Ports, Record, Records,
    Request, Selection, Snapshot, State, StoreFailure, StoredLedger, StoredRecords,
};
use gatuno_store::{Database, Migration, MigrationSet, Migrations, Tier};

use common::{AKIRA, Library, Pins, Users, book, built_for, chapter, name, run, store, user};

struct World {
    downloads: Downloads,
    users: Arc<Users>,
    pins: Arc<Pins>,
    directory: tempfile::TempDir,
}

fn world() -> World {
    let library = Library::new(2);
    library.shelve(&book(AKIRA), &[chapter(1), chapter(2)]);
    let pins = Arc::new(Pins::default());
    let directory = tempfile::tempdir().expect("directory");
    let users = Users::guest();
    let downloads = built_for(
        store(),
        (&library, &pins),
        (directory.path(), Arc::clone(&users)),
    );
    World {
        downloads,
        users,
        pins,
        directory,
    }
}

impl World {
    fn as_user(&self, tail: char) {
        self.users.sign_in(&user(tail));
    }

    fn ask(&self, asked: Request, number: u32) {
        let selection = Selection::Chapters(vec![chapter(number)]);
        run(self.downloads.apply(asked, &selection)).expect("request");
    }

    fn file(&self, number: u32) -> std::path::PathBuf {
        let target = chapter(number);
        self.directory.path().join(target.as_str()).join("1.png")
    }

    /// Queues chapter `number`, writes its one file and finishes it: done for the current user.
    fn finish(&self, number: u32) {
        self.ask(Request::Download, number);
        let target = chapter(number);
        self.downloads
            .report(&target, Event::Started)
            .expect("started");
        self.downloads
            .plan(&target, vec![name("1.png")])
            .expect("plan");
        common::write_file(&self.file(number), 3);
        let finished = Finished {
            name: name("1.png"),
            length: ByteCount::new(3),
        };
        self.downloads
            .complete(&target, &finished)
            .expect("complete");
        self.downloads
            .report(&target, Event::Finished)
            .expect("finished");
    }

    fn state(&self, number: u32) -> Option<State> {
        self.downloads.state(&chapter(number)).expect("state")
    }
}

#[test]
fn two_owners_each_keep_their_own_record_of_a_chapter() {
    let world = world();
    world.as_user('1');
    world.finish(1);
    world.as_user('2');
    assert_eq!(world.state(1), None);
    world.ask(Request::Download, 1);
    assert_eq!(world.state(1), Some(State::QUEUED));
    world.as_user('1');
    assert_eq!(world.state(1), Some(State::Done));
    let record = world.downloads.record(&chapter(1)).expect("record");
    assert_eq!(record.expect("held").files.len(), 1);
}

#[test]
fn a_delete_by_one_owner_keeps_the_files_the_other_owner_needs() {
    let world = world();
    world.as_user('1');
    world.finish(1);
    world.as_user('2');
    world.finish(1);
    world.ask(Request::Delete, 1);
    assert_eq!(world.state(1), None);
    assert!(world.file(1).exists());
    world.as_user('1');
    assert_eq!(world.state(1), Some(State::Done));
    world.ask(Request::Delete, 1);
    assert!(!world.file(1).exists());
}

#[test]
fn a_second_owner_that_queues_a_done_chapter_does_not_remove_the_files_of_the_first() {
    let world = world();
    world.as_user('1');
    world.finish(1);
    world.as_user('2');
    world.ask(Request::Download, 1);
    world.ask(Request::Delete, 1);
    assert!(world.file(1).exists());
    world.as_user('1');
    assert_eq!(world.state(1), Some(State::Done));
}

#[test]
fn the_files_of_two_records_are_listed_per_record() {
    let world = world();
    world.as_user('1');
    world.finish(1);
    world.as_user('2');
    world.ask(Request::Download, 1);
    let own = world.downloads.record(&chapter(1)).expect("record");
    assert!(own.expect("held").files.is_empty());
}

#[test]
fn the_cover_stays_pinned_while_another_owner_has_a_download_of_the_book() {
    let world = world();
    world.as_user('1');
    world.ask(Request::Download, 1);
    world.as_user('2');
    world.ask(Request::Download, 2);
    assert_eq!(world.pins.held().len(), 2);
    world.ask(Request::Delete, 2);
    let held = world.pins.held();
    assert_eq!(
        held,
        vec![(AKIRA.to_owned(), format!("download:{}", user('1')))]
    );
    world.as_user('1');
    world.ask(Request::Delete, 1);
    assert!(world.pins.held().is_empty());
}

#[test]
fn the_reconcile_pins_for_each_owner_and_lets_the_shared_key_of_before_go() {
    let world = world();
    world.as_user('1');
    world.ask(Request::Download, 1);
    world.as_user('2');
    world.ask(Request::Download, 2);
    let legacy = gatuno_content::CoverKeeper::pin(&*world.pins, &book(AKIRA), "download");
    legacy.expect("pin");
    world.downloads.reconcile().expect("reconcile");
    let mut keys: Vec<_> = world.pins.held().into_iter().map(|each| each.1).collect();
    keys.sort();
    let mut wanted = vec![
        format!("download:{}", user('1')),
        format!("download:{}", user('2')),
    ];
    wanted.sort();
    assert_eq!(keys, wanted);
}

/// The migration set as it was before two owners could hold a chapter: versions 1 to 3.
const BEFORE_SHARING: &[Migration] = MIGRATIONS.split_at(3).0;

fn sets(downloads: &'static [Migration]) -> [MigrationSet; 2] {
    [
        Content::set(),
        MigrationSet::new("gatuno-downloads", Tier::Domain, downloads)
            .after_sets(&["gatuno-content"]),
    ]
}

/// A store of the version before, with a done chapter of user 1 and its one file, migrated.
fn migrated(path: &Path) -> Arc<Database> {
    {
        let old = Database::open(path, &sets(BEFORE_SHARING)).expect("old store");
        let connection = old.connection();
        connection
            .execute(
                "INSERT INTO downloads_chapters (chapter_id, book_id, state, owner, \
                 files_finished, files_planned) VALUES (?1, ?2, 'done', ?3, 1, 1)",
                [chapter(1).as_str(), AKIRA, user('1').as_str()],
            )
            .expect("row");
        connection
            .execute(
                "INSERT INTO downloads_files (chapter_id, position, name, length) \
                 VALUES (?1, 0, '1.png', 3)",
                [chapter(1).as_str()],
            )
            .expect("file");
    }
    Arc::new(Database::open(path, &sets(MIGRATIONS)).expect("migrated"))
}

fn records_of(database: &Arc<Database>, tail: char) -> StoredRecords {
    let users = Users::guest();
    users.sign_in(&user(tail));
    StoredRecords::new(Arc::clone(database), users)
}

#[test]
fn rows_and_files_from_before_sharing_survive() {
    let directory = tempfile::tempdir().expect("directory");
    let database = migrated(directory.path());
    let kept = records_of(&database, '1')
        .get(&chapter(1))
        .expect("get")
        .expect("row survived");
    assert_eq!(kept.state, State::Done);
    assert_eq!(kept.files.len(), 1);
}

#[test]
fn a_second_owner_can_hold_a_chapter_of_a_migrated_store_without_touching_the_first() {
    let directory = tempfile::tempdir().expect("directory");
    let database = migrated(directory.path());
    let other = records_of(&database, '2');
    other
        .save(&Record {
            owner: Owner::User(user('2')),
            ..Record::queued(chapter(1), book(AKIRA))
        })
        .expect("a second owner holds it too");
    assert_eq!(other.everyone().expect("everyone").len(), 2);
    let first = records_of(&database, '1');
    let kept = first.get(&chapter(1)).expect("get").expect("held");
    assert_eq!(kept.files.len(), 1);
    other.remove(&chapter(1)).expect("remove");
    assert_eq!(
        first
            .get(&chapter(1))
            .expect("get")
            .expect("held")
            .files
            .len(),
        1
    );
}

/// The records of the store, except that [`Records::everyone`] fails once told to.
#[derive(Debug)]
struct Unreadable {
    inner: StoredRecords,
    broken: Arc<AtomicBool>,
}

impl Records for Unreadable {
    fn keep(
        &self,
        key: (&Owner, &gatuno_core::ChapterId),
        snapshot: &Snapshot,
    ) -> Result<(), StoreFailure> {
        self.inner.keep(key, snapshot)
    }

    fn kept(
        &self,
        owner: &Owner,
        chapter: &gatuno_core::ChapterId,
    ) -> Result<Option<Snapshot>, StoreFailure> {
        self.inner.kept(owner, chapter)
    }

    fn owner(&self) -> Owner {
        self.inner.owner()
    }

    fn everyone(&self) -> Result<Vec<Record>, StoreFailure> {
        let all = self.inner.everyone()?;
        let broken = self.broken.load(Ordering::SeqCst);
        broken.then_some(StoreFailure).map_or(Ok(all), Err)
    }

    fn has_book(&self, owner: &Owner, book: &gatuno_core::BookId) -> Result<bool, StoreFailure> {
        self.inner.has_book(owner, book)
    }

    fn done_from(&self, place: Place, most: u32) -> Result<Vec<(Place, Record)>, StoreFailure> {
        self.inner.done_from(place, most)
    }

    fn get_of(
        &self,
        owner: &Owner,
        chapter: &gatuno_core::ChapterId,
    ) -> Result<Option<Record>, StoreFailure> {
        self.inner.get_of(owner, chapter)
    }

    fn of_book(&self, book: &gatuno_core::BookId) -> Result<Vec<Record>, StoreFailure> {
        self.inner.of_book(book)
    }

    fn all(&self) -> Result<Vec<Record>, StoreFailure> {
        self.inner.all()
    }

    fn waiting(&self) -> Result<Vec<Record>, StoreFailure> {
        self.inner.waiting()
    }

    fn save(&self, record: &Record) -> Result<(), StoreFailure> {
        self.inner.save(record)
    }

    fn remove_of(
        &self,
        owner: &Owner,
        chapter: &gatuno_core::ChapterId,
    ) -> Result<(), StoreFailure> {
        self.inner.remove_of(owner, chapter)
    }
}

#[test]
fn a_store_that_cannot_say_who_holds_a_chapter_keeps_its_files() {
    let library = Library::new(2);
    library.shelve(&book(AKIRA), &[chapter(1)]);
    let directory = tempfile::tempdir().expect("directory");
    let users = Users::guest();
    users.sign_in(&user('1'));
    let broken = Arc::new(AtomicBool::new(false));
    let downloads = Downloads::new(Ports {
        records: Arc::new(Unreadable {
            inner: StoredRecords::new(store(), users),
            broken: Arc::clone(&broken),
        }),
        catalog: library,
        files: Arc::new(DiskFiles::new(directory.path().to_path_buf())),
        covers: Arc::new(Pins::default()),
    });
    let selection = Selection::Chapters(vec![chapter(1)]);
    run(downloads.apply(Request::Download, &selection)).expect("queued");
    let file = directory.path().join(chapter(1).as_str()).join("1.png");
    common::write_file(&file, 3);
    broken.store(true, Ordering::SeqCst);
    run(downloads.apply(Request::Delete, &selection)).expect("deleted");
    assert_eq!(downloads.state(&chapter(1)).expect("state"), None);
    assert!(file.exists(), "a guess must not delete files");
}

fn insert_old(database: &Database, seq: u32, number: u32) {
    database
        .connection()
        .execute(
            "INSERT INTO downloads_chapters (seq, chapter_id, book_id, state, owner) \
             VALUES (?1, ?2, ?3, 'queued', 'guest')",
            (seq, chapter(number).as_str(), AKIRA),
        )
        .expect("row");
}

fn names_in(database: &Database, kind: &str) -> Vec<String> {
    let connection = database.connection();
    let mut statement = connection
        .prepare("SELECT name FROM sqlite_master WHERE type = ?1 AND name LIKE 'downloads_%'")
        .expect("prepare");
    let rows = statement
        .query_map([kind], |row| row.get::<_, String>(0))
        .expect("query");
    let mut found: Vec<String> = rows.map(|row| row.expect("name")).collect();
    drop(statement);
    drop(connection);
    found.sort();
    found
}

fn seqs_of(database: &Database) -> Vec<u32> {
    let connection = database.connection();
    let mut statement = connection
        .prepare("SELECT seq FROM downloads_chapters ORDER BY seq")
        .expect("prepare");
    let seqs = statement
        .query_map([], |row| row.get(0))
        .expect("query")
        .map(|row| row.expect("seq"))
        .collect();
    drop(statement);
    drop(connection);
    seqs
}

#[test]
fn migration_four_keeps_the_seq_of_each_row_and_both_indexes() {
    let directory = tempfile::tempdir().expect("directory");
    {
        let old = Database::open(directory.path(), &sets(BEFORE_SHARING)).expect("old store");
        insert_old(&old, 7, 1);
        insert_old(&old, 9, 2);
    }
    let database = Database::open(directory.path(), &sets(MIGRATIONS)).expect("migrated");
    let seqs = seqs_of(&database);
    assert_eq!(seqs, vec![7, 9]);
    let indexes = names_in(&database, "index");
    assert!(
        indexes.contains(&"downloads_chapters_book".to_owned()),
        "{indexes:?}"
    );
    assert!(
        indexes.contains(&"downloads_chapters_owner".to_owned()),
        "{indexes:?}"
    );
}

/// The migration set as it was before the automatic download: versions 1 and 2.
const BEFORE_AUTO: &[Migration] = MIGRATIONS.split_at(2).0;

#[test]
fn migration_three_adds_the_ledger_to_a_store_of_version_two_with_rows() {
    let directory = tempfile::tempdir().expect("directory");
    {
        let old = Database::open(directory.path(), &sets(BEFORE_AUTO)).expect("old store");
        insert_old(&old, 1, 1);
    }
    let users = Users::guest();
    let three = Database::open(directory.path(), &sets(BEFORE_SHARING)).expect("v3");
    let ledger = StoredLedger::new(Arc::new(three), users.clone());
    ledger.turn_on(&book(AKIRA)).expect("on");
    assert_eq!(ledger.tracked().expect("tracked").len(), 1);
    drop(ledger);
    let database = Arc::new(Database::open(directory.path(), &sets(MIGRATIONS)).expect("v4"));
    let kept = StoredRecords::new(Arc::clone(&database), users.clone());
    assert_eq!(kept.all().expect("records").len(), 1);
    let ledger = StoredLedger::new(database, users);
    assert_eq!(ledger.tracked().expect("tracked").len(), 1);
}

/// A name another owner planned and never finished keeps nothing: with the download that had
/// finished it deleted, its bytes would be on the disk and counted by nobody (#983).
#[test]
fn a_delete_frees_a_file_another_owner_only_planned() {
    let world = world();
    world.as_user('1');
    world.ask(Request::Download, 1);
    let planned = world.downloads.plan(&chapter(1), vec![name("1.png")]);
    planned.expect("plan");
    world.as_user('2');
    world.finish(1);
    world.ask(Request::Delete, 1);
    assert!(!world.file(1).exists());
}
