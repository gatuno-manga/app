//! The one transaction that stores a pull: rows, adoption and cursor, all or nothing.

use gatuno_store::rusqlite::{self, Connection};

use super::rows;
use crate::domain::{
    ChapterProgress, ChapterRef, Merge, Pull, PulledRow, ReadMark, UserKey, adopted, merge,
};

/// Applies a pull for the account `user`. Says whether a row or a mark changed.
pub(super) fn apply(
    connection: &Connection,
    user: &UserKey,
    fetched: &Pull,
) -> rusqlite::Result<bool> {
    let transaction = connection.unchecked_transaction()?;
    let mut changed = false;
    // The oldest first, so that the recent order of the rows follows the one of the server.
    let mut pulled: Vec<&PulledRow> = fetched.answer.rows.iter().collect();
    pulled.sort_by(|one, other| one.stamp.as_str().cmp(other.stamp.as_str()));
    for row in pulled {
        changed |= store(&transaction, user, row)?;
    }
    changed |= adopt(&transaction, user)?;
    // Another pull that stored meanwhile moved the cursor: its place stays.
    if let Some(next) = &fetched.answer.cursor
        && rows::cursor(&transaction, user)? == fetched.since
    {
        rows::put_cursor(&transaction, user, next)?;
    }
    transaction.commit()?;
    Ok(changed)
}

fn store(connection: &Connection, user: &UserKey, pulled: &PulledRow) -> rusqlite::Result<bool> {
    let chapter = &pulled.chapter;
    let local = rows::find_own(connection, user, chapter)?;
    let deleted = rows::deleted_stamp(connection, user, chapter)?;
    match merge(local.as_ref(), deleted.as_deref(), pulled) {
        Merge::Keep => Ok(false),
        Merge::Store(row) => {
            rows::put(connection, user, &row)?;
            rows::forget_deleted(connection, user, chapter)?;
            Ok(true)
        }
        Merge::Remove(stamp) => {
            rows::put_deleted(connection, (user, chapter), stamp.as_str())?;
            rows::remove(connection, user, chapter)
        }
    }
}

/// Gives the guest's rows to the account where it has none, and every read mark; drops the rest.
fn adopt(connection: &Connection, user: &UserKey) -> rusqlite::Result<bool> {
    let guest_rows = rows::guest_rows(connection)?;
    let guest_marks = rows::guest_marks(connection)?;
    for guest in &guest_rows {
        adopt_row(connection, user, guest)?;
    }
    for guest in &guest_marks {
        adopt_mark(connection, user, guest)?;
    }
    rows::drop_guest(connection)?;
    Ok(!guest_rows.is_empty() || !guest_marks.is_empty())
}

/// A chapter the account has a row of, a deleted one included, keeps it.
fn adopt_row(
    connection: &Connection,
    user: &UserKey,
    guest: &ChapterProgress,
) -> rusqlite::Result<()> {
    let chapter = &guest.chapter;
    let taken = rows::find_own(connection, user, chapter)?.is_some()
        || rows::deleted_stamp(connection, user, chapter)?.is_some();
    let row = adopted(guest).filter(|_| !taken);
    row.map_or_else(|| Ok(()), |row| rows::move_to(connection, user, &row))
}

fn adopt_mark(connection: &Connection, user: &UserKey, guest: &ReadMark) -> rusqlite::Result<()> {
    let own = rows::find_mark(connection, user, &guest.chapter)?;
    let chapter = ChapterRef {
        book: guest.book.clone(),
        chapter: guest.chapter.clone(),
    };
    rows::put_mark(connection, user, &ReadMark::after(own.as_ref(), &chapter))
}
