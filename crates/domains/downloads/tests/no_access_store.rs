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
use gatuno_store::{Database, Migration, MigrationSet, Migrations, Tier};

use common::{AKIRA, BERSERK, Users, book, chapter, name};

/// The migration set as it was before the reason "no access": versions 1 to 5.
const BEFORE: &[Migration] = MIGRATIONS.split_at(5).0;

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

fn save_all(records: &StoredRecords, all: &[Record]) {
    for each in all {
        records.save(each).expect("save");
    }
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

#[test]
fn every_download_keeps_its_state_its_files_and_its_place_in_the_same_tables() {
    let directory = tempfile::tempdir().expect("directory");
    let saved = downloads();
    let schema = {
        let old = open(directory.path(), BEFORE);
        let records = records_of(&old);
        save_all(&records, &saved);
        schema_of(&old)
    };
    let migrated = open(directory.path(), MIGRATIONS);
    let kept = records_of(&migrated).everyone().expect("everyone");
    assert_eq!(kept, saved);
    let without_the_reason: Vec<_> = schema_of(&migrated)
        .into_iter()
        .map(|(name, sql)| (name, sql.replace("'no_access', ", "")))
        .collect();
    assert_eq!(without_the_reason, schema, "only the reason is new");
}

#[test]
fn a_kept_download_takes_the_new_reason_and_still_removes_its_files() {
    let directory = tempfile::tempdir().expect("directory");
    let refused = record(1, State::Failed(Failure::NoAccess));
    {
        let records = records_of(&open(directory.path(), BEFORE));
        records.save(&record(1, State::QUEUED)).expect("save");
        records
            .save(&refused)
            .expect_err("version 5 does not know the reason");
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
