//! The reads and writes over the tables.
//!
//! What a signed-in user reads of a chapter's position is their own row or, until a pull adopts
//! or drops it, the guest's: see [`visible`]. A pull itself reads the own rows only.

use gatuno_core::{BookId, ChapterId, InvalidId};
use gatuno_store::rusqlite::types::Type;
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Row};

use super::schema::{NEXT_SEQUENCE, NOW};
use crate::domain::{
    ChapterProgress, Completion, MAX_REFUSALS, ProgressError, ReadMark, SyncState, Unanswered,
    UserKey,
};

pub(super) const PROGRESS: &str =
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

pub(super) fn progress_row(row: &Row<'_>) -> rusqlite::Result<ChapterProgress> {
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

/// The rows of `progress_entries` (as `entry`) that the user `?1` reads: their own, and a guest
/// row that the first pull could adopt, which is an unsynced one for a chapter where the account
/// has neither a row nor a deleted one. The guest reads every guest row as their own.
pub(super) fn visible() -> String {
    format!(
        "(entry.user_key = ?1 OR (entry.user_key = '{guest}' AND entry.sync_state = 'unsynced' \
         AND NOT EXISTS (SELECT 1 FROM progress_entries AS own \
           WHERE own.user_key = ?1 AND own.chapter_id = entry.chapter_id) \
         AND NOT EXISTS (SELECT 1 FROM progress_deleted AS gone \
           WHERE gone.user_key = ?1 AND gone.chapter_id = entry.chapter_id)))",
        guest = UserKey::Guest.as_text()
    )
}

pub(super) fn find(
    connection: &Connection,
    user: &UserKey,
    chapter: &ChapterId,
) -> rusqlite::Result<Option<ChapterProgress>> {
    let sql = format!(
        "SELECT {PROGRESS} FROM progress_entries AS entry WHERE {} AND chapter_id = ?2",
        visible()
    );
    connection
        .query_row(&sql, (user.as_text(), chapter.as_str()), progress_row)
        .optional()
}

/// The user's own row of a chapter, never a guest's.
pub(super) fn find_own(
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

/// Where the read time of a stored row comes from.
#[derive(Debug, Clone, Copy)]
pub(super) enum ReadAt {
    /// A save on this device: the device's time now.
    Now,
    /// A row of the server: its stamp.
    Stamp,
}

fn insert(read_at: ReadAt) -> String {
    let read_at = match read_at {
        ReadAt::Now => NOW,
        ReadAt::Stamp => "CAST(ROUND((julianday(?9) - 2440587.5) * 86400000) AS INTEGER)",
    };
    format!(
        "INSERT OR REPLACE INTO progress_entries \
         (user_key, chapter_id, book_id, page, total_pages, completion, revision, sync_state, \
          server_stamp, sequence, read_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ({NEXT_SEQUENCE}), {read_at})"
    )
}

/// Stores the row and moves it to the front of the recent order.
pub(super) fn put(
    connection: &Connection,
    user: &UserKey,
    (row, read_at): (&ChapterProgress, ReadAt),
) -> rusqlite::Result<()> {
    let sql = insert(read_at);
    connection
        .execute(
            &sql,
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
        "SELECT {PROGRESS} FROM progress_entries AS entry WHERE {} AND book_id = ?2 \
         ORDER BY sequence DESC",
        visible()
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
    let sql = format!(
        "SELECT book_id FROM progress_entries AS entry WHERE {} \
         GROUP BY book_id ORDER BY MAX(sequence) DESC LIMIT ?2",
        visible()
    );
    let mut statement = connection.prepare(&sql)?;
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

/// Every row of the guest, in the order they were saved, the ones no pull adopts included.
pub(super) fn guest_rows(connection: &Connection) -> rusqlite::Result<Vec<ChapterProgress>> {
    let sql =
        format!("SELECT {PROGRESS} FROM progress_entries WHERE user_key = ?1 ORDER BY sequence");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([UserKey::Guest.as_text()], progress_row)?;
    rows.collect()
}

pub(super) fn guest_marks(connection: &Connection) -> rusqlite::Result<Vec<ReadMark>> {
    let sql = format!("SELECT {MARK} FROM progress_read_marks WHERE user_key = ?1");
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([UserKey::Guest.as_text()], mark_row)?;
    rows.collect()
}

pub(super) fn drop_guest(connection: &Connection) -> rusqlite::Result<()> {
    let guest = [UserKey::Guest.as_text()];
    connection.execute("DELETE FROM progress_entries WHERE user_key = ?1", guest)?;
    connection.execute("DELETE FROM progress_read_marks WHERE user_key = ?1", guest)?;
    Ok(())
}

/// Gives an adopted row to the account at the place it had in the recent order.
pub(super) fn move_to(
    connection: &Connection,
    user: &UserKey,
    row: &ChapterProgress,
) -> rusqlite::Result<()> {
    let sql = "UPDATE progress_entries SET user_key = ?1, server_stamp = ?2 \
               WHERE user_key = ?3 AND chapter_id = ?4";
    let values = (
        user.as_text(),
        row.server_stamp.as_deref(),
        UserKey::Guest.as_text(),
        row.chapter.as_str(),
    );
    connection.execute(sql, values).map(drop)
}

/// Removes the user's row of a chapter.
pub(super) fn remove(
    connection: &Connection,
    user: &UserKey,
    chapter: &ChapterId,
) -> rusqlite::Result<bool> {
    let sql = "DELETE FROM progress_entries WHERE user_key = ?1 AND chapter_id = ?2";
    let removed = connection.execute(sql, (user.as_text(), chapter.as_str()))?;
    Ok(removed > 0)
}

/// The stamp a delete of the chapter left, when the user has no row since.
pub(super) fn deleted_stamp(
    connection: &Connection,
    user: &UserKey,
    chapter: &ChapterId,
) -> rusqlite::Result<Option<String>> {
    let sql = "SELECT server_stamp FROM progress_deleted WHERE user_key = ?1 AND chapter_id = ?2";
    connection
        .query_row(sql, (user.as_text(), chapter.as_str()), |row| row.get(0))
        .optional()
}

pub(super) fn put_deleted(
    connection: &Connection,
    (user, chapter): (&UserKey, &ChapterId),
    stamp: &str,
) -> rusqlite::Result<()> {
    let sql = "INSERT OR REPLACE INTO progress_deleted (user_key, chapter_id, server_stamp) \
               VALUES (?1, ?2, ?3)";
    connection
        .execute(sql, (user.as_text(), chapter.as_str(), stamp))
        .map(drop)
}

pub(super) fn forget_deleted(
    connection: &Connection,
    user: &UserKey,
    chapter: &ChapterId,
) -> rusqlite::Result<()> {
    let sql = "DELETE FROM progress_deleted WHERE user_key = ?1 AND chapter_id = ?2";
    connection
        .execute(sql, (user.as_text(), chapter.as_str()))
        .map(drop)
}

pub(super) fn cursor(connection: &Connection, user: &UserKey) -> rusqlite::Result<Option<String>> {
    let sql = "SELECT cursor FROM progress_cursors WHERE user_key = ?1";
    connection
        .query_row(sql, [user.as_text()], |row| row.get(0))
        .optional()
}

pub(super) fn put_cursor(
    connection: &Connection,
    user: &UserKey,
    cursor: &str,
) -> rusqlite::Result<()> {
    let sql = "INSERT OR REPLACE INTO progress_cursors (user_key, cursor) VALUES (?1, ?2)";
    connection.execute(sql, (user.as_text(), cursor)).map(drop)
}

/// Writes the base, the state and the total of a row the server answered for, leaving its place
/// in the recent order. A row that is synced now was taken after `asked` list requests.
pub(super) fn acknowledge(
    connection: &Connection,
    user: &UserKey,
    (row, asked): (&ChapterProgress, u64),
) -> rusqlite::Result<()> {
    let sql = "UPDATE progress_entries SET server_stamp = ?3, sync_state = ?4, total_pages = ?5, \
               sent = ?6, completion = ?7 WHERE user_key = ?1 AND chapter_id = ?2";
    let sent = (row.sync == SyncState::Synced).then(|| signed(asked));
    let values = (
        user.as_text(),
        row.chapter.as_str(),
        row.server_stamp.as_deref(),
        row.sync.name(),
        row.total_pages.map(i64::from),
        sent,
        row.completion.name(),
    );
    connection.execute(sql, values).map(drop)
}

/// Notes the content of a push of `row`. `false` when that revision was noted before.
pub(super) fn note_sent(
    connection: &Connection,
    user: &UserKey,
    row: &ChapterProgress,
) -> rusqlite::Result<bool> {
    let push = Unanswered::of(row);
    let sql = "INSERT OR IGNORE INTO progress_sent \
               (user_key, chapter_id, revision, page, total_pages, completion) \
               VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
    let values = (
        user.as_text(),
        row.chapter.as_str(),
        signed(push.revision),
        i64::from(push.page),
        push.total_pages.map(i64::from),
        push.completion.name(),
    );
    Ok(connection.execute(sql, values)? > 0)
}

/// The pushes of the chapter that got no answer.
pub(super) fn unanswered(
    connection: &Connection,
    user: &UserKey,
    chapter: &ChapterId,
) -> rusqlite::Result<Vec<Unanswered>> {
    let sql = "SELECT page, total_pages, completion, revision FROM progress_sent \
               WHERE user_key = ?1 AND chapter_id = ?2 ORDER BY revision DESC";
    let mut statement = connection.prepare(sql)?;
    let rows = statement.query_map((user.as_text(), chapter.as_str()), |row| {
        let total: Option<i64> = row.get(1)?;
        let completion: String = row.get(2)?;
        Ok(Unanswered {
            page: number(0, row.get(0)?)?,
            total_pages: total.map(|value| number(1, value)).transpose()?,
            completion: Completion::from_name(&completion)
                .ok_or_else(|| unreadable(2, Type::Text))?,
            revision: number(3, row.get(3)?)?,
        })
    })?;
    rows.collect()
}

pub(super) fn forget_sent(
    connection: &Connection,
    user: &UserKey,
    chapter: &ChapterId,
) -> rusqlite::Result<()> {
    let sql = "DELETE FROM progress_sent WHERE user_key = ?1 AND chapter_id = ?2";
    connection
        .execute(sql, (user.as_text(), chapter.as_str()))
        .map(drop)
}

pub(super) fn forget_push(
    connection: &Connection,
    user: &UserKey,
    (chapter, revision): (&ChapterId, u64),
) -> rusqlite::Result<()> {
    let sql = "DELETE FROM progress_sent WHERE user_key = ?1 AND chapter_id = ?2 AND revision = ?3";
    let values = (user.as_text(), chapter.as_str(), signed(revision));
    connection.execute(sql, values).map(drop)
}

/// The marks of [`unsynced_marks`] that are still sent.
pub(super) fn sendable_marks(
    connection: &Connection,
    user: &UserKey,
) -> rusqlite::Result<Vec<ReadMark>> {
    let sql = format!(
        "SELECT {MARK} FROM progress_read_marks WHERE user_key = ?1 AND sync_state = 'unsynced' \
         AND user_key <> ?2 AND refusals < ?3 ORDER BY chapter_id"
    );
    let mut statement = connection.prepare(&sql)?;
    let values = (user.as_text(), UserKey::Guest.as_text(), MAX_REFUSALS);
    let rows = statement.query_map(values, mark_row)?;
    rows.collect()
}

/// The values of a mark that is still as it was sent.
const AS_SENT: &str =
    "user_key = ?1 AND chapter_id = ?2 AND revision = ?3 AND sync_state = 'unsynced'";

pub(super) fn mark_sent(
    connection: &Connection,
    user: &UserKey,
    (mark, asked): (&ReadMark, u64),
) -> rusqlite::Result<usize> {
    let sql =
        format!("UPDATE progress_read_marks SET sync_state = 'synced', sent = ?4 WHERE {AS_SENT}");
    let values = (
        user.as_text(),
        mark.chapter.as_str(),
        signed(mark.revision),
        signed(asked),
    );
    connection.execute(&sql, values)
}

pub(super) fn mark_refused(
    connection: &Connection,
    user: &UserKey,
    mark: &ReadMark,
) -> rusqlite::Result<usize> {
    let sql = format!("UPDATE progress_read_marks SET refusals = refusals + 1 WHERE {AS_SENT}");
    let values = (user.as_text(), mark.chapter.as_str(), signed(mark.revision));
    connection.execute(&sql, values)
}

pub(super) fn mark_dropped(
    connection: &Connection,
    user: &UserKey,
    mark: &ReadMark,
) -> rusqlite::Result<usize> {
    let sql = format!("DELETE FROM progress_read_marks WHERE {AS_SENT}");
    let values = (user.as_text(), mark.chapter.as_str(), signed(mark.revision));
    connection.execute(&sql, values)
}
