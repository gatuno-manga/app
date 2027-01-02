//! Benchmarks of the read-through helper on the in-memory store (#648).
//!
//! The fetch is ready at once, so the time is the helper, the cache statement and one
//! `block_on`. The store is in memory: no file is written, so this is not the cost of a
//! commit on a device. Run them with `just rust-bench`; `just rust-bench-check` runs each
//! once, as a test.

use divan::Bencher;
use gatuno_core::{Ask, ErrorCode, ServerPresence};
use gatuno_store::fixture;
use gatuno_store::rusqlite::{self, OptionalExtension};
use gatuno_store::{Database, Read, ReadError, read_through};
use gatuno_testkit::bench::{counted, verdict};
use gatuno_testkit::{TestkitError, in_memory_store, runtime};
use tokio::runtime::Runtime;

/// The size of a cached answer: a page of a book list is a few KiB of JSON.
const BODY_BYTES: usize = 4096;

type Answer = Result<Read<String>, ReadError<ErrorCode>>;

fn main() -> Result<(), TestkitError> {
    divan::main();
    verdict()
}

/// A server nothing is known against, so every read asks it.
struct Reachable;

impl ServerPresence for Reachable {
    fn is_away(&self) -> bool {
        false
    }

    fn confirm_away(&self) -> impl Future<Output = bool> + Send {
        std::future::ready(false)
    }
}

struct Rig {
    runtime: Runtime,
    store: Database,
    body: String,
}

impl Rig {
    fn new() -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self {
            runtime: runtime()?,
            store: in_memory_store(&fixture::current())?,
            body: "x".repeat(BODY_BYTES),
        })
    }

    fn cached(&self) -> rusqlite::Result<Option<String>> {
        self.store
            .connection()
            .query_row("SELECT body FROM notes WHERE id = 1", [], |row| row.get(0))
            .optional()
    }

    fn save(&self, body: &str) -> rusqlite::Result<()> {
        self.store
            .connection()
            .execute(
                "INSERT OR REPLACE INTO notes (id, body) VALUES (1, ?1)",
                [body],
            )
            .map(drop)
    }

    /// One read whose fetch answers `fetched`. A statement of the cache that fails is counted
    /// as a failure of the benchmark, with its own error; the helper is told nothing is cached.
    fn read(&self, fetched: Result<String, ErrorCode>) -> Answer {
        self.runtime.block_on(read_through(
            (&Reachable, Ask::Saved),
            |_| std::future::ready(fetched),
            (
                || Ok(counted(self.cached()).flatten()),
                |value: &String| counted(self.save(value)).map_or(Ok(()), Ok),
            ),
        ))
    }
}

/// Online: the fetched value is written to the cache and returned.
#[divan::bench]
fn online_fetch_and_cache_write(bencher: Bencher<'_, '_>) {
    let Some(rig) = counted(Rig::new()) else {
        return;
    };
    bencher
        .with_inputs(|| rig.body.clone())
        .bench_local_values(|body| counted(rig.read(Ok(body))));
}

/// Offline: the fetch fails as offline and the cached value is returned.
#[divan::bench]
fn offline_answer_from_the_cache(bencher: Bencher<'_, '_>) {
    let Some(rig) = counted(Rig::new()) else {
        return;
    };
    if counted(rig.save(&rig.body)).is_none() {
        return;
    }
    bencher.bench_local(|| counted(rig.read(Err(ErrorCode::Offline))));
}

/// Offline with nothing cached: the typed offline error, which is this benchmark's success.
#[divan::bench]
fn offline_with_nothing_cached(bencher: Bencher<'_, '_>) {
    let Some(rig) = counted(Rig::new()) else {
        return;
    };
    bencher.bench_local(|| counted(expect_offline(rig.read(Err(ErrorCode::Offline)))));
}

fn expect_offline(answer: Answer) -> Result<(), Answer> {
    match answer {
        Err(ReadError::Offline) => Ok(()),
        other => Err(other),
    }
}
