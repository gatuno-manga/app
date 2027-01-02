//! The positions of many books, in one read of the store: the local rows and marks, and what
//! `content` cached of the books, all under one lock of the connection.

use std::collections::HashMap;

use gatuno_content::CachedStanding;
use gatuno_core::{BookId, ChapterId, UserId};
use gatuno_store::rusqlite::{self, Connection, Row};

use super::store::{StoredProgress, failed};
use crate::domain::{BookPosition, Known, Local, PositionStore, ProgressError, SyncState, UserKey};

/// A local row with its book; `None` for one this build cannot read, which says nothing.
fn local_row(row: &Row<'_>) -> rusqlite::Result<Option<(String, Local)>> {
    let book = row.get(0)?;
    let chapter: String = row.get(1)?;
    let sync: String = row.get(2)?;
    let read = ChapterId::new(&chapter)
        .ok()
        .zip(SyncState::from_name(&sync));
    Ok(read.map(|(chapter, sync)| (book, Local { chapter, sync })))
}

/// The local rows of one table, by book, in the order of `order`.
fn local(
    connection: &Connection,
    (table, order): (&str, &str),
    (user, books): (&UserKey, &[BookId]),
) -> rusqlite::Result<HashMap<String, Vec<Local>>> {
    let marks = vec!["?"; books.len()].join(", ");
    let sql = format!(
        "SELECT book_id, chapter_id, sync_state FROM {table} \
         WHERE user_key = ? AND book_id IN ({marks}) ORDER BY {order}"
    );
    let ids = books.iter().map(BookId::as_str);
    let values = std::iter::once(user.as_text()).chain(ids);
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map(rusqlite::params_from_iter(values), local_row)?;
    let read: Vec<_> = rows.collect::<rusqlite::Result<_>>()?;
    let mut found: HashMap<String, Vec<Local>> = HashMap::new();
    for (book, row) in read.into_iter().flatten() {
        found.entry(book).or_default().push(row);
    }
    Ok(found)
}

const fn account(user: &UserKey) -> Option<&UserId> {
    match user {
        UserKey::Guest => None,
        UserKey::User(account) => Some(account),
    }
}

fn read(
    connection: &Connection,
    user: &UserKey,
    books: &[BookId],
) -> rusqlite::Result<HashMap<BookId, BookPosition>> {
    let cached: Vec<CachedStanding> =
        gatuno_content::adapters::standings(connection, account(user), books)?;
    let asked = (user, books);
    let rows = local(connection, ("progress_entries", "sequence DESC"), asked)?;
    let marks = local(connection, ("progress_read_marks", "chapter_id"), asked)?;
    let position = |book: &BookId| {
        let known = Known {
            cached: cached.iter().find(|each| each.book_id == *book),
            rows: rows.get(book.as_str()).map_or(&[], Vec::as_slice),
            marks: marks.get(book.as_str()).map_or(&[], Vec::as_slice),
        };
        known.position().map(|found| (book.clone(), found))
    };
    Ok(books.iter().filter_map(position).collect())
}

impl PositionStore for StoredProgress {
    fn positions(
        &self,
        user: &UserKey,
        books: &[BookId],
    ) -> Result<HashMap<BookId, BookPosition>, ProgressError> {
        let connection = self.database.connection();
        let found = read(&connection, user, books);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }
}
