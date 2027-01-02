//! The reads of the history. The rows come in the order of the index, so a page reads its own
//! rows only, however long the history is.

use gatuno_store::rusqlite::{self, Connection, Row, Rows};

use super::rows;
use super::store::{StoredProgress, failed};
use crate::domain::{
    Days, HistoryCursor, HistoryPage, HistoryQuery, HistoryStore, ProgressError, ReadRow, UserKey,
    Zone,
};

/// The newest place there is, where the first page starts.
const START: HistoryCursor = HistoryCursor {
    read_at_millis: i64::MAX,
    sequence: i64::MAX,
};

/// The modifier of the date functions of `SQLite` for the zone.
fn modifier(zone: Zone) -> String {
    match zone {
        Zone::Device => "localtime".to_owned(),
        Zone::Offset { minutes } => format!("{minutes:+} minutes"),
    }
}

/// The statement of a page. `?1` is the user, `?2` and `?3` the place to start after, and `?4`
/// the zone.
fn statement() -> String {
    format!(
        "SELECT {}, read_at, sequence, \
           CAST(julianday(date(read_at / 1000, 'unixepoch', ?4)) - 2440587.5 AS INTEGER) \
         FROM progress_entries AS entry INDEXED BY progress_entries_read \
         WHERE {} AND read_at IS NOT NULL AND (read_at, sequence) < (?2, ?3) \
         ORDER BY read_at DESC, sequence DESC",
        rows::PROGRESS,
        rows::visible()
    )
}

fn read_row(row: &Row<'_>) -> rusqlite::Result<ReadRow> {
    Ok(ReadRow {
        row: rows::progress_row(row)?,
        cursor: HistoryCursor {
            read_at_millis: row.get(8)?,
            sequence: row.get(9)?,
        },
        day: row.get(10)?,
    })
}

/// Takes rows until the page is full.
fn collect(found: &mut Rows<'_>, mut days: Days) -> rusqlite::Result<HistoryPage> {
    let mut wanted = true;
    while let Some(row) = found.next()?.filter(|_| wanted) {
        wanted = days.take(read_row(row)?);
    }
    Ok(days.into_page())
}

fn read(
    connection: &Connection,
    user: &UserKey,
    query: HistoryQuery,
) -> rusqlite::Result<HistoryPage> {
    let before = query.before.unwrap_or(START);
    let mut statement = connection.prepare(&statement())?;
    let values = (
        user.as_text(),
        before.read_at_millis,
        before.sequence,
        modifier(query.zone),
    );
    let mut found = statement.query(values)?;
    collect(&mut found, Days::new(query.wanted))
}

impl HistoryStore for StoredProgress {
    fn history(&self, user: &UserKey, query: HistoryQuery) -> Result<HistoryPage, ProgressError> {
        let connection = self.database.connection();
        let found = read(&connection, user, query);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }
}
