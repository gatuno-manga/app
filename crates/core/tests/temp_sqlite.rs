//! Sample: a throwaway SQLite database that disappears with the fixture.

use std::path::PathBuf;

use gatuno_testkit::TempSqlite;
use rusqlite::Connection;

type Failure = Box<dyn std::error::Error>;

fn store_and_read_a_title(database: &TempSqlite) -> Result<String, Failure> {
    let connection = Connection::open(database.path())?;
    connection.execute("CREATE TABLE book (title TEXT NOT NULL)", ())?;
    connection.execute("INSERT INTO book (title) VALUES ('Gatuno')", ())?;
    Ok(connection.query_row("SELECT title FROM book", (), |row| row.get(0))?)
}

fn drop_the_fixture() -> Result<PathBuf, Failure> {
    let database = TempSqlite::new()?;
    let dir = database.dir().to_path_buf();
    drop(database);
    Ok(dir)
}

#[test]
fn database_is_writable_while_the_fixture_lives() {
    let database = TempSqlite::new().expect("fixture");
    assert!(database.path().exists());

    let title = store_and_read_a_title(&database).expect("sqlite round trip");

    assert_eq!(title, "Gatuno");
}

#[test]
fn directory_is_removed_on_drop() {
    let dir = drop_the_fixture().expect("fixture");

    assert!(!dir.exists());
}
