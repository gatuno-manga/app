//! The read-through helper on the in-memory store with scripted fetches (#374).

use std::cell::Cell;

use gatuno_core::ErrorCode;
use gatuno_store::fixture;
use gatuno_store::rusqlite::OptionalExtension;
use gatuno_store::{CacheWrite, Database, Read, ReadError, Source, StoreError, read_through};
use gatuno_testkit::{block_on, in_memory_store};

type Outcome<T> = Result<T, Box<dyn std::error::Error>>;
type Answer = Result<Read<String>, ReadError<ErrorCode>>;

fn store() -> Outcome<Database> {
    Ok(in_memory_store(&fixture::current())?)
}

fn cached(store: &Database) -> Result<Option<String>, StoreError> {
    store
        .connection()
        .query_row("SELECT body FROM notes WHERE id = 1", [], |row| row.get(0))
        .optional()
        .map_err(StoreError::VersionTableFailed)
}

fn save(store: &Database, body: &str) -> Result<(), StoreError> {
    store
        .connection()
        .execute(
            "INSERT OR REPLACE INTO notes (id, body) VALUES (1, ?1)",
            [body],
        )
        .map(|_| ())
        .map_err(StoreError::VersionTableFailed)
}

/// Runs the helper with a fetch that answers `fetched`, counting the cache writes.
fn run(store: &Database, fetched: Result<&str, ErrorCode>, writes: &Cell<u32>) -> Outcome<Answer> {
    let fetched = fetched.map(str::to_owned);
    let answer = block_on(read_through(
        || async { fetched },
        || cached(store),
        |value| {
            writes.set(writes.get().saturating_add(1));
            save(store, value)
        },
    ))?;
    Ok(answer)
}

#[test]
fn online_fetches_stores_and_returns() {
    let store = store().unwrap();
    let writes = Cell::new(0);
    let read = run(&store, Ok("fresh"), &writes).unwrap().unwrap();
    assert_eq!(read.value, "fresh");
    assert_eq!(read.source, Source::Network);
    assert_eq!(read.cache, CacheWrite::Done);
    assert_eq!(cached(&store).unwrap().as_deref(), Some("fresh"));
}

#[test]
fn offline_returns_the_cached_value_marked_as_cache() {
    let store = store().unwrap();
    save(&store, "old").unwrap();
    let writes = Cell::new(0);
    let read = run(&store, Err(ErrorCode::Offline), &writes)
        .unwrap()
        .unwrap();
    assert_eq!(read.value, "old");
    assert_eq!(read.source, Source::Cache);
    assert_eq!(writes.get(), 0);
}

#[test]
fn offline_with_nothing_cached_is_the_offline_error() {
    let store = store().unwrap();
    let writes = Cell::new(0);
    let answer = run(&store, Err(ErrorCode::Offline), &writes).unwrap();
    assert_eq!(answer, Err(ReadError::Offline));
    assert_eq!(writes.get(), 0);
    assert_eq!(cached(&store).unwrap(), None);
}

#[test]
fn other_failures_are_returned_and_never_replaced_by_the_cache() {
    let store = store().unwrap();
    save(&store, "old").unwrap();
    let writes = Cell::new(0);
    for code in [
        ErrorCode::Validation,
        ErrorCode::Unauthorized,
        ErrorCode::ServerError,
    ] {
        let answer = run(&store, Err(code), &writes).unwrap();
        assert_eq!(answer, Err(ReadError::Failed(code)));
    }
    assert_eq!(writes.get(), 0);
    assert_eq!(cached(&store).unwrap().as_deref(), Some("old"));
}

fn failing_write(store: &Database, _value: &String) -> Result<(), StoreError> {
    store
        .connection()
        .execute("INSERT INTO missing_table VALUES (1)", [])
        .map(|_| ())
        .map_err(StoreError::VersionTableFailed)
}

#[test]
fn a_failing_cache_write_keeps_the_fresh_value() {
    let store = store().unwrap();
    let answer = block_on(read_through(
        || async { Ok::<_, ErrorCode>("fresh".to_owned()) },
        || cached(&store),
        |value| failing_write(&store, value),
    ))
    .unwrap();
    let read = answer.unwrap();
    assert_eq!(read.value, "fresh");
    assert_eq!(read.source, Source::Network);
    assert_eq!(read.cache, CacheWrite::Failed);
}

#[test]
fn a_failing_cache_read_while_offline_counts_as_nothing_cached() {
    let answer = block_on(read_through(
        || async { Err::<String, _>(ErrorCode::Offline) },
        || Err(StoreError::CyclicDependency),
        |_| Ok(()),
    ))
    .unwrap();
    assert_eq!(answer, Err(ReadError::Offline));
}
