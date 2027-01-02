//! What an owner has of each book, in one query over the rows of the chapters (#986).

use std::collections::HashMap;

use gatuno_core::{BookId, ChapterId};
use gatuno_store::rusqlite::{self, Connection, Row};

use super::encoding::{Columns, decode};
use crate::domain::{BookHolding, ByteCount, Owner, Request, State};

/// One row for each book and state, in the order of an index (`downloads_chapters_shelf`), so that
/// nothing is sorted. It does not read the files of the chapters: `bytes` has their sum.
const BY_BOOK: &str = "SELECT book_id, state, waiting, failure, SUM(files_finished), \
     SUM(files_planned), COUNT(*), SUM(bytes), MAX(seq) \
     FROM downloads_chapters WHERE owner = ?1 GROUP BY book_id, state, waiting, failure";

/// The chapters of one book in one state.
struct Part {
    book: BookId,
    state: State,
    chapters: u32,
    size: ByteCount,
    newest: i64,
}

/// The holdings of `owner`. A book or a state this version cannot read is left out.
pub(super) fn read(connection: &Connection, owner: &Owner) -> rusqlite::Result<Vec<BookHolding>> {
    let mut statement = connection.prepare_cached(BY_BOOK)?;
    let rows = statement.query_map([owner.as_text()], part)?;
    let parts = rows.filter_map(Result::transpose);
    Ok(joined(parts.collect::<rusqlite::Result<Vec<_>>>()?))
}

fn part(row: &Row<'_>) -> rusqlite::Result<Option<Part>> {
    let state: String = row.get(1)?;
    let (waiting, failure): (Option<String>, Option<String>) = (row.get(2)?, row.get(3)?);
    let state = decode(&Columns {
        state: &state,
        waiting: waiting.as_deref(),
        failure: failure.as_deref(),
        finished: row.get(4)?,
        planned: row.get(5)?,
    });
    let book = BookId::new(&row.get::<_, String>(0)?).ok();
    let (chapters, newest) = (row.get(6)?, row.get(8)?);
    let bytes: i64 = row.get(7)?;
    Ok(book.zip(state).map(|(book, state)| Part {
        book,
        state,
        chapters,
        size: ByteCount::new(u64::try_from(bytes).unwrap_or_default()),
        newest,
    }))
}

/// One holding for each book, the one with the newest record first.
fn joined(parts: Vec<Part>) -> Vec<BookHolding> {
    let mut books: HashMap<BookId, (i64, BookHolding)> = HashMap::new();
    for part in parts {
        let (newest, held) = books
            .entry(part.book.clone())
            .or_insert_with(|| (part.newest, BookHolding::empty(part.book)));
        *newest = part.newest.max(*newest);
        held.add((part.state, part.chapters), part.size);
    }
    let mut books: Vec<_> = books.into_values().collect();
    books.sort_by_key(|(newest, _)| std::cmp::Reverse(*newest));
    books.into_iter().map(|(_, held)| held).collect()
}

/// The states a request does something to, as [`request`](crate::domain::request) says.
const fn states(asked: Request) -> &'static str {
    match asked {
        Request::Download => "FALSE",
        Request::Pause => "state IN ('queued', 'running')",
        Request::Resume => "state = 'paused'",
        Request::Retry => "state = 'failed'",
        Request::Delete => "TRUE",
    }
}

/// The chapters of `owner` that `asked` does something to, of `book` or of every book.
pub(super) fn fitting(
    connection: &Connection,
    (owner, book): (&Owner, Option<&BookId>),
    asked: Request,
) -> rusqlite::Result<Vec<ChapterId>> {
    let sql = format!(
        "SELECT chapter_id FROM downloads_chapters \
         WHERE owner = ?1 AND (?2 IS NULL OR book_id = ?2) AND {} ORDER BY book_id, seq",
        states(asked)
    );
    let mut statement = connection.prepare_cached(&sql)?;
    let keys = (owner.as_text(), book.map(BookId::as_str));
    let rows = statement.query_map(keys, |row| row.get::<_, String>(0))?;
    let ids = rows.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(ids
        .iter()
        .filter_map(|text| ChapterId::new(text).ok())
        .collect())
}
