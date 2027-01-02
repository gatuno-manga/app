//! The read-through helper on the in-memory store with scripted fetches (#374).

#![cfg(test)]

use std::cell::Cell;
use std::future::{Future, ready};

use gatuno_core::{Ask, ErrorCode, ServerPresence};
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

/// What is known of the server, and what its check finds.
#[derive(Debug, Clone, Copy)]
struct Server {
    known: Presence,
    found: Presence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Presence {
    Here,
    Away,
}

/// Nothing is known against the server, and it is there.
const HERE: Server = Server {
    known: Presence::Here,
    found: Presence::Here,
};
/// Nothing is known against the server yet, and its check finds it away.
const LOST: Server = Server {
    known: Presence::Here,
    found: Presence::Away,
};
/// The server is known to be away.
const AWAY: Server = Server {
    known: Presence::Away,
    found: Presence::Away,
};

impl ServerPresence for Server {
    fn is_away(&self) -> bool {
        self.known == Presence::Away
    }

    fn confirm_away(&self) -> impl Future<Output = bool> + Send {
        ready(self.found == Presence::Away)
    }
}

/// Runs the helper with a fetch that answers `fetched`, counting the cache writes.
fn run(store: &Database, fetched: Result<&str, ErrorCode>, writes: &Cell<u32>) -> Outcome<Answer> {
    let fetched = fetched.map(str::to_owned);
    let write = |value: &String| {
        writes.set(writes.get().saturating_add(1));
        save(store, value)
    };
    let caching = (|| cached(store), write);
    let source = (&HERE, Ask::Saved);
    Ok(block_on(read_through(
        source,
        || async { fetched },
        caching,
    ))?)
}

/// Runs a read of `store` that asks `server` as far as `ask` says. Also how often it fetched.
fn asked(
    store: &Database,
    (server, ask): (Server, Ask),
    outcome: Result<&str, ErrorCode>,
) -> (Answer, u32) {
    let (outcome, fetches) = (outcome.map(str::to_owned), Cell::new(0_u32));
    let fetch = || {
        fetches.set(fetches.get().saturating_add(1));
        ready(outcome)
    };
    let caching = (|| cached(store), |value: &String| save(store, value));
    let answer = block_on(read_through((&server, ask), fetch, caching)).expect("runtime");
    (answer, fetches.get())
}

/// The cached value `old`.
fn old() -> Read<String> {
    Read {
        value: "old".to_owned(),
        source: Source::Cache,
        cache: CacheWrite::Done,
    }
}

const TIMED_OUT: Result<&str, ErrorCode> = Err(ErrorCode::Transient);

#[test]
fn a_timeout_is_answered_from_the_cache_whatever_is_known_of_the_server() {
    let store = store().unwrap();
    save(&store, "old").unwrap();
    for server in [HERE, LOST, AWAY] {
        let answer = asked(&store, (server, Ask::Server), TIMED_OUT);
        assert_eq!(answer, (Ok(old()), 1), "{server:?}");
    }
}

#[test]
fn a_timeout_with_nothing_cached_is_offline_only_when_the_server_is_away() {
    let store = store().unwrap();
    for ask in [Ask::Saved, Ask::Server, Ask::ServerOnly] {
        let failed = Err(ReadError::Failed(ErrorCode::Transient));
        assert_eq!(asked(&store, (HERE, ask), TIMED_OUT), (failed, 1));
        let gone = [LOST, AWAY].map(|server| asked(&store, (server, ask), TIMED_OUT));
        let offline = (Err(ReadError::Offline), 1);
        assert_eq!(gone, [offline.clone(), offline]);
    }
}

#[test]
fn known_away_the_cache_answers_with_no_request_unless_the_server_is_asked_for() {
    let store = store().unwrap();
    let back = Ok("fresh");
    // Nothing is saved: the server may be back, so it is asked.
    let (first, fetches) = asked(&store, (AWAY, Ask::Saved), back);
    assert_eq!((first.unwrap().source, fetches), (Source::Network, 1));
    save(&store, "old").unwrap();
    assert_eq!(asked(&store, (AWAY, Ask::Saved), back), (Ok(old()), 0));
    let (asked_for, fetches) = asked(&store, (AWAY, Ask::Server), back);
    assert_eq!((asked_for.unwrap().source, fetches), (Source::Network, 1));
}

#[test]
fn a_read_that_wants_the_server_only_never_answers_from_the_cache() {
    let store = store().unwrap();
    save(&store, "old").unwrap();
    let only = |server| (server, Ask::ServerOnly);
    let timed_out = Err(ReadError::Failed(ErrorCode::Transient));
    assert_eq!(asked(&store, only(HERE), TIMED_OUT), (timed_out, 1));
    let offline = Err(ReadError::Offline);
    assert_eq!(asked(&store, only(AWAY), TIMED_OUT), (offline, 1));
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
        ErrorCode::NoAccess,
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
        (&HERE, Ask::Saved),
        || async { Ok::<_, ErrorCode>("fresh".to_owned()) },
        (
            || cached(&store),
            |value: &String| failing_write(&store, value),
        ),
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
        (&HERE, Ask::Saved),
        || async { Err::<String, _>(ErrorCode::Offline) },
        (|| Err(StoreError::CyclicDependency), |_: &String| Ok(())),
    ))
    .unwrap();
    assert_eq!(answer, Err(ReadError::Offline));
}
