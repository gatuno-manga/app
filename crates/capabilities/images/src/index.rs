//! The files of a store and their rows: the one implementation the cover store and the page
//! cache share. Each call holds the database lock from its first statement to its last file
//! operation, so eviction never meets a half-written file.

use std::collections::HashSet;
use std::fs::{create_dir_all, metadata, read_dir, remove_file, rename, write};
use std::io::{Error as FileError, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatuno_store::Database;
use gatuno_store::rusqlite::types::FromSql;
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Params, Row};

use crate::bound::Bound;
use crate::{CoverError, ImageError};

/// A stored file and the source it was downloaded from.
#[derive(Debug, Clone)]
pub struct Stored {
    /// The file.
    pub path: PathBuf,
    /// Its source.
    pub source: String,
}

/// Why a write of the index or of a file failed.
#[derive(Debug, thiserror::Error)]
pub enum Failure {
    /// `SQLite`.
    #[error("index: {0}")]
    Database(#[from] rusqlite::Error),
    /// The file system.
    #[error("file: {0}")]
    File(#[from] FileError),
}

fn logged(failure: &Failure) {
    tracing::warn!(cause = %failure, "image store failed");
}

fn storage(failure: &Failure) -> CoverError {
    logged(failure);
    CoverError::Storage
}

/// A download to store.
#[derive(Debug, Clone, Copy)]
pub struct Download<'bytes> {
    /// The key of the image.
    pub key: &'bytes str,
    /// Where it came from.
    pub source: &'bytes str,
    /// The file.
    pub body: &'bytes [u8],
}

/// Where a store keeps its files and its rows. Two stores share neither.
#[derive(Debug, Clone)]
pub struct Shelf {
    /// The directory of the files.
    pub directory: PathBuf,
    /// The table of the rows, one of the crate's migration set.
    pub table: &'static str,
}

/// The directory of a store and its index.
#[derive(Debug)]
pub struct Index {
    shelf: Shelf,
    database: Arc<Database>,
    bound: Bound,
}

impl Index {
    /// The index of `shelf`, whose unpinned files may have `bound` bytes together.
    #[must_use]
    pub const fn new(shelf: Shelf, database: Arc<Database>, bound: Bound) -> Self {
        Self {
            shelf,
            database,
            bound,
        }
    }

    /// Replaces the bound.
    #[cfg(feature = "test-support")]
    pub fn set_bound(&mut self, bound: Bound) {
        self.bound = bound;
    }

    fn file(&self, row_id: i64) -> PathBuf {
        self.shelf.directory.join(row_id.to_string())
    }

    const fn rows<'lock>(&self, connection: &'lock Connection) -> Rows<'lock> {
        Rows {
            connection,
            table: self.shelf.table,
        }
    }

    /// The stored file of `key`, marked as used. A row whose file is gone, or has not the bytes
    /// the row says, is dropped with what is left of the file.
    #[must_use]
    pub fn find(&self, key: &str) -> Option<Stored> {
        let found = self.look_up(&self.database.connection(), key);
        found.inspect_err(logged).ok().flatten()
    }

    fn look_up(&self, connection: &Connection, key: &str) -> Result<Option<Stored>, Failure> {
        let row = self.rows(connection).row_of(key)?;
        row.map_or(Ok(None), |row| self.stored(connection, row))
    }

    fn stored(
        &self,
        connection: &Connection,
        (entry, source): (Entry, String),
    ) -> Result<Option<Stored>, Failure> {
        let path = self.file(entry.row_id);
        let whole = settle(self, connection, entry)?;
        Ok(whole.then_some(Stored { path, source }))
    }

    /// Whether the file of a row is there with the bytes the row says.
    ///
    /// The file is written and renamed with no `fsync`, and the row is committed after it, so a
    /// power loss can leave the row of a file that is empty or cut short. The length tells:
    /// such a file is a miss, as a file that is gone is.
    fn is_whole(&self, entry: Entry) -> bool {
        metadata(self.file(entry.row_id))
            .is_ok_and(|file| file.is_file() && i64::try_from(file.len()) == Ok(entry.bytes))
    }

    /// Drops the row of `key` when its file is gone or has not the bytes the row says, with
    /// what is left of the file, so the next request downloads it. A whole file is kept, and
    /// so is its place in the recency order.
    pub fn forget_missing(&self, key: &str) {
        let dropped = self.drop_missing(&self.database.connection(), key);
        dropped.unwrap_or_else(|failure| logged(&failure));
    }

    fn drop_missing(&self, connection: &Connection, key: &str) -> Result<(), Failure> {
        let entry = self.rows(connection).entry_of(key)?;
        let broken = entry.filter(|entry| !self.is_whole(*entry));
        broken.map_or(Ok(()), |entry| self.forget(connection, entry.row_id))
    }

    /// Stores a download as the file of its key, then evicts the older files down to the
    /// bound. The file just written is never evicted, so the path answered is of a file that
    /// is there: when it alone is over the bound, it is the only unpinned file left, and the
    /// next write evicts it.
    ///
    /// # Errors
    /// [`ImageError::Miss`] when the file or the row cannot be written; nothing is left of it.
    pub fn keep(&self, download: Download<'_>) -> Result<PathBuf, ImageError> {
        let mut connection = self.database.connection();
        let written = self.write(&mut connection, download);
        let spared = written.as_ref().ok().copied();
        self.evict(&connection, spared)
            .unwrap_or_else(|failure| logged(&failure));
        drop(connection);
        let kept = written.map(|row_id| self.file(row_id));
        kept.map_err(|failure| missed(&failure))
    }

    fn write(&self, connection: &mut Connection, download: Download<'_>) -> Result<i64, Failure> {
        let transaction = connection.transaction()?;
        let rows = self.rows(&transaction);
        let old = rows.id_of(download.key)?;
        let row_id = rows.insert(download)?;
        let path = self.file(row_id);
        write_file(&path, download.body)?;
        transaction.commit().inspect_err(|_| discard(&path))?;
        discard_old(old.map(|old_id| self.file(old_id)));
        Ok(row_id)
    }

    /// Removes unpinned files, least recently used first, until the rest is within the bound
    /// of this moment. The row `spared`, the one just written, counts but is never removed.
    ///
    /// It reads the running total, the pinned files when the total is over the bound, and
    /// the files it removes: never the whole table (#668).
    fn evict(&self, connection: &Connection, spared: Option<i64>) -> Result<(), Failure> {
        let cap = self.bound.bytes(&self.shelf.directory);
        let rows = self.rows(connection);
        let excess = rows.excess(cap)?;
        let victims = (excess > 0).then(|| rows.oldest_unpinned(spared, excess));
        victims
            .transpose()?
            .unwrap_or_default()
            .into_iter()
            .try_for_each(|row_id| self.forget(connection, row_id))
    }

    fn forget(&self, connection: &Connection, row_id: i64) -> Result<(), Failure> {
        self.rows(connection).delete_row(row_id)?;
        discard(&self.file(row_id));
        Ok(())
    }

    /// Adds the pin of one owner.
    ///
    /// # Errors
    /// [`CoverError::Storage`].
    pub fn pin(&self, key: &str, owner: &str) -> Result<(), CoverError> {
        self.database
            .connection()
            .execute(
                "INSERT OR IGNORE INTO image_pins (key, owner) VALUES (?1, ?2)",
                (key, owner),
            )
            .map(drop)
            .map_err(|error| storage(&error.into()))
    }

    /// Removes the pin of one owner, and evicts what the bound no longer holds.
    ///
    /// # Errors
    /// [`CoverError::Storage`].
    pub fn unpin(&self, key: &str, owner: &str) -> Result<(), CoverError> {
        let connection = self.database.connection();
        connection
            .execute(
                "DELETE FROM image_pins WHERE key = ?1 AND owner = ?2",
                (key, owner),
            )
            .map_err(Failure::from)
            .and_then(|_| self.evict(&connection, None))
            .map_err(|failure| storage(&failure))
    }

    /// Removes an unpinned file and its row.
    ///
    /// # Errors
    /// [`CoverError::Pinned`] and [`CoverError::Storage`].
    pub fn remove(&self, key: &str) -> Result<(), CoverError> {
        let connection = self.database.connection();
        let pinned = is_pinned(&connection, key).map_err(|failure| storage(&failure))?;
        (!pinned).then_some(()).ok_or(CoverError::Pinned)?;
        let removed = self.delete(&connection, key);
        drop(connection);
        removed.map_err(|failure| storage(&failure))
    }

    fn delete(&self, connection: &Connection, key: &str) -> Result<(), Failure> {
        let row_id = self.rows(connection).id_of(key)?;
        row_id.map_or(Ok(()), |row_id| self.forget(connection, row_id))
    }

    /// Removes the files of the directory that have no row.
    pub fn sweep(&self) {
        let swept = self.sweep_with(&self.database.connection());
        swept.unwrap_or_else(|failure| logged(&failure));
    }

    fn sweep_with(&self, connection: &Connection) -> Result<(), Failure> {
        let known: HashSet<PathBuf> = self
            .rows(connection)
            .ids()?
            .into_iter()
            .map(|row_id| self.file(row_id))
            .collect();
        discard_unknown(&known, &entries(&self.shelf.directory)?);
        Ok(())
    }
}

fn missed(failure: &Failure) -> ImageError {
    logged(failure);
    ImageError::Miss
}

/// The row of a file: its id, which names the file, and the bytes the file had when stored.
#[derive(Debug, Clone, Copy)]
struct Entry {
    row_id: i64,
    bytes: i64,
}

/// The rows of one store, through a connection whose lock the caller holds.
#[derive(Debug, Clone, Copy)]
struct Rows<'lock> {
    connection: &'lock Connection,
    table: &'static str,
}

impl Rows<'_> {
    fn row_of(self, key: &str) -> Result<Option<(Entry, String)>, Failure> {
        let sql = sql::row_of(self.table);
        let row = self.connection.query_row(&sql, [key], with_source);
        Ok(row.optional()?)
    }

    fn entry_of(self, key: &str) -> Result<Option<Entry>, Failure> {
        let sql = sql::entry_of(self.table);
        let row = self.connection.query_row(&sql, [key], entry);
        Ok(row.optional()?)
    }

    fn id_of(self, key: &str) -> Result<Option<i64>, Failure> {
        let sql = sql::id_of(self.table);
        let row_id = self.connection.query_row(&sql, [key], first);
        Ok(row_id.optional()?)
    }

    fn touch(self, row_id: i64) -> Result<(), Failure> {
        self.connection.execute(&sql::touch(self.table), [row_id])?;
        Ok(())
    }

    /// Replaces the row of the download's key, and answers the id of the new one.
    fn insert(self, download: Download<'_>) -> Result<i64, Failure> {
        let select = sql::next_use(self.table);
        let used: i64 = self.connection.query_row(&select, [], first)?;
        let delete = sql::delete_key(self.table);
        self.connection.execute(&delete, [download.key])?;
        let bytes = i64::try_from(download.body.len()).unwrap_or(i64::MAX);
        let row = (download.key, download.source, bytes, used);
        self.connection.execute(&sql::insert(self.table), row)?;
        Ok(self.connection.last_insert_rowid())
    }

    /// The bytes the unpinned files have over `cap`, 0 when they are within it.
    ///
    /// The total of the table is a row the triggers of the migration set keep. The pinned
    /// files are summed only when that total is over the cap, by the pins and not by the files.
    fn excess(self, cap: u64) -> Result<u64, Failure> {
        let total = self.bytes(sql::TOTAL, [self.table])?;
        let pinned = (total > cap).then(|| self.bytes(&sql::pinned_bytes(self.table), []));
        let pinned = pinned.transpose()?.unwrap_or(0);
        Ok(total.saturating_sub(pinned).saturating_sub(cap))
    }

    fn bytes<P: Params>(self, sql: &str, params: P) -> Result<u64, Failure> {
        let bytes: i64 = self.connection.query_row(sql, params, first)?;
        Ok(u64::try_from(bytes).unwrap_or(0))
    }

    /// The unpinned files that free `excess` bytes, least recently used first, without
    /// `spared`. The statement is stepped along the recency index and left at the first file
    /// that need not go, so it reads the files it answers and the pinned ones among them.
    fn oldest_unpinned(self, spared: Option<i64>, excess: u64) -> Result<Vec<i64>, Failure> {
        let mut statement = self.connection.prepare(&sql::oldest_unpinned(self.table))?;
        let rows = statement.query_map([], pair::<i64, i64>)?;
        let victims = rows
            .filter(|row| !matches!(row, Ok((row_id, _)) if Some(*row_id) == spared))
            .scan(excess, |left, row| next_victim(left, row).transpose());
        Ok(victims.collect::<Result<_, _>>()?)
    }

    fn ids(self) -> Result<Vec<i64>, Failure> {
        let mut statement = self.connection.prepare(&sql::ids(self.table))?;
        let rows = statement.query_map([], first)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn delete_row(self, row_id: i64) -> Result<(), Failure> {
        self.connection
            .execute(&sql::delete_row(self.table), [row_id])?;
        Ok(())
    }
}

/// The statements of one store. Each is built here and nowhere else, so the plans a test
/// asks `SQLite` for are those of the statements the index runs.
mod sql {
    /// The total bytes of the files of the table `?1`: one row by its primary key.
    pub(super) const TOTAL: &str = "SELECT bytes FROM image_totals WHERE store = ?1";

    /// The next value of the recency order. A counter, so it does not depend on the clock;
    /// the index on `used` makes its maximum one seek.
    fn next_value(table: &str) -> String {
        format!("(SELECT COALESCE(MAX(used), 0) + 1 FROM {table})")
    }

    pub(super) fn next_use(table: &str) -> String {
        format!("SELECT {}", next_value(table))
    }

    pub(super) fn row_of(table: &str) -> String {
        format!("SELECT id, bytes, source FROM {table} WHERE key = ?1")
    }

    pub(super) fn entry_of(table: &str) -> String {
        format!("SELECT id, bytes FROM {table} WHERE key = ?1")
    }

    pub(super) fn id_of(table: &str) -> String {
        format!("SELECT id FROM {table} WHERE key = ?1")
    }

    pub(super) fn touch(table: &str) -> String {
        let next_use = next_value(table);
        format!("UPDATE {table} SET used = {next_use} WHERE id = ?1")
    }

    pub(super) fn delete_key(table: &str) -> String {
        format!("DELETE FROM {table} WHERE key = ?1")
    }

    pub(super) fn insert(table: &str) -> String {
        format!("INSERT INTO {table} (key, source, bytes, used) VALUES (?1, ?2, ?3, ?4)")
    }

    /// The bytes of the pinned files: a walk of the pins, and one seek by key for each.
    pub(super) fn pinned_bytes(table: &str) -> String {
        format!(
            "SELECT COALESCE(SUM(bytes), 0) FROM {table} \
             WHERE key IN (SELECT key FROM image_pins)"
        )
    }

    /// The id and size of the unpinned files, least recently used first.
    pub(super) fn oldest_unpinned(table: &str) -> String {
        format!(
            "SELECT id, bytes FROM {table} WHERE NOT EXISTS \
             (SELECT 1 FROM image_pins WHERE image_pins.key = {table}.key) ORDER BY used"
        )
    }

    pub(super) fn ids(table: &str) -> String {
        format!("SELECT id FROM {table}")
    }

    pub(super) fn delete_row(table: &str) -> String {
        format!("DELETE FROM {table} WHERE id = ?1")
    }
}

/// The statements a hit, a write and an eviction of `table` run, each with a name, so a test
/// can ask `SQLite` for their plans. The sweep at build, which reads every row once, is not
/// one of them.
#[cfg(feature = "test-support")]
#[must_use]
pub fn statements(table: &str) -> Vec<(&'static str, String)> {
    vec![
        ("row of a key", sql::row_of(table)),
        ("entry of a key", sql::entry_of(table)),
        ("id of a key", sql::id_of(table)),
        ("delete by key", sql::delete_key(table)),
        ("touch", sql::touch(table)),
        ("next use", sql::next_use(table)),
        ("total", sql::TOTAL.to_owned()),
        ("pinned bytes", sql::pinned_bytes(table)),
        ("oldest unpinned", sql::oldest_unpinned(table)),
        ("delete by id", sql::delete_row(table)),
    ]
}

/// Marks the row as used, or forgets it when its file is not whole. Answers whether the file
/// is whole.
fn settle(index: &Index, connection: &Connection, entry: Entry) -> Result<bool, Failure> {
    if !index.is_whole(entry) {
        index.forget(connection, entry.row_id)?;
        return Ok(false);
    }
    index.rows(connection).touch(entry.row_id)?;
    Ok(true)
}

fn entry(row: &Row<'_>) -> rusqlite::Result<Entry> {
    Ok(Entry {
        row_id: row.get(0)?,
        bytes: row.get(1)?,
    })
}

fn with_source(row: &Row<'_>) -> rusqlite::Result<(Entry, String)> {
    Ok((entry(row)?, row.get(2)?))
}

fn pair<A: FromSql, B: FromSql>(row: &Row<'_>) -> rusqlite::Result<(A, B)> {
    Ok((row.get(0)?, row.get(1)?))
}

fn first<T: FromSql>(row: &Row<'_>) -> rusqlite::Result<T> {
    row.get(0)
}

/// The next file to evict, while `left` bytes are still to free; none once they are.
fn next_victim(left: &mut u64, row: rusqlite::Result<(i64, i64)>) -> rusqlite::Result<Option<i64>> {
    let (row_id, bytes) = row?;
    if *left == 0 {
        return Ok(None);
    }
    *left = left.saturating_sub(u64::try_from(bytes).unwrap_or(0));
    Ok(Some(row_id))
}

/// The files of `directory`, none when it does not exist yet.
fn entries(directory: &Path) -> Result<Vec<PathBuf>, Failure> {
    match read_dir(directory) {
        Ok(found) => Ok(found
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .collect()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error.into()),
    }
}

fn discard_unknown(known: &HashSet<PathBuf>, paths: &[PathBuf]) {
    for path in paths.iter().filter(|path| !known.contains(*path)) {
        discard(path);
    }
}

fn is_pinned(connection: &Connection, key: &str) -> Result<bool, Failure> {
    let sql = "SELECT EXISTS (SELECT 1 FROM image_pins WHERE key = ?1)";
    Ok(connection.query_row(sql, [key], first)?)
}

/// Writes under another name and renames, so no reader sees half a file.
fn write_file(path: &Path, body: &[u8]) -> Result<(), FileError> {
    let partial = path.with_extension("part");
    path.parent().map_or(Ok(()), create_dir_all)?;
    write(&partial, body)
        .and_then(|()| rename(&partial, path))
        .inspect_err(|_| discard(&partial))
}

fn discard_old(path: Option<PathBuf>) {
    if let Some(path) = path {
        discard(&path);
    }
}

fn discard(path: &Path) {
    match remove_file(path) {
        Err(error) if error.kind() != ErrorKind::NotFound => logged(&error.into()),
        _ => (),
    }
}
