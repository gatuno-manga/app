//! The records in the store: the tables of the crate's own migration set, and the reads and
//! writes over them. Everything lives in the store directory, so a sign-out keeps it and a
//! server change removes it with no code here; the crate has no wipe hook.

use std::sync::Arc;

use gatuno_content::{saved_of, saved_text};
use gatuno_core::{BookId, ChapterId};
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Row};
use gatuno_store::{Database, Migration};

use super::encoding::{Columns, decode, encode};
use super::holdings;
use crate::domain::{
    BookHolding, ByteCount, FileName, FileRecord, Owner, Place, Record, Records, Request, Scopes,
    Snapshot, State, StoreFailure,
};

/// The migrations of the crate's set.
///
/// `downloads_chapters` holds one row per chapter with a download, in queue order (`seq`, kept
/// when the row is written again). It names its book by id and has no foreign key to the tables
/// of `content`: the store allows none across sets, and a book with a download keeps its row
/// through the cover pin. `downloads_files` lists the files of a chapter by their final names,
/// with the length once the file is complete.
///
/// Version 2 puts the owner on the row (#761): the word `guest` or the user id, as the progress
/// crate keys its rows. A row written before it belongs to the guest, since that is who the
/// queue ran for in every release that had no owner.
///
/// Version 3 is the automatic download of new chapters (#570): `downloads_auto` is the per-book
/// value, one row per owner and book with automatic download on, where `seq` is its turn-on (it is
/// never reused, so a book turned off and on again is another one), `baseline` says whether the
/// chapters that existed at the turn-on are recorded and `checked` orders the books for the check,
/// 0 for never; `downloads_seen` is the ledger of the chapters seen, which goes with its book.
///
/// Version 4 lets two owners hold the same chapter (#765): the key of `downloads_chapters` is
/// `(owner, chapter_id)`, not the chapter alone, and `downloads_files` hangs off the `seq` of its
/// record. The files on disk stay keyed by chapter, shared by the records that name it, so the
/// code deletes them only when no owner has a record left. The tables are rebuilt with their rows
/// and `seq` kept, files first, since the parent may not be dropped under a child that cascades.
///
/// Version 5 adds the indexes of what is asked once for each chapter of a long request (#464):
/// whether any owner holds the chapter, and whether an owner has one that is active.
///
/// Version 6 adds the reason `no_access` (#946). The reasons are in a `CHECK`, which only a rebuild
/// of the table changes: the rows, their `seq` and their files are kept, as in version 4.
///
/// Version 8 keeps on the row what the files were made from (#983): the text of
/// [`gatuno_content::saved_text`]. A row from before has none until the chapter is opened or
/// planned. A write of the record does not touch it, and a delete takes it with the row; a later
/// rebuild of the table has to copy it.
///
/// Version 7 puts the bytes of the finished files of a chapter on its row (#986): the page of every
/// download sums them per book at each change, and a library has hundreds of thousands of files.
/// Every write of a record writes them with the files ([`upsert`]). The index has the rows in the
/// order that query groups them.
pub const MIGRATIONS: &[Migration] = &[
    Migration {
        version: 1,
        sql: "CREATE TABLE downloads_chapters (\
              seq INTEGER PRIMARY KEY AUTOINCREMENT, \
              chapter_id TEXT NOT NULL UNIQUE, \
              book_id TEXT NOT NULL, \
              state TEXT NOT NULL CHECK (state IN \
                  ('queued', 'running', 'paused', 'failed', 'done')), \
              waiting TEXT CHECK (waiting IN ('unmetered_network', 'connection')), \
              failure TEXT CHECK (failure IN \
                  ('sign_in_again', 'storage_full', 'not_found', 'timed_out', 'server', 'unknown')), \
              files_finished INTEGER NOT NULL DEFAULT 0, \
              files_planned INTEGER NOT NULL DEFAULT 0, \
              CHECK (waiting IS NULL OR state = 'queued'), \
              CHECK ((state = 'failed') = (failure IS NOT NULL))); \
          CREATE INDEX downloads_chapters_book ON downloads_chapters (book_id); \
          CREATE TABLE downloads_files (\
              chapter_id TEXT NOT NULL REFERENCES downloads_chapters (chapter_id) ON DELETE CASCADE, \
              position INTEGER NOT NULL, \
              name TEXT NOT NULL, \
              length INTEGER CHECK (length IS NULL OR length >= 0), \
              PRIMARY KEY (chapter_id, name));",
    },
    Migration {
        version: 2,
        sql: "ALTER TABLE downloads_chapters ADD COLUMN owner TEXT NOT NULL DEFAULT 'guest'; \
              CREATE INDEX downloads_chapters_owner ON downloads_chapters (owner);",
    },
    Migration {
        version: 3,
        sql: "CREATE TABLE downloads_auto (\
              seq INTEGER PRIMARY KEY AUTOINCREMENT, \
              owner TEXT NOT NULL, \
              book_id TEXT NOT NULL, \
              baseline INTEGER NOT NULL DEFAULT 0 CHECK (baseline IN (0, 1)), \
              checked INTEGER NOT NULL DEFAULT 0, \
              UNIQUE (owner, book_id)); \
          CREATE TABLE downloads_seen (\
              auto_seq INTEGER NOT NULL REFERENCES downloads_auto (seq) ON DELETE CASCADE, \
              chapter_id TEXT NOT NULL, \
              PRIMARY KEY (auto_seq, chapter_id));",
    },
    Migration {
        version: 4,
        sql: "CREATE TABLE downloads_chapters_next (\
              seq INTEGER PRIMARY KEY AUTOINCREMENT, \
              chapter_id TEXT NOT NULL, \
              book_id TEXT NOT NULL, \
              state TEXT NOT NULL CHECK (state IN \
                  ('queued', 'running', 'paused', 'failed', 'done')), \
              waiting TEXT CHECK (waiting IN ('unmetered_network', 'connection')), \
              failure TEXT CHECK (failure IN \
                  ('sign_in_again', 'storage_full', 'not_found', 'timed_out', 'server', 'unknown')), \
              files_finished INTEGER NOT NULL DEFAULT 0, \
              files_planned INTEGER NOT NULL DEFAULT 0, \
              owner TEXT NOT NULL DEFAULT 'guest', \
              UNIQUE (owner, chapter_id), \
              CHECK (waiting IS NULL OR state = 'queued'), \
              CHECK ((state = 'failed') = (failure IS NOT NULL))); \
          INSERT INTO downloads_chapters_next \
              (seq, chapter_id, book_id, state, waiting, failure, files_finished, files_planned, owner) \
              SELECT seq, chapter_id, book_id, state, waiting, failure, files_finished, \
                     files_planned, owner FROM downloads_chapters; \
          CREATE TABLE downloads_files_next (\
              record_seq INTEGER NOT NULL REFERENCES downloads_chapters_next (seq) ON DELETE CASCADE, \
              position INTEGER NOT NULL, \
              name TEXT NOT NULL, \
              length INTEGER CHECK (length IS NULL OR length >= 0), \
              PRIMARY KEY (record_seq, name)); \
          INSERT INTO downloads_files_next (record_seq, position, name, length) \
              SELECT c.seq, f.position, f.name, f.length FROM downloads_files f \
              JOIN downloads_chapters c ON c.chapter_id = f.chapter_id; \
          DROP TABLE downloads_files; \
          DROP TABLE downloads_chapters; \
          ALTER TABLE downloads_chapters_next RENAME TO downloads_chapters; \
          ALTER TABLE downloads_files_next RENAME TO downloads_files; \
          CREATE INDEX downloads_chapters_book ON downloads_chapters (book_id); \
          CREATE INDEX downloads_chapters_owner ON downloads_chapters (owner);",
    },
    Migration {
        version: 5,
        sql: "CREATE INDEX downloads_chapters_chapter ON downloads_chapters (chapter_id); \
              CREATE INDEX downloads_chapters_state ON downloads_chapters (owner, state);",
    },
    Migration {
        version: 6,
        sql: "CREATE TABLE downloads_chapters_next (\
              seq INTEGER PRIMARY KEY AUTOINCREMENT, \
              chapter_id TEXT NOT NULL, \
              book_id TEXT NOT NULL, \
              state TEXT NOT NULL CHECK (state IN \
                  ('queued', 'running', 'paused', 'failed', 'done')), \
              waiting TEXT CHECK (waiting IN ('unmetered_network', 'connection')), \
              failure TEXT CHECK (failure IN \
                  ('sign_in_again', 'storage_full', 'not_found', 'no_access', 'timed_out', 'server', 'unknown')), \
              files_finished INTEGER NOT NULL DEFAULT 0, \
              files_planned INTEGER NOT NULL DEFAULT 0, \
              owner TEXT NOT NULL DEFAULT 'guest', \
              UNIQUE (owner, chapter_id), \
              CHECK (waiting IS NULL OR state = 'queued'), \
              CHECK ((state = 'failed') = (failure IS NOT NULL))); \
          INSERT INTO downloads_chapters_next \
              (seq, chapter_id, book_id, state, waiting, failure, files_finished, files_planned, owner) \
              SELECT seq, chapter_id, book_id, state, waiting, failure, files_finished, \
                     files_planned, owner FROM downloads_chapters; \
          CREATE TABLE downloads_files_next (\
              record_seq INTEGER NOT NULL REFERENCES downloads_chapters_next (seq) ON DELETE CASCADE, \
              position INTEGER NOT NULL, \
              name TEXT NOT NULL, \
              length INTEGER CHECK (length IS NULL OR length >= 0), \
              PRIMARY KEY (record_seq, name)); \
          INSERT INTO downloads_files_next (record_seq, position, name, length) \
              SELECT record_seq, position, name, length FROM downloads_files; \
          DROP TABLE downloads_files; \
          DROP TABLE downloads_chapters; \
          ALTER TABLE downloads_chapters_next RENAME TO downloads_chapters; \
          ALTER TABLE downloads_files_next RENAME TO downloads_files; \
          CREATE INDEX downloads_chapters_book ON downloads_chapters (book_id); \
          CREATE INDEX downloads_chapters_owner ON downloads_chapters (owner); \
          CREATE INDEX downloads_chapters_chapter ON downloads_chapters (chapter_id); \
          CREATE INDEX downloads_chapters_state ON downloads_chapters (owner, state);",
    },
    Migration {
        version: 7,
        sql: "ALTER TABLE downloads_chapters ADD COLUMN bytes INTEGER NOT NULL DEFAULT 0; \
              UPDATE downloads_chapters SET bytes = (\
                  SELECT COALESCE(SUM(f.length), 0) FROM downloads_files f \
                  WHERE f.record_seq = downloads_chapters.seq); \
              CREATE INDEX downloads_chapters_shelf \
                  ON downloads_chapters (owner, book_id, state, waiting, failure);",
    },
    Migration {
        version: 8,
        sql: "ALTER TABLE downloads_chapters ADD COLUMN snapshot TEXT;",
    },
];

/// The records over the store.
#[derive(Debug, Clone)]
pub struct StoredRecords {
    database: Arc<Database>,
    scopes: Arc<dyn Scopes>,
}

impl StoredRecords {
    /// The records in the store of `database`, of the user `scopes` says the session has.
    #[must_use]
    pub const fn new(database: Arc<Database>, scopes: Arc<dyn Scopes>) -> Self {
        Self { database, scopes }
    }

    fn query(&self, sql: &str, keys: &[&str]) -> Result<Vec<Record>, StoreFailure> {
        let connection = self.database.connection();
        let found = read(&connection, sql, keys);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }

    /// Whether a record matches `condition`, without reading any.
    fn any(&self, condition: &str, keys: &[&str]) -> Result<bool, StoreFailure> {
        let sql = format!("SELECT EXISTS (SELECT 1 FROM downloads_chapters WHERE {condition})");
        let connection = self.database.connection();
        let found = exists(&connection, &sql, keys);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }
}

fn exists(connection: &Connection, sql: &str, keys: &[&str]) -> rusqlite::Result<bool> {
    let mut statement = connection.prepare_cached(sql)?;
    statement.query_row(rusqlite::params_from_iter(keys), |row| row.get(0))
}

const SELECT: &str = "SELECT chapter_id, book_id, state, waiting, failure, files_finished, \
                      files_planned, owner, seq FROM downloads_chapters";

fn read(connection: &Connection, sql: &str, keys: &[&str]) -> rusqlite::Result<Vec<Record>> {
    let mut statement = connection.prepare_cached(sql)?;
    let rows = statement.query_map(rusqlite::params_from_iter(keys), head)?;
    let heads = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    heads
        .into_iter()
        .flatten()
        .map(|found| with_files(connection, found))
        .collect()
}

/// The done records of every owner from a place on, each with its place.
fn read_done(
    connection: &Connection,
    (place, most): (Place, u32),
) -> rusqlite::Result<Vec<(Place, Record)>> {
    let sql = format!("{SELECT} WHERE state = 'done' AND seq >= ?1 ORDER BY seq LIMIT ?2");
    let mut statement = connection.prepare_cached(&sql)?;
    let rows = statement.query_map((place.get(), most), placed)?;
    let heads = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    heads
        .into_iter()
        .filter_map(|(found, record)| Some((found, record?)))
        .map(|(found, record)| Ok((found, with_files(connection, record)?)))
        .collect()
}

fn placed(each: &Row<'_>) -> rusqlite::Result<(Place, Option<Record>)> {
    Ok((Place::new(each.get(8)?), head(each)?))
}

/// A record without its files, `Ok(None)` for a row this version cannot read.
fn head(each: &Row<'_>) -> rusqlite::Result<Option<Record>> {
    let chapter: String = each.get(0)?;
    let book: String = each.get(1)?;
    let (state, waiting, failure): (String, Option<String>, Option<String>) =
        (each.get(2)?, each.get(3)?, each.get(4)?);
    let (finished, planned): (u32, u32) = (each.get(5)?, each.get(6)?);
    let owner: String = each.get(7)?;
    let columns = Columns {
        state: &state,
        waiting: waiting.as_deref(),
        failure: failure.as_deref(),
        finished,
        planned,
    };
    Ok(assemble(&chapter, &book, decode(&columns))
        .zip(Owner::from_text(&owner))
        .map(|(record, owner)| Record { owner, ..record }))
}

fn assemble(chapter: &str, book: &str, state: Option<State>) -> Option<Record> {
    let (chapter, book) = (ChapterId::new(chapter).ok()?, BookId::new(book).ok()?);
    state.map(|found| Record {
        state: found,
        ..Record::queued(chapter, book)
    })
}

fn with_files(connection: &Connection, mut record: Record) -> rusqlite::Result<Record> {
    let sql = "SELECT f.name, f.length FROM downloads_files f \
               JOIN downloads_chapters c ON c.seq = f.record_seq \
               WHERE c.chapter_id = ?1 AND c.owner = ?2 ORDER BY f.position";
    let mut statement = connection.prepare_cached(sql)?;
    let keys = [record.chapter.as_str(), record.owner.as_text()];
    let rows = statement.query_map(keys, |each| {
        Ok((each.get::<_, String>(0)?, each.get::<_, Option<i64>>(1)?))
    })?;
    let pairs = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    record.files = pairs.into_iter().filter_map(file).collect();
    Ok(record)
}

fn file((name, length): (String, Option<i64>)) -> Option<FileRecord> {
    let name = FileName::new(&name).ok()?;
    Some(FileRecord {
        name,
        length: length
            .and_then(|bytes| u64::try_from(bytes).ok())
            .map(ByteCount::new),
    })
}

fn failed(cause: &rusqlite::Error) -> StoreFailure {
    tracing::warn!(%cause, "the downloads store failed");
    StoreFailure
}

fn write(connection: &mut Connection, record: &Record) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    let seq = upsert(&transaction, record)?;
    transaction.execute("DELETE FROM downloads_files WHERE record_seq = ?1", [seq])?;
    insert_files(&transaction, (seq, record))?;
    transaction.commit()
}

fn snapshot_of(
    connection: &Connection,
    (owner, chapter): (&Owner, &ChapterId),
) -> rusqlite::Result<Option<Snapshot>> {
    let sql = "SELECT snapshot FROM downloads_chapters WHERE chapter_id = ?1 AND owner = ?2";
    let keys = [chapter.as_str(), owner.as_text()];
    let found = connection
        .query_row(sql, keys, |row| row.get::<_, Option<String>>(0))
        .optional()?;
    let read = found.flatten().and_then(|text| saved_of(&text));
    Ok(read.map(|(content, scan_groups)| Snapshot {
        content,
        scan_groups,
    }))
}

/// Writes the row of the record, and answers its `seq`.
fn upsert(connection: &Connection, record: &Record) -> rusqlite::Result<i64> {
    let columns = encode(record.state);
    let sql = "INSERT INTO downloads_chapters \
               (chapter_id, book_id, state, waiting, failure, files_finished, files_planned, owner, \
               bytes) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9) \
               ON CONFLICT (owner, chapter_id) DO UPDATE SET book_id = ?2, state = ?3, waiting = ?4, \
               failure = ?5, files_finished = ?6, files_planned = ?7, bytes = ?9";
    connection.execute(
        sql,
        (
            record.chapter.as_str(),
            record.book.as_str(),
            columns.state,
            columns.waiting,
            columns.failure,
            columns.finished,
            columns.planned,
            record.owner.as_text(),
            stored(record.size()),
        ),
    )?;
    connection.query_row(
        "SELECT seq FROM downloads_chapters WHERE chapter_id = ?1 AND owner = ?2",
        [record.chapter.as_str(), record.owner.as_text()],
        |row| row.get(0),
    )
}

/// A count of bytes as a column holds it.
fn stored(count: ByteCount) -> i64 {
    i64::try_from(count.get()).unwrap_or(i64::MAX)
}

fn insert_files(connection: &Connection, (seq, record): (i64, &Record)) -> rusqlite::Result<()> {
    let sql = "INSERT INTO downloads_files (record_seq, position, name, length) \
               VALUES (?1, ?2, ?3, ?4)";
    let mut statement = connection.prepare_cached(sql)?;
    let positions = (0_u32..).zip(&record.files);
    positions.into_iter().try_for_each(|(position, each)| {
        let length = each.length.map(stored);
        statement
            .execute((seq, position, each.name.as_str(), length))
            .map(drop)
    })
}

impl Records for StoredRecords {
    fn owner(&self) -> Owner {
        Owner::of(self.scopes.current().user_id())
    }

    fn everyone(&self) -> Result<Vec<Record>, StoreFailure> {
        self.query(&format!("{SELECT} ORDER BY seq"), &[])
    }

    fn done_from(&self, place: Place, most: u32) -> Result<Vec<(Place, Record)>, StoreFailure> {
        let connection = self.database.connection();
        let found = read_done(&connection, (place, most));
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }

    fn get_of(&self, owner: &Owner, chapter: &ChapterId) -> Result<Option<Record>, StoreFailure> {
        let sql = format!("{SELECT} WHERE chapter_id = ?1 AND owner = ?2");
        let keys = [chapter.as_str(), owner.as_text()];
        Ok(self.query(&sql, &keys)?.into_iter().next())
    }

    fn of_book(&self, book: &BookId) -> Result<Vec<Record>, StoreFailure> {
        let sql = format!("{SELECT} WHERE book_id = ?1 AND owner = ?2 ORDER BY seq");
        let owner = self.owner();
        self.query(&sql, &[book.as_str(), owner.as_text()])
    }

    fn all(&self) -> Result<Vec<Record>, StoreFailure> {
        let sql = format!("{SELECT} WHERE owner = ?1 ORDER BY seq");
        let owner = self.owner();
        self.query(&sql, &[owner.as_text()])
    }

    fn waiting(&self) -> Result<Vec<Record>, StoreFailure> {
        let sql = format!("{SELECT} WHERE owner = ?1 AND waiting IS NOT NULL ORDER BY seq");
        let owner = self.owner();
        self.query(&sql, &[owner.as_text()])
    }

    fn save(&self, record: &Record) -> Result<(), StoreFailure> {
        let mut connection = self.database.connection();
        let written = write(&mut connection, record);
        drop(connection);
        written.map_err(|cause| failed(&cause))
    }

    fn remove_of(&self, owner: &Owner, chapter: &ChapterId) -> Result<(), StoreFailure> {
        let connection = self.database.connection();
        let sql = "DELETE FROM downloads_chapters WHERE chapter_id = ?1 AND owner = ?2";
        let removed = connection.execute(sql, [chapter.as_str(), owner.as_text()]);
        drop(connection);
        removed.map(drop).map_err(|cause| failed(&cause))
    }

    fn keep(
        &self,
        (owner, chapter): (&Owner, &ChapterId),
        snapshot: &Snapshot,
    ) -> Result<(), StoreFailure> {
        let text = saved_text(&snapshot.content, &snapshot.scan_groups);
        let sql =
            "UPDATE downloads_chapters SET snapshot = ?1 WHERE chapter_id = ?2 AND owner = ?3";
        let connection = self.database.connection();
        let written = connection.execute(sql, (text, chapter.as_str(), owner.as_text()));
        drop(connection);
        written.map(drop).map_err(|cause| failed(&cause))
    }

    fn kept(&self, owner: &Owner, chapter: &ChapterId) -> Result<Option<Snapshot>, StoreFailure> {
        let connection = self.database.connection();
        let found = snapshot_of(&connection, (owner, chapter));
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }

    fn holders(&self, chapter: &ChapterId) -> Result<Vec<Record>, StoreFailure> {
        let sql = format!("{SELECT} WHERE chapter_id = ?1 ORDER BY seq");
        self.query(&sql, &[chapter.as_str()])
    }

    fn is_held(&self, chapter: &ChapterId) -> Result<bool, StoreFailure> {
        self.any("chapter_id = ?1", &[chapter.as_str()])
    }

    fn has_book(&self, owner: &Owner, book: &BookId) -> Result<bool, StoreFailure> {
        let keys = [book.as_str(), owner.as_text()];
        self.any("book_id = ?1 AND owner = ?2", &keys)
    }

    fn is_active(&self) -> Result<bool, StoreFailure> {
        let owner = self.owner();
        self.any(
            "owner = ?1 AND state IN ('queued', 'running')",
            &[owner.as_text()],
        )
    }

    fn by_book(&self, owner: &Owner) -> Result<Vec<BookHolding>, StoreFailure> {
        let connection = self.database.connection();
        let found = holdings::read(&connection, owner);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }

    fn fitting(
        &self,
        (owner, book): (&Owner, Option<&BookId>),
        asked: Request,
    ) -> Result<Vec<ChapterId>, StoreFailure> {
        let connection = self.database.connection();
        let found = holdings::fitting(&connection, (owner, book), asked);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }
}
