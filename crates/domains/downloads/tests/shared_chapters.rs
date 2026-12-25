//! A chapter two owners both hold (#765, #766): each keeps its own record, the files on disk are
//! the chapter's and stay while any owner has a record, and the cover of a book stays pinned
//! while any owner has a download of it.

#![cfg(test)]

pub mod common;

use std::path::Path;
use std::sync::Arc;

use gatuno_content::Content;
use gatuno_downloads::adapters::MIGRATIONS;
use gatuno_downloads::{
    ByteCount, Downloads, Event, Finished, Owner, Record, Records, Request, Selection, State,
    StoredRecords,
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
