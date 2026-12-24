//! The files of a store and their rows: the one implementation the cover store and the page
//! cache share. Each call holds the database lock from its first statement to its last file
//! operation, so eviction never meets a half-written file.

use std::collections::HashSet;
use std::fs::{File, create_dir_all, metadata, read_dir, remove_file, rename, write};
use std::io::{Error as FileError, ErrorKind, Read};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_store::Database;
use gatuno_store::rusqlite::types::FromSql;
use gatuno_store::rusqlite::{self, CachedStatement, Connection, OptionalExtension, Params, Row};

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
    /// Whether its files can be pinned.
    pub pinning: Pinning,
}

/// Whether the files of a store can be pinned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pinning {
    /// Owners pin a file by its key. A pinned file is neither evicted nor counted.
    ByOwners,
    /// No file is ever pinned, so an eviction reads no pin. [`Index::pin`] is not for such a
    /// store: its eviction does not look at the pin.
    Never,
}

impl Pinning {
    /// The statement that walks the files an eviction may remove.
    const fn oldest(self) -> Statement {
        match self {
            Self::ByOwners => Statement::OldestUnpinned,
            Self::Never => Statement::Oldest,
        }
    }
}

/// The directory of a store and its index.
#[derive(Debug)]
pub struct Index {
    shelf: Shelf,
    database: Arc<Database>,
    bound: Bound,
    /// The keys whose file was dropped once as undecodable, so a file the server really serves
    /// broken is downloaded once more and not in a loop. Kept for the life of the process.
    undecodable: Mutex<HashSet<String>>,
}

impl Index {
    /// The index of `shelf`, whose unpinned files may have `bound` bytes together.
    #[must_use]
    pub fn new(shelf: Shelf, database: Arc<Database>, bound: Bound) -> Self {
        Self {
            shelf,
            database,
            bound,
            undecodable: Mutex::default(),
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
            pinning: self.shelf.pinning,
        }
    }

    /// The stored file of `key`, marked as used. A row whose file is gone, has not the bytes
    /// the row says, or starts with zeros, is dropped with what is left of the file.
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

    /// Whether the file of a row is there with the bytes the row says, and does not start with
    /// zeros.
    ///
    /// The file is written and renamed with no `fsync`, and the row is committed after it, so a
    /// power loss can leave the row of a file that is empty or cut short. The length tells:
    /// such a file is a miss, as a file that is gone is. A file of the right length whose
    /// blocks were never written reads as zeros, and no image starts with a zero run, so a
    /// zeroed head is a miss too. Bad blocks further in only show to a decoder: see
    /// [`Index::forget_undecodable`].
    fn is_whole(&self, entry: Entry) -> bool {
        let path = self.file(entry.row_id);
        let sized = metadata(&path)
            .is_ok_and(|file| file.is_file() && i64::try_from(file.len()) == Ok(entry.bytes));
        sized && !zeroed_head(&path)
    }

    /// Drops the row of `key` and its file because a decoder could not read `file`, the file
    /// the store answered for it, so the next request downloads it.
    ///
    /// The report is for that file: when the row is gone, or a newer download replaced the
    /// file, the report is stale and does nothing, and it spends nothing. A report that drops
    /// a row does so once per key for the life of the process, and is not cleared by a
    /// re-download, since a good one cannot be told from a broken one here: a file the server
    /// really serves broken is not downloaded in a loop, so a second report keeps what is there.
    pub fn forget_undecodable(&self, key: &str, file: &Path) {
        let dropped = self.drop_undecodable(&self.database.connection(), (key, file));
        dropped.unwrap_or_else(|failure| logged(&failure));
    }

    fn drop_undecodable(
        &self,
        connection: &Connection,
        (key, file): (&str, &Path),
    ) -> Result<(), Failure> {
        let entry = self.rows(connection).entry_of(key)?;
        let reported = entry.filter(|entry| self.file(entry.row_id) == file);
        let first = reported.filter(|_| self.first_report(key));
        first.map_or(Ok(()), |entry| self.forget(connection, entry.row_id))
    }

    /// Notes the report of `key`; whether it is the first.
    fn first_report(&self, key: &str) -> bool {
        let mut reported = self
            .undecodable
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        reported.insert(key.to_owned())
    }

    /// Drops the row of `key` when its file is gone, has not the bytes the row says, or starts
    /// with zeros, with what is left of the file, so the next request downloads it. A whole
    /// file is kept, and so is its place in the recency order.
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
        let old = rows.entry_of(download.key)?.map(|old| old.row_id);
        let row_id = rows.insert(download, old)?;
        let path = self.file(row_id);
        write_file(&path, download.body)?;
        transaction.commit().inspect_err(|_| discard(&path))?;
        discard_old(old.map(|old_id| self.file(old_id)));
        Ok(row_id)
    }

    /// Removes unpinned files, least recently used first, until the rest is within the bound
    /// of this moment. The row `spared`, the one just written, counts but is never removed.
    ///
    /// It reads the running total, the pinned files when the store has pins and the total is
    /// over the bound, and the files it removes: never the whole table (#668).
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
        let pinned = self
            .rows(&self.database.connection())
            .change(Statement::Pin, (key, owner));
        pinned.map_err(|failure| storage(&failure))
    }

    /// Removes the pin of one owner, and evicts what the bound no longer holds.
    ///
    /// # Errors
    /// [`CoverError::Storage`].
    pub fn unpin(&self, key: &str, owner: &str) -> Result<(), CoverError> {
        let released = self.release(&self.database.connection(), (key, owner));
        released.map_err(|failure| storage(&failure))
    }

    fn release(&self, connection: &Connection, pin: (&str, &str)) -> Result<(), Failure> {
        self.rows(connection).change(Statement::Unpin, pin)?;
        self.evict(connection, None)
    }

    /// Removes an unpinned file and its row.
    ///
    /// # Errors
    /// [`CoverError::Pinned`] and [`CoverError::Storage`].
    pub fn remove(&self, key: &str) -> Result<(), CoverError> {
        let connection = self.database.connection();
        let pinned = self.rows(&connection).is_pinned(key);
        let pinned = pinned.map_err(|failure| storage(&failure))?;
        (!pinned).then_some(()).ok_or(CoverError::Pinned)?;
        let removed = self.delete(&connection, key);
        drop(connection);
        removed.map_err(|failure| storage(&failure))
    }

    fn delete(&self, connection: &Connection, key: &str) -> Result<(), Failure> {
        let entry = self.rows(connection).entry_of(key)?;
        entry.map_or(Ok(()), |entry| self.forget(connection, entry.row_id))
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
    pinning: Pinning,
}

impl<'lock> Rows<'lock> {
    /// The compiled statement, from the cache of the connection: a hit and a write compile
    /// nothing after their first time.
    fn prepared(self, statement: Statement) -> Result<CachedStatement<'lock>, Failure> {
        let sql = statement.text(self.table);
        Ok(self.connection.prepare_cached(&sql)?)
    }

    fn change<P: Params>(self, statement: Statement, params: P) -> Result<(), Failure> {
        self.prepared(statement)?.execute(params)?;
        Ok(())
    }

    fn row_of(self, key: &str) -> Result<Option<(Entry, String)>, Failure> {
        let mut statement = self.prepared(Statement::RowOf)?;
        Ok(statement.query_row([key], with_source).optional()?)
    }

    fn entry_of(self, key: &str) -> Result<Option<Entry>, Failure> {
        Ok(self.row_of(key)?.map(|(entry, _)| entry))
    }

    fn touch(self, row_id: i64) -> Result<(), Failure> {
        self.change(Statement::Touch, [row_id])
    }

    /// Replaces the row `old` of the download's key, and answers the id of the new one.
    fn insert(self, download: Download<'_>, old: Option<i64>) -> Result<i64, Failure> {
        let used = self.number(Statement::NextUse)?;
        old.map_or(Ok(()), |old| self.delete_row(old))?;
        let bytes = i64::try_from(download.body.len()).unwrap_or(i64::MAX);
        let row = (download.key, download.source, bytes, used);
        self.change(Statement::Insert, row)?;
        Ok(self.connection.last_insert_rowid())
    }

    /// The bytes the unpinned files have over `cap`, 0 when they are within it.
    ///
    /// The pinned files are summed only when the store has pins and its total is over the
    /// cap, by the pins and not by the files.
    fn excess(self, cap: u64) -> Result<u64, Failure> {
        let total = self.total()?;
        let pinned = (total > cap && self.pinning == Pinning::ByOwners)
            .then(|| self.number(Statement::PinnedBytes));
        let pinned = pinned.transpose()?.map_or(0, unsigned);
        Ok(total.saturating_sub(pinned).saturating_sub(cap))
    }

    /// The bytes of every file of the table: the row the triggers of the migration set keep.
    /// When the row is not there, the triggers have nothing to add to, so the files are
    /// counted and the row is written again.
    fn total(self) -> Result<u64, Failure> {
        let mut statement = self.prepared(Statement::Total)?;
        let kept: Option<i64> = statement.query_row([], first).optional()?;
        drop(statement);
        let bytes = kept.map_or_else(|| self.number(Statement::Recount), Ok)?;
        Ok(unsigned(bytes))
    }

    /// The one number a statement with no parameter answers.
    fn number(self, statement: Statement) -> Result<i64, Failure> {
        Ok(self.prepared(statement)?.query_row([], first)?)
    }

    /// The files that free `excess` bytes, least recently used first, without `spared` and
    /// without the pinned ones. The statement is stepped along the recency index and left at
    /// the first file that need not go, so it reads the files it answers and the pinned ones
    /// among them.
    fn oldest_unpinned(self, spared: Option<i64>, excess: u64) -> Result<Vec<i64>, Failure> {
        let mut statement = self.prepared(self.pinning.oldest())?;
        let rows = statement.query_map([], pair::<i64, i64>)?;
        let victims = rows
            .filter(|row| !matches!(row, Ok((row_id, _)) if Some(*row_id) == spared))
            .scan(excess, |left, row| next_victim(left, row).transpose());
        Ok(victims.collect::<Result<_, _>>()?)
    }

    fn ids(self) -> Result<Vec<i64>, Failure> {
        let mut statement = self.prepared(Statement::Ids)?;
        let rows = statement.query_map([], first)?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn delete_row(self, row_id: i64) -> Result<(), Failure> {
        self.change(Statement::DeleteRow, [row_id])
    }

    fn is_pinned(self, key: &str) -> Result<bool, Failure> {
        Ok(self
            .prepared(Statement::IsPinned)?
            .query_row([key], first)?)
    }
}

/// Declares the statements of a store, each with the name a test knows it by and its text,
/// where `<table>` stands for the table of the store. The index has no other SQL, so the
/// list a test asks `SQLite` to plan cannot miss one.
macro_rules! statements {
    ($($variant:ident: $name:literal => $sql:literal,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        enum Statement {
            $($variant,)*
        }

        impl Statement {
            #[cfg(feature = "test-support")]
            const ALL: &'static [Self] = &[$(Self::$variant,)*];

            #[cfg(feature = "test-support")]
            const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $name,)*
                }
            }

            const fn template(self) -> &'static str {
                match self {
                    $(Self::$variant => $sql,)*
                }
            }
        }
    };
}

statements! {
    RowOf: "row of a key" => "SELECT id, bytes, source FROM <table> WHERE key = ?1",
    // The next value of the recency order is a counter, so it does not depend on the clock;
    // the index on `used` makes its maximum one seek.
    Touch: "touch" =>
        "UPDATE <table> SET used = (SELECT COALESCE(MAX(used), 0) + 1 FROM <table>) WHERE id = ?1",
    NextUse: "next use" => "SELECT (SELECT COALESCE(MAX(used), 0) + 1 FROM <table>)",
    Insert: "insert" => "INSERT INTO <table> (key, source, bytes, used) VALUES (?1, ?2, ?3, ?4)",
    DeleteRow: "delete by id" => "DELETE FROM <table> WHERE id = ?1",
    Total: "total" => "SELECT bytes FROM image_totals WHERE store = '<table>'",
    // Reads every row: only when the row of the total is not there.
    Recount: "recount" =>
        "INSERT OR REPLACE INTO image_totals (store, bytes) \
         SELECT '<table>', COALESCE(SUM(bytes), 0) FROM <table> RETURNING bytes",
    // A walk of the pins, and one seek by key for each.
    PinnedBytes: "pinned bytes" =>
        "SELECT COALESCE(SUM(bytes), 0) FROM <table> WHERE key IN (SELECT key FROM image_pins)",
    Oldest: "oldest" => "SELECT id, bytes FROM <table> ORDER BY used",
    OldestUnpinned: "oldest unpinned" =>
        "SELECT id, bytes FROM <table> WHERE NOT EXISTS \
         (SELECT 1 FROM image_pins WHERE image_pins.key = <table>.key) ORDER BY used",
    // Reads every row: the sweep at build.
    Ids: "ids" => "SELECT id FROM <table>",
    Pin: "pin" => "INSERT OR IGNORE INTO image_pins (key, owner) VALUES (?1, ?2)",
    Unpin: "unpin" => "DELETE FROM image_pins WHERE key = ?1 AND owner = ?2",
    IsPinned: "is pinned" => "SELECT EXISTS (SELECT 1 FROM image_pins WHERE key = ?1)",
}

impl Statement {
    fn text(self, table: &str) -> String {
        self.template().replace("<table>", table)
    }

    /// Whether a store with `pinning` runs the statement.
    #[cfg(feature = "test-support")]
    const fn runs(self, pinning: Pinning) -> bool {
        match pinning {
            Pinning::ByOwners => !matches!(self, Self::Oldest),
            Pinning::Never => !self.reads_pins(),
        }
    }

    #[cfg(feature = "test-support")]
    const fn reads_pins(self) -> bool {
        matches!(
            self,
            Self::PinnedBytes | Self::OldestUnpinned | Self::Pin | Self::Unpin | Self::IsPinned
        )
    }
}

/// Every statement a store over `table` with `pinning` runs, each with its name, so a test
/// can ask `SQLite` for their plans.
#[cfg(feature = "test-support")]
#[must_use]
pub fn statements(table: &str, pinning: Pinning) -> Vec<(&'static str, String)> {
    let run = Statement::ALL
        .iter()
        .filter(|statement| statement.runs(pinning));
    run.map(|statement| (statement.name(), statement.text(table)))
        .collect()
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

/// The bytes of a number of the store, which is never below 0.
fn unsigned(bytes: i64) -> u64 {
    u64::try_from(bytes).unwrap_or(0)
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
    *left = left.saturating_sub(unsigned(bytes));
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

/// Writes under another name and renames, so no reader sees half a file.
fn write_file(path: &Path, body: &[u8]) -> Result<(), FileError> {
    let partial = path.with_extension("part");
    path.parent().map_or(Ok(()), create_dir_all)?;
    write(&partial, body)
        .and_then(|()| rename(&partial, path))
        .inspect_err(|_| discard(&partial))
}

/// Whether the file starts with a run of zeros, which no image does. An unreadable file does
/// not: the length check owns that case.
fn zeroed_head(path: &Path) -> bool {
    let read = File::open(path).and_then(|mut file| {
        let size = file.metadata()?.len().min(16);
        let mut head = vec![0_u8; usize::try_from(size).unwrap_or(16)];
        file.read_exact(&mut head).map(|()| head)
    });
    read.is_ok_and(|head| !head.is_empty() && head.iter().all(|byte| *byte == 0))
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
