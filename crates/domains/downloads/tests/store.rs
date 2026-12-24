//! The tables of the crate: its migration set against the crate table, and the records in the
//! store.

#![cfg(test)]

pub mod common;

use std::path::Path;

use gatuno_content::Content;
use gatuno_core::ChapterId;
use gatuno_downloads::{
    ByteCount, Downloads, Failure, FileRecord, Queued, Record, Records, State, StoredRecords,
    Waiting,
};
use gatuno_store::Migrations;
use gatuno_testkit::check_sets_against_table;

use common::{AKIRA, book, chapter, name, store};

#[test]
fn the_set_matches_the_crate_table() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    let violations =
        check_sets_against_table(&root, &[Content::set(), Downloads::set()]).expect("table");
    assert!(violations.is_empty(), "{violations:?}");
}

fn record(target: ChapterId, state: State) -> Record {
    Record {
        state,
        ..Record::queued(target, book(AKIRA))
    }
}

#[test]
fn every_state_is_stored_and_read_back() {
    let records = StoredRecords::new(store(), common::Users::guest());
    let states = [
        State::QUEUED,
        State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)),
        State::Queued(Queued::Waiting(Waiting::Connection)),
        State::Running(gatuno_downloads::Progress::new(2, 5)),
        State::Paused,
        State::Failed(Failure::SignInAgain),
        State::Failed(Failure::StorageFull),
        State::Failed(Failure::NotFound),
        State::Failed(Failure::TimedOut),
        State::Failed(Failure::Server),
        State::Failed(Failure::Unknown),
        State::Done,
    ];
    for (number, state) in (1_u32..).zip(states) {
        let saved = record(chapter(number), state);
        records.save(&saved).expect("save");
        assert_eq!(records.get(&chapter(number)).expect("get"), Some(saved));
    }
}

#[test]
fn the_files_of_a_record_keep_their_order_names_and_lengths() {
    let records = StoredRecords::new(store(), common::Users::guest());
    let mut saved = record(chapter(1), State::Paused);
    saved.files = vec![
        FileRecord {
            name: name("pages/0002.webp"),
            length: Some(ByteCount::new(20)),
        },
        FileRecord {
            name: name("pages/0001.webp"),
            length: None,
        },
    ];
    records.save(&saved).expect("save");
    assert_eq!(records.get(&chapter(1)).expect("get"), Some(saved.clone()));
    saved.files.truncate(1);
    records.save(&saved).expect("save again");
    assert_eq!(records.get(&chapter(1)).expect("get"), Some(saved));
}

#[test]
fn writing_a_record_again_keeps_its_place_in_the_queue() {
    let records = StoredRecords::new(store(), common::Users::guest());
    for number in 1..=3 {
        records
            .save(&record(chapter(number), State::QUEUED))
            .expect("save");
    }
    records
        .save(&record(chapter(1), State::Paused))
        .expect("save");
    let order: Vec<_> = records
        .all()
        .expect("all")
        .into_iter()
        .map(|each| each.chapter)
        .collect();
    assert_eq!(order, vec![chapter(1), chapter(2), chapter(3)]);
}

#[test]
fn removing_a_record_removes_its_files() {
    let database = store();
    let records = StoredRecords::new(std::sync::Arc::clone(&database), common::Users::guest());
    let mut saved = record(chapter(1), State::Paused);
    saved.files = vec![FileRecord {
        name: name("a.pdf"),
        length: None,
    }];
    records.save(&saved).expect("save");
    records.remove(&chapter(1)).expect("remove");
    records.remove(&chapter(1)).expect("remove again");
    let count: i64 = database
        .connection()
        .query_row("SELECT COUNT(*) FROM downloads_files", [], |row| row.get(0))
        .expect("count");
    assert_eq!(count, 0);
}

#[test]
fn the_tables_are_named_for_the_crate() {
    let names = table_names(&store());
    assert!(names.contains(&"downloads_chapters".to_owned()));
    assert!(names.contains(&"downloads_files".to_owned()));
}

fn table_names(database: &gatuno_store::Database) -> Vec<String> {
    let sql = "SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'downloads_%'";
    let connection = database.connection();
    let mut statement = connection.prepare(sql).expect("prepare");
    let names = statement
        .query_map([], |row| row.get(0))
        .expect("query")
        .collect::<Result<_, _>>();
    drop(statement);
    drop(connection);
    names.expect("rows")
}
