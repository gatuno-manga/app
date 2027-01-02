//! Version 6 of the tables (#946): a store of version 5 with a download in every state is kept
//! row by row, file by file and in its order, and takes the new reason.

#![cfg(test)]

pub mod common;

use std::path::Path;
use std::sync::Arc;

use gatuno_content::Content;
use gatuno_downloads::adapters::MIGRATIONS;
use gatuno_downloads::{
    ByteCount, Failure, FileRecord, Owner, Progress, Queued, Record, Records, State, StoredRecords,
    Waiting,
};
use gatuno_store::rusqlite::{self, Connection};
use gatuno_store::{Database, Migration, MigrationSet, Migrations, Tier};

use common::{AKIRA, BERSERK, Users, book, chapter, name};

/// The migration set as it was before the reason "no access": versions 1 to 5.
const BEFORE: &[Migration] = MIGRATIONS.split_at(5).0;

/// With that reason, and no more.
const AFTER: &[Migration] = MIGRATIONS.split_at(6).0;

/// The order of the queue, which is not the order of the ids.
const QUEUE: [u32; 12] = [7, 3, 11, 1, 9, 5, 12, 2, 10, 4, 8, 6];

const STATES: [State; 12] = [
    State::QUEUED,
    State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)),
    State::Queued(Queued::Waiting(Waiting::Connection)),
    State::Running(Progress::EMPTY),
    State::Paused,
    State::Failed(Failure::SignInAgain),
    State::Failed(Failure::StorageFull),
    State::Failed(Failure::NotFound),
    State::Failed(Failure::TimedOut),
    State::Failed(Failure::Server),
    State::Failed(Failure::Unknown),
    State::Done,
];

fn open(path: &Path, downloads: &'static [Migration]) -> Arc<Database> {
    let sets = [
        Content::set(),
        MigrationSet::new("gatuno-downloads", Tier::Domain, downloads)
            .after_sets(&["gatuno-content"]),
    ];
    Arc::new(Database::open(path, &sets).expect("opened"))
}

fn records_of(database: &Arc<Database>) -> StoredRecords {
    StoredRecords::new(Arc::clone(database), Users::guest())
}

/// The columns of a state, as version 5 spells them.
const fn columns(state: State) -> (&'static str, Option<&'static str>, Option<&'static str>) {
    match state {
        State::Queued(Queued::Ready) => ("queued", None, None),
        State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)) => {
            ("queued", Some("unmetered_network"), None)
        }
        State::Queued(Queued::Waiting(Waiting::Connection)) => ("queued", Some("connection"), None),
        State::Running(_) => ("running", None, None),
        State::Paused => ("paused", None, None),
        State::Failed(why) => ("failed", None, Some(reason(why))),
        State::Done => ("done", None, None),
    }
}

const fn reason(why: Failure) -> &'static str {
    match why {
        Failure::SignInAgain => "sign_in_again",
        Failure::StorageFull => "storage_full",
        Failure::NotFound => "not_found",
        Failure::NoAccess => "no_access",
        Failure::TimedOut => "timed_out",
        Failure::Server => "server",
        Failure::Unknown => "unknown",
    }
}

/// Writes a record as version 5 did: the crate of today writes columns that one does not have.
fn save_old(database: &Database, record: &Record) -> rusqlite::Result<()> {
    let (state, waiting, failure) = columns(record.state);
    let progress = record.state.progress();
    let connection = database.connection();
    connection.execute(
        "INSERT INTO downloads_chapters (chapter_id, book_id, owner, state, waiting, failure, \
         files_finished, files_planned) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        (
            record.chapter.as_str(),
            record.book.as_str(),
            record.owner.as_text(),
            state,
            waiting,
            failure,
            progress.finished(),
            progress.planned(),
        ),
    )?;
    let written = save_files(&connection, record);
    drop(connection);
    written
}

/// The files of the record just written.
fn save_files(connection: &Connection, record: &Record) -> rusqlite::Result<()> {
    let row = connection.last_insert_rowid();
    let sql = "INSERT INTO downloads_files (record_seq, position, name, length) \
               VALUES (?1, ?2, ?3, ?4)";
    (0_u32..)
        .zip(&record.files)
        .try_for_each(|(position, file)| {
            let length = file.length.map(|each| i64::try_from(each.get()));
            let length = length.transpose().expect("length");
            let values = (row, position, file.name.as_str(), length);
            connection.execute(sql, values).map(drop)
        })
}

/// A download with one file complete and one not.
fn record(number: u32, state: State) -> Record {
    let file = |position: u32, length: Option<u64>| FileRecord {
        name: name(&format!("pages/{position:04}.webp")),
        length: length.map(ByteCount::new),
    };
    Record {
        state,
        files: vec![file(1, Some(u64::from(number))), file(2, None)],
        ..Record::queued(chapter(number), book(AKIRA))
    }
}

/// One download in every state, the running one in the middle of its files, and another owner
/// with a chapter of the first.
fn downloads() -> Vec<Record> {
    let running = |state| match state {
        State::Running(_) => State::Running(Progress::new(1, 2)),
        other => other,
    };
    let mut all: Vec<Record> = QUEUE
        .into_iter()
        .zip(STATES)
        .map(|(number, state)| record(number, running(state)))
        .collect();
    all.push(Record {
        owner: Owner::User(common::user('1')),
        book: book(BERSERK),
        ..record(7, State::Failed(Failure::Server))
    });
    all
}

/// The tables and the indexes of the crate, each with the statement that makes it: the columns,
/// the checks, the keys and `AUTOINCREMENT` are all in it.
fn schema_of(database: &Database) -> Vec<(String, String)> {
    let connection = database.connection();
    let mut statement = connection
        .prepare(
            "SELECT name, sql FROM sqlite_master WHERE name LIKE 'downloads_%' AND sql NOT NULL \
             ORDER BY name",
        )
        .expect("prepare");
    let rows = statement.query_map([], |row| Ok((row.get(0)?, row.get(1)?)));
    let schema = rows.expect("query").map(|row| row.expect("row")).collect();
    drop(statement);
    drop(connection);
    schema
}

/// A store of version 5 with these downloads.
fn old_store(path: &Path, saved: &[Record]) -> Arc<Database> {
    let old = open(path, BEFORE);
    let written = saved.iter().try_for_each(|each| save_old(&old, each));
    written.expect("rows");
    old
}

#[test]
fn only_the_reason_is_new_in_the_tables() {
    let directory = tempfile::tempdir().expect("directory");
    let schema = schema_of(&old_store(directory.path(), &downloads()));
    let migrated = open(directory.path(), AFTER);
    let without_the_reason: Vec<_> = schema_of(&migrated)
        .into_iter()
        .map(|(name, sql)| (name, sql.replace("'no_access', ", "")))
        .collect();
    assert_eq!(without_the_reason, schema);
}

/// Every version from `steps` on, one start of the app for each, ends in what version 5 held.
fn arrives_whole(steps: &[&'static [Migration]]) {
    let directory = tempfile::tempdir().expect("directory");
    let saved = downloads();
    drop(old_store(directory.path(), &saved));
    let (last, before) = steps.split_last().expect("a step");
    for step in before {
        drop(open(directory.path(), step));
    }
    let records = records_of(&open(directory.path(), last));
    assert_eq!(records.everyone().expect("everyone"), saved);
    let guest = records.by_book(&Owner::Guest).expect("books");
    let sizes: Vec<u64> = guest.iter().map(|each| each.size.get()).collect();
    assert_eq!(sizes, [78], "version 7 has the sum of the files, 1 to 12");
    let other = records.by_book(&Owner::User(common::user('1')));
    assert_eq!(other.expect("books").first().expect("one").size.get(), 7);
}

#[test]
fn every_download_keeps_its_state_its_files_and_its_place_through_both_versions() {
    arrives_whole(&[MIGRATIONS]);
    arrives_whole(&[AFTER, MIGRATIONS]);
}

#[test]
fn a_kept_download_takes_the_new_reason_and_still_removes_its_files() {
    let directory = tempfile::tempdir().expect("directory");
    let refused = record(1, State::Failed(Failure::NoAccess));
    {
        let old = old_store(directory.path(), &[record(1, State::QUEUED)]);
        let unknown = record(2, State::Failed(Failure::NoAccess));
        save_old(&old, &unknown).expect_err("version 5 does not know the reason");
    }
    let database = open(directory.path(), MIGRATIONS);
    let records = records_of(&database);
    records.save(&refused).expect("save");
    assert_eq!(records.get(&chapter(1)).expect("get"), Some(refused));
    records.remove(&chapter(1)).expect("remove");
    let connection = database.connection();
    let left: u32 = connection
        .query_row("SELECT COUNT(*) FROM downloads_files", [], |row| row.get(0))
        .expect("count");
    drop(connection);
    assert_eq!(left, 0, "the files hang off the new table");
}
