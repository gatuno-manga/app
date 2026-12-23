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
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Row};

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
    fn evict(&self, connection: &Connection, spared: Option<i64>) -> Result<(), Failure> {
        let cap = self.bound.bytes(&self.shelf.directory);
        let sizes = self.rows(connection).unpinned()?;
        let total = sizes
            .iter()
            .fold(0_u64, |sum, (_, bytes)| sum.saturating_add(*bytes));
        sizes
            .into_iter()
            .filter(|(row_id, _)| Some(*row_id) != spared)
            .scan(total, |left, row| next_victim(left, cap, row))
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
    /// The next value of the recency order. A counter, so it does not depend on the clock.
    fn next_use(self) -> String {
        let table = self.table;
        format!("(SELECT COALESCE(MAX(used), 0) + 1 FROM {table})")
    }

    fn row_of(self, key: &str) -> Result<Option<(Entry, String)>, Failure> {
        let table = self.table;
        let sql = format!("SELECT id, bytes, source FROM {table} WHERE key = ?1");
        let row = self.connection.query_row(&sql, [key], with_source);
        Ok(row.optional()?)
    }

    fn entry_of(self, key: &str) -> Result<Option<Entry>, Failure> {
        let table = self.table;
        let sql = format!("SELECT id, bytes FROM {table} WHERE key = ?1");
        let row = self.connection.query_row(&sql, [key], entry);
        Ok(row.optional()?)
    }

    fn id_of(self, key: &str) -> Result<Option<i64>, Failure> {
        let table = self.table;
        let sql = format!("SELECT id FROM {table} WHERE key = ?1");
        let row_id = self.connection.query_row(&sql, [key], first);
        Ok(row_id.optional()?)
    }

    fn touch(self, row_id: i64) -> Result<(), Failure> {
        let (table, next_use) = (self.table, self.next_use());
        let sql = format!("UPDATE {table} SET used = {next_use} WHERE id = ?1");
        self.connection.execute(&sql, [row_id])?;
        Ok(())
    }

    /// Replaces the row of the download's key, and answers the id of the new one.
    fn insert(self, download: Download<'_>) -> Result<i64, Failure> {
        let (table, next_use) = (self.table, self.next_use());
        let select = format!("SELECT {next_use}");
        let used: i64 = self.connection.query_row(&select, [], first)?;
        let delete = format!("DELETE FROM {table} WHERE key = ?1");
        self.connection.execute(&delete, [download.key])?;
        let bytes = i64::try_from(download.body.len()).unwrap_or(i64::MAX);
        let insert =
            format!("INSERT INTO {table} (key, source, bytes, used) VALUES (?1, ?2, ?3, ?4)");
        let row = (download.key, download.source, bytes, used);
        self.connection.execute(&insert, row)?;
        Ok(self.connection.last_insert_rowid())
    }

    /// The id and size of every unpinned file, least recently used first.
    fn unpinned(self) -> Result<Vec<(i64, u64)>, Failure> {
        let table = self.table;
        let sql = format!(
            "SELECT id, bytes FROM {table} \
             WHERE key NOT IN (SELECT key FROM image_pins) ORDER BY used"
        );
        let mut statement = self.connection.prepare(&sql)?;
        let rows = statement.query_map([], pair::<i64, i64>)?;
        let sizes = rows.map(|row| row.map(sized));
        Ok(sizes.collect::<Result<_, _>>()?)
    }

    fn ids(self) -> Result<Vec<i64>, Failure> {
        let table = self.table;
        let mut statement = self
            .connection
            .prepare(&format!("SELECT id FROM {table}"))?;
        let rows = statement.query_map([], first)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn delete_row(self, row_id: i64) -> Result<(), Failure> {
        let table = self.table;
        let sql = format!("DELETE FROM {table} WHERE id = ?1");
        self.connection.execute(&sql, [row_id])?;
        Ok(())
    }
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

fn sized((row_id, bytes): (i64, i64)) -> (i64, u64) {
    (row_id, u64::try_from(bytes).unwrap_or(0))
}

/// The next file to evict, while `left` bytes are over the cap.
const fn next_victim(left: &mut u64, cap: u64, (row_id, bytes): (i64, u64)) -> Option<i64> {
    if *left <= cap {
        return None;
    }
    *left = left.saturating_sub(bytes);
    Some(row_id)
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
