//! The reads and writes over the two tables.

use gatuno_core::{BookId, ChapterId, InvalidId};
use gatuno_store::rusqlite::types::Type;
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Row};

use crate::domain::{ChapterProgress, Completion, ProgressError, ReadMark, SyncState, UserKey};

const PROGRESS: &str =
    "book_id, chapter_id, page, total_pages, completion, revision, sync_state, server_stamp";
const MARK: &str = "book_id, chapter_id, revision, sync_state, server_stamp";

/// A stored value this build cannot read is a failed read, never a default.
fn unreadable(index: usize, kind: Type) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(index, kind, Box::new(ProgressError))
}

fn number<T: TryFrom<i64>>(index: usize, value: i64) -> rusqlite::Result<T> {
    T::try_from(value).map_err(|_| unreadable(index, Type::Integer))
}

fn book(row: &Row<'_>, index: usize) -> rusqlite::Result<BookId> {
    let text: String = row.get(index)?;
    BookId::new(&text).map_err(|_: InvalidId| unreadable(index, Type::Text))
}

fn chapter(row: &Row<'_>, index: usize) -> rusqlite::Result<ChapterId> {
    let text: String = row.get(index)?;
    ChapterId::new(&text).map_err(|_: InvalidId| unreadable(index, Type::Text))
}

fn sync_state(row: &Row<'_>, index: usize) -> rusqlite::Result<SyncState> {
    let text: String = row.get(index)?;
    SyncState::from_name(&text).ok_or_else(|| unreadable(index, Type::Text))
}

fn progress_row(row: &Row<'_>) -> rusqlite::Result<ChapterProgress> {
    let completion: String = row.get(4)?;
    let total: Option<i64> = row.get(3)?;
    Ok(ChapterProgress {
        book: book(row, 0)?,
        chapter: chapter(row, 1)?,
        page: number(2, row.get(2)?)?,
        total_pages: total.map(|value| number(3, value)).transpose()?,
        completion: Completion::from_name(&completion).ok_or_else(|| unreadable(4, Type::Text))?,
        revision: number(5, row.get(5)?)?,
        sync: sync_state(row, 6)?,
        server_stamp: row.get(7)?,
    })
}

fn mark_row(row: &Row<'_>) -> rusqlite::Result<ReadMark> {
    Ok(ReadMark {
        book: book(row, 0)?,
        chapter: chapter(row, 1)?,
        revision: number(2, row.get(2)?)?,
        sync: sync_state(row, 3)?,
        server_stamp: row.get(4)?,
    })
}

fn signed(value: u64) -> i64 {
    i64::try_from(value).unwrap_or(i64::MAX)
}

pub(super) fn find(
    connection: &Connection,
    user: &UserKey,
    chapter: &ChapterId,
) -> rusqlite::Result<Option<ChapterProgress>> {
    let sql =
        format!("SELECT {PROGRESS} FROM progress_entries WHERE user_key = ?1 AND chapter_id = ?2");
    connection
        .query_row(&sql, (user.as_text(), chapter.as_str()), progress_row)
        .optional()
}

/// Stores the row and moves it to the front of the recent order.
pub(super) fn put(
    connection: &Connection,
    user: &UserKey,
    row: &ChapterProgress,
) -> rusqlite::Result<()> {
    let sql = "INSERT OR REPLACE INTO progress_entries \
        (user_key, chapter_id, book_id, page, total_pages, completion, revision, sync_state, \
         server_stamp, sequence) \
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, \
         (SELECT COALESCE(MAX(sequence), 0) + 1 FROM progress_entries))";
    connection
        .execute(
            sql,
            (
                user.as_text(),
                row.chapter.as_str(),
                row.book.as_str(),
                i64::from(row.page),
                row.total_pages.map(i64::from),
                row.completion.name(),
                signed(row.revision),
                row.sync.name(),
                row.server_stamp.as_deref(),
            ),
        )
        .map(drop)
}

pub(super) fn of_book(
    connection: &Connection,
    user: &UserKey,
    book: &BookId,
) -> rusqlite::Result<Vec<ChapterProgress>> {
    let sql = format!(
        "SELECT {PROGRESS} FROM progress_entries WHERE user_key = ?1 AND book_id = ?2 \
         ORDER BY sequence DESC"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map((user.as_text(), book.as_str()), progress_row)?;
    rows.collect()
}

pub(super) fn recent(
    connection: &Connection,
    user: &UserKey,
    limit: usize,
) -> rusqlite::Result<Vec<BookId>> {
    let sql = "SELECT book_id FROM progress_entries WHERE user_key = ?1 \
               GROUP BY book_id ORDER BY MAX(sequence) DESC LIMIT ?2";
    let mut statement = connection.prepare(sql)?;
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let rows = statement.query_map((user.as_text(), limit), |row| book(row, 0))?;
    rows.collect()
}

pub(super) fn unsynced(
    connection: &Connection,
    user: &UserKey,
) -> rusqlite::Result<Vec<ChapterProgress>> {
    let sql = format!(
        "SELECT {PROGRESS} FROM progress_entries WHERE user_key = ?1 AND sync_state = 'unsynced' \
         AND user_key <> ?2 ORDER BY sequence"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map((user.as_text(), UserKey::Guest.as_text()), progress_row)?;
    rows.collect()
}

pub(super) fn find_mark(
    connection: &Connection,
    user: &UserKey,
    chapter: &ChapterId,
) -> rusqlite::Result<Option<ReadMark>> {
    let sql =
        format!("SELECT {MARK} FROM progress_read_marks WHERE user_key = ?1 AND chapter_id = ?2");
    connection
        .query_row(&sql, (user.as_text(), chapter.as_str()), mark_row)
        .optional()
}

pub(super) fn put_mark(
    connection: &Connection,
    user: &UserKey,
    mark: &ReadMark,
) -> rusqlite::Result<()> {
    let sql = "INSERT OR REPLACE INTO progress_read_marks \
        (user_key, chapter_id, book_id, revision, sync_state, server_stamp) \
        VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
    connection
        .execute(
            sql,
            (
                user.as_text(),
                mark.chapter.as_str(),
                mark.book.as_str(),
                signed(mark.revision),
                mark.sync.name(),
                mark.server_stamp.as_deref(),
            ),
        )
        .map(drop)
}

/// Deletes the mark when it is the one given and waits for no push. How many rows that is.
pub(super) fn delete_sent_mark(
    connection: &Connection,
    user: &UserKey,
    mark: &ReadMark,
) -> rusqlite::Result<usize> {
    connection.execute(
        "DELETE FROM progress_read_marks WHERE user_key = ?1 AND chapter_id = ?2 \
         AND revision = ?3 AND sync_state = 'synced'",
        (user.as_text(), mark.chapter.as_str(), signed(mark.revision)),
    )
}

pub(super) fn marks_of_book(
    connection: &Connection,
    user: &UserKey,
    book: &BookId,
) -> rusqlite::Result<Vec<ReadMark>> {
    let sql = format!(
        "SELECT {MARK} FROM progress_read_marks WHERE user_key = ?1 AND book_id = ?2 \
         ORDER BY chapter_id"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map((user.as_text(), book.as_str()), mark_row)?;
    rows.collect()
}

pub(super) fn unsynced_marks(
    connection: &Connection,
    user: &UserKey,
) -> rusqlite::Result<Vec<ReadMark>> {
    let sql = format!(
        "SELECT {MARK} FROM progress_read_marks WHERE user_key = ?1 AND sync_state = 'unsynced' \
         AND user_key <> ?2 ORDER BY chapter_id"
    );
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map((user.as_text(), UserKey::Guest.as_text()), mark_row)?;
    rows.collect()
}
