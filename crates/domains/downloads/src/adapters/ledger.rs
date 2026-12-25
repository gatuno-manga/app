//! The per-book values and the ledger of the chapters seen, in the store of the downloads.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};
use gatuno_store::Database;
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Row};

use crate::domain::{Baseline, Ledger, Owner, Recorded, Scopes, Since, StoreFailure, Tracked};

/// The ledger over the store, of the user `scopes` says the session has.
#[derive(Debug, Clone)]
pub struct StoredLedger {
    database: Arc<Database>,
    scopes: Arc<dyn Scopes>,
}

impl StoredLedger {
    /// The ledger in the store of `database`.
    #[must_use]
    pub const fn new(database: Arc<Database>, scopes: Arc<dyn Scopes>) -> Self {
        Self { database, scopes }
    }

    fn owner(&self) -> Owner {
        Owner::of(self.scopes.current().user_id())
    }

    /// Runs `work` on the connection, and maps a failure of the store.
    fn with<T>(
        &self,
        work: impl FnOnce(&mut Connection) -> rusqlite::Result<T>,
    ) -> Result<T, StoreFailure> {
        let mut connection = self.database.connection();
        let done = work(&mut connection);
        drop(connection);
        done.map_err(|cause| failed(&cause))
    }
}

fn failed(cause: &rusqlite::Error) -> StoreFailure {
    tracing::warn!(%cause, "the downloads ledger failed");
    StoreFailure
}

const SELECT: &str = "SELECT seq, book_id, baseline FROM downloads_auto";

fn tracked_of(row: &Row<'_>) -> rusqlite::Result<Option<Tracked>> {
    let (seq, book, baseline): (i64, String, i64) = (row.get(0)?, row.get(1)?, row.get(2)?);
    let since = u64::try_from(seq).ok().map(Since::new);
    let baseline = match baseline {
        0 => Baseline::Missing,
        _ => Baseline::Taken,
    };
    Ok(since
        .zip(BookId::new(&book).ok())
        .map(|(since, book)| Tracked {
            book,
            baseline,
            since,
        }))
}

fn since_of(tracked: &Tracked) -> i64 {
    i64::try_from(tracked.since.get()).unwrap_or(i64::MAX)
}

/// The next number of the order of checks: the books checked go behind the ones that were not.
const NEXT_CHECK: &str = "(SELECT COALESCE(MAX(checked), 0) + 1 FROM downloads_auto)";

fn mark(connection: &Connection, owner: &Owner, tracked: &Tracked) -> rusqlite::Result<usize> {
    let sql =
        format!("UPDATE downloads_auto SET checked = {NEXT_CHECK} WHERE seq = ?1 AND owner = ?2");
    connection.execute(&sql, (since_of(tracked), owner.as_text()))
}

fn write_record(
    connection: &mut Connection,
    owner: &Owner,
    (tracked, chapters): (&Tracked, &BTreeSet<ChapterId>),
) -> rusqlite::Result<Recorded> {
    let transaction = connection.transaction()?;
    let written = match mark(&transaction, owner, tracked)? {
        0 => Recorded::Stale,
        _ => fill(&transaction, (tracked, chapters))?,
    };
    transaction.commit()?;
    Ok(written)
}

/// The seen set of a book that is still on: replaced by the baseline, or added to.
fn fill(
    connection: &Connection,
    (tracked, chapters): (&Tracked, &BTreeSet<ChapterId>),
) -> rusqlite::Result<Recorded> {
    let seq = since_of(tracked);
    if tracked.baseline == Baseline::Missing {
        connection.execute("DELETE FROM downloads_seen WHERE auto_seq = ?1", [seq])?;
        connection.execute(
            "UPDATE downloads_auto SET baseline = 1 WHERE seq = ?1",
            [seq],
        )?;
    }
    let sql = "INSERT OR IGNORE INTO downloads_seen (auto_seq, chapter_id) VALUES (?1, ?2)";
    let mut insert = connection.prepare_cached(sql)?;
    chapters
        .iter()
        .try_for_each(|chapter| insert.execute((seq, chapter.as_str())).map(drop))?;
    Ok(Recorded::Written)
}

fn tracked_rows(connection: &Connection, owner: &Owner) -> rusqlite::Result<Vec<Tracked>> {
    let sql = format!("{SELECT} WHERE owner = ?1 ORDER BY checked, seq");
    let mut statement = connection.prepare_cached(&sql)?;
    let rows = statement.query_map([owner.as_text()], tracked_of)?;
    let found = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(found.into_iter().flatten().collect())
}

fn find_row(
    connection: &Connection,
    (owner, book): (&Owner, &BookId),
) -> rusqlite::Result<Option<Tracked>> {
    let sql = format!("{SELECT} WHERE owner = ?1 AND book_id = ?2");
    let found = connection
        .query_row(&sql, [owner.as_text(), book.as_str()], tracked_of)
        .optional()?;
    Ok(found.flatten())
}

fn insert_row(connection: &Connection, (owner, book): (&Owner, &BookId)) -> rusqlite::Result<()> {
    let sql = "INSERT OR IGNORE INTO downloads_auto (owner, book_id) VALUES (?1, ?2)";
    connection
        .execute(sql, [owner.as_text(), book.as_str()])
        .map(drop)
}

fn delete_row(connection: &Connection, (owner, book): (&Owner, &BookId)) -> rusqlite::Result<()> {
    let sql = "DELETE FROM downloads_auto WHERE owner = ?1 AND book_id = ?2";
    connection
        .execute(sql, [owner.as_text(), book.as_str()])
        .map(drop)
}

fn seen_rows(connection: &Connection, tracked: &Tracked) -> rusqlite::Result<HashSet<ChapterId>> {
    let sql = "SELECT chapter_id FROM downloads_seen WHERE auto_seq = ?1";
    let mut statement = connection.prepare_cached(sql)?;
    let rows = statement.query_map([since_of(tracked)], |row| row.get::<_, String>(0))?;
    let found = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(found
        .iter()
        .filter_map(|text| ChapterId::new(text).ok())
        .collect())
}

fn touch_row(
    connection: &Connection,
    (owner, tracked): (&Owner, &Tracked),
) -> rusqlite::Result<Recorded> {
    let changed = mark(connection, owner, tracked)?;
    Ok(recorded(changed))
}

const fn recorded(changed: usize) -> Recorded {
    match changed {
        0 => Recorded::Stale,
        _ => Recorded::Written,
    }
}

impl Ledger for StoredLedger {
    fn tracked(&self) -> Result<Vec<Tracked>, StoreFailure> {
        let owner = self.owner();
        self.with(|connection| tracked_rows(connection, &owner))
    }

    fn find(&self, book: &BookId) -> Result<Option<Tracked>, StoreFailure> {
        let owner = self.owner();
        self.with(|connection| find_row(connection, (&owner, book)))
    }

    fn turn_on(&self, book: &BookId) -> Result<(), StoreFailure> {
        let owner = self.owner();
        self.with(|connection| insert_row(connection, (&owner, book)))
    }

    fn turn_off(&self, book: &BookId) -> Result<(), StoreFailure> {
        let owner = self.owner();
        self.with(|connection| delete_row(connection, (&owner, book)))
    }

    fn seen(&self, tracked: &Tracked) -> Result<HashSet<ChapterId>, StoreFailure> {
        self.with(|connection| seen_rows(connection, tracked))
    }

    fn record(
        &self,
        tracked: &Tracked,
        chapters: &BTreeSet<ChapterId>,
    ) -> Result<Recorded, StoreFailure> {
        let owner = self.owner();
        self.with(|connection| write_record(connection, &owner, (tracked, chapters)))
    }

    fn touch(&self, tracked: &Tracked) -> Result<Recorded, StoreFailure> {
        let owner = self.owner();
        self.with(|connection| touch_row(connection, (&owner, tracked)))
    }
}
