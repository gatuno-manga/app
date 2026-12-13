//! The upgrade test: a store file written with the previous release's schema, with rows in it,
//! migrates to the current sets (#373).

use std::path::Path;

use gatuno_store::fixture::{self, MARKS, NOTES};
use gatuno_store::rusqlite::Connection;
use gatuno_store::{DATABASE_FILE, Database, snapshot};
use gatuno_testkit::TempSqlite;

const SNAPSHOT: &str = include_str!("../snapshots/previous-release.sql");

/// A store file as the previous release left it: its schema from the snapshot, with rows.
fn previous_release_store(dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    snapshot::restore(dir, SNAPSHOT)?;
    let old = Connection::open(dir.join(DATABASE_FILE))?;
    old.execute_batch(
        "INSERT INTO notes (id, body) VALUES (1, 'one'), (2, 'two'); \
         INSERT INTO marks (id, note_id) VALUES (1, 2);",
    )?;
    Ok(())
}

fn bodies(store: &Database) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let connection = store.connection();
    let mut statement = connection.prepare("SELECT body FROM notes ORDER BY id")?;
    let rows = statement.query_map([], |row| row.get(0))?;
    let collected = rows.collect::<Result<Vec<String>, _>>();
    drop(statement);
    drop(connection);
    Ok(collected?)
}

#[test]
fn the_committed_snapshot_is_what_the_released_sets_produce() {
    assert_eq!(snapshot::render(&fixture::released()).unwrap(), SNAPSHOT);
}

#[test]
fn rows_of_the_previous_release_survive_the_migration_to_the_current_sets() {
    let temp = TempSqlite::new().unwrap();
    let dir = temp.dir().join("store");
    previous_release_store(&dir).unwrap();

    let store = Database::open(&dir, &fixture::current()).unwrap();

    assert_eq!(store.version(NOTES).unwrap(), Some(2));
    assert_eq!(store.version(MARKS).unwrap(), Some(2));
    assert_eq!(bodies(&store).unwrap(), ["one", "two"]);
    let new_column: u32 = store
        .connection()
        .query_row("SELECT pinned FROM notes WHERE id = 1", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(new_column, 0);
}
