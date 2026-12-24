//! The compile options of the bundled SQLite (#666): the ones `LIBSQLITE3_FLAGS` in
//! `.cargo/config.toml` takes off stay off, so a build that loses the file fails here and not
//! only in the size of the library.

use gatuno_store::rusqlite::Connection;

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;

const OFF: &[&str] = &[
    "ENABLE_FTS3",
    "ENABLE_FTS3_PARENTHESIS",
    "ENABLE_FTS5",
    "ENABLE_RTREE",
    "ENABLE_DBSTAT_VTAB",
    "SOUNDEX",
];

fn options() -> Outcome<Vec<String>> {
    let connection = Connection::open_in_memory()?;
    let mut statement = connection.prepare("PRAGMA compile_options")?;
    let rows = statement.query_map([], |row| row.get::<_, String>(0))?;
    Ok(rows.collect::<Result<Vec<_>, _>>()?)
}

fn still_compiled_in() -> Outcome<Vec<&'static str>> {
    let compiled = options()?;
    Ok(OFF
        .iter()
        .copied()
        .filter(|name| compiled.iter().any(|option| option == name))
        .collect())
}

fn fts5_table_is_refused() -> Outcome<bool> {
    let connection = Connection::open_in_memory()?;
    Ok(connection
        .execute_batch("CREATE VIRTUAL TABLE notes USING fts5(body)")
        .is_err())
}

fn relied_on_options() -> Outcome<(bool, bool)> {
    let compiled = options()?;
    let has = |name: &str| compiled.iter().any(|option| option == name);
    Ok((has("ENABLE_COLUMN_METADATA"), has("THREADSAFE=1")))
}

#[test]
fn the_options_no_store_uses_are_not_compiled_in() {
    let found = still_compiled_in().expect("compile options");
    assert!(found.is_empty(), "still compiled in: {found:?}");
}

#[test]
fn full_text_search_is_not_available() {
    assert!(fts5_table_is_refused().expect("connection"));
}

#[test]
fn the_options_the_store_relies_on_are_still_compiled_in() {
    assert_eq!(relied_on_options().expect("compile options"), (true, true));
}
