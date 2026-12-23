//! The files of the store and their rows. Each call holds the database lock from its first
//! statement to its last file operation, so eviction never meets a half-written file.

use std::collections::HashSet;
use std::fs::{create_dir_all, read_dir, remove_file, rename, write};
use std::io::{Error as FileError, ErrorKind};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatuno_store::Database;
use gatuno_store::rusqlite::types::FromSql;
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Row};

use crate::{CoverError, ImageError};

/// The next value of the recency order. A counter, so it does not depend on the clock.
const NEXT_USE: &str = "(SELECT COALESCE(MAX(used), 0) + 1 FROM image_files)";

const UNPINNED_OLDEST_FIRST: &str = "SELECT id, bytes FROM image_files \
    WHERE key NOT IN (SELECT key FROM image_pins) ORDER BY used";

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

/// The cover directory and its index.
#[derive(Debug)]
pub struct Index {
    directory: PathBuf,
    database: Arc<Database>,
    cap: u64,
}

impl Index {
    /// The index of `directory`, whose unpinned files may have `cap` bytes together.
    #[must_use]
    pub const fn new(directory: PathBuf, database: Arc<Database>, cap: u64) -> Self {
        Self {
            directory,
            database,
            cap,
        }
    }

    /// Replaces the cap.
    #[cfg(feature = "test-support")]
    pub const fn set_cap(&mut self, cap: u64) {
        self.cap = cap;
    }

    fn file(&self, row_id: i64) -> PathBuf {
        self.directory.join(row_id.to_string())
    }

    /// The stored file of `key`, marked as used. A row whose file is gone is dropped.
    #[must_use]
    pub fn find(&self, key: &str) -> Option<Stored> {
        let found = self.look_up(&self.database.connection(), key);
        found.inspect_err(logged).ok().flatten()
    }

    fn look_up(&self, connection: &Connection, key: &str) -> Result<Option<Stored>, Failure> {
        let row = row_of(connection, key)?;
        row.map_or(Ok(None), |row| self.stored(connection, row))
    }

    fn stored(
        &self,
        connection: &Connection,
        (row_id, source): (i64, String),
    ) -> Result<Option<Stored>, Failure> {
        let path = self.file(row_id);
        let present = settle(connection, row_id, &path)?;
        Ok(present.then_some(Stored { path, source }))
    }

    /// Stores a download as the file of its key, then evicts down to the cap.
    ///
    /// # Errors
    /// [`ImageError::Miss`] when the file or the row cannot be written; nothing is left.
    pub fn keep(&self, download: Download<'_>) -> Result<PathBuf, ImageError> {
        let mut connection = self.database.connection();
        let written = self.write(&mut connection, download);
        self.evict(&connection)
            .unwrap_or_else(|failure| logged(&failure));
        drop(connection);
        written.map_err(|failure| missed(&failure))
    }

    fn write(
        &self,
        connection: &mut Connection,
        download: Download<'_>,
    ) -> Result<PathBuf, Failure> {
        let transaction = connection.transaction()?;
        let old = id_of(&transaction, download.key)?;
        let path = self.file(insert(&transaction, download)?);
        write_file(&path, download.body)?;
        transaction.commit().inspect_err(|_| discard(&path))?;
        discard_old(old.map(|row_id| self.file(row_id)));
        Ok(path)
    }

    fn evict(&self, connection: &Connection) -> Result<(), Failure> {
        let sizes = unpinned(connection)?;
        let total = sizes
            .iter()
            .fold(0_u64, |sum, (_, bytes)| sum.saturating_add(*bytes));
        sizes
            .into_iter()
            .scan(total, |left, row| next_victim(left, self.cap, row))
            .try_for_each(|row_id| self.forget(connection, row_id))
    }

    fn forget(&self, connection: &Connection, row_id: i64) -> Result<(), Failure> {
        delete_row(connection, row_id)?;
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

    /// Removes the pin of one owner, and evicts what the cap no longer holds.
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
            .and_then(|_| self.evict(&connection))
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
        let row_id = id_of(connection, key)?;
        row_id.map_or(Ok(()), |row_id| self.forget(connection, row_id))
    }

    /// Removes the files of the directory that have no row.
    pub fn sweep(&self) {
        let swept = self.sweep_with(&self.database.connection());
        swept.unwrap_or_else(|failure| logged(&failure));
    }

    fn sweep_with(&self, connection: &Connection) -> Result<(), Failure> {
        let known: HashSet<PathBuf> = ids(connection)?
            .into_iter()
            .map(|row_id| self.file(row_id))
            .collect();
        discard_unknown(&known, &entries(&self.directory)?);
        Ok(())
    }
}

fn missed(failure: &Failure) -> ImageError {
    logged(failure);
    ImageError::Miss
}

fn row_of(connection: &Connection, key: &str) -> Result<Option<(i64, String)>, Failure> {
    let sql = "SELECT id, source FROM image_files WHERE key = ?1";
    let row = connection.query_row(sql, [key], pair);
    Ok(row.optional()?)
}

fn pair<A: FromSql, B: FromSql>(row: &Row<'_>) -> rusqlite::Result<(A, B)> {
    Ok((row.get(0)?, row.get(1)?))
}

fn first<T: FromSql>(row: &Row<'_>) -> rusqlite::Result<T> {
    row.get(0)
}

fn touch(connection: &Connection, row_id: i64) -> Result<(), Failure> {
    let sql = format!("UPDATE image_files SET used = {NEXT_USE} WHERE id = ?1");
    connection.execute(&sql, [row_id])?;
    Ok(())
}

/// Replaces the row of the download's key, and answers the id of the new one.
fn insert(connection: &Connection, download: Download<'_>) -> Result<i64, Failure> {
    let used: i64 = connection.query_row(&format!("SELECT {NEXT_USE}"), [], first)?;
    connection.execute("DELETE FROM image_files WHERE key = ?1", [download.key])?;
    let bytes = i64::try_from(download.body.len()).unwrap_or(i64::MAX);
    connection.execute(
        "INSERT INTO image_files (key, source, bytes, used) VALUES (?1, ?2, ?3, ?4)",
        (download.key, download.source, bytes, used),
    )?;
    Ok(connection.last_insert_rowid())
}

/// The id and size of every unpinned file, least recently used first.
fn unpinned(connection: &Connection) -> Result<Vec<(i64, u64)>, Failure> {
    let mut statement = connection.prepare(UNPINNED_OLDEST_FIRST)?;
    let rows = statement.query_map([], pair::<i64, i64>)?;
    let sizes = rows.map(|row| row.map(sized));
    Ok(sizes.collect::<Result<_, _>>()?)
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

fn ids(connection: &Connection) -> Result<Vec<i64>, Failure> {
    let mut statement = connection.prepare("SELECT id FROM image_files")?;
    let rows = statement.query_map([], first)?;
    Ok(rows.collect::<Result<_, _>>()?)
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

/// Marks the row as used, or drops it when its file is gone. Answers whether the file is there.
fn settle(connection: &Connection, row_id: i64, path: &Path) -> Result<bool, Failure> {
    if !path.is_file() {
        delete_row(connection, row_id)?;
        return Ok(false);
    }
    touch(connection, row_id)?;
    Ok(true)
}

fn id_of(connection: &Connection, key: &str) -> Result<Option<i64>, Failure> {
    let sql = "SELECT id FROM image_files WHERE key = ?1";
    let row_id = connection.query_row(sql, [key], first);
    Ok(row_id.optional()?)
}

fn is_pinned(connection: &Connection, key: &str) -> Result<bool, Failure> {
    let sql = "SELECT EXISTS (SELECT 1 FROM image_pins WHERE key = ?1)";
    Ok(connection.query_row(sql, [key], first)?)
}

fn delete_row(connection: &Connection, row_id: i64) -> Result<(), Failure> {
    connection.execute("DELETE FROM image_files WHERE id = ?1", [row_id])?;
    Ok(())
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
