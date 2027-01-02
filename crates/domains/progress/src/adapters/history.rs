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
};

/// The modifier of the date functions of `SQLite` for the zone.
fn modifier(zone: Zone) -> String {
    match zone {
        Zone::Device => "localtime".to_owned(),
        Zone::Offset { minutes } => format!("{minutes:+} minutes"),
    }
}

/// The statement of a page. `?1` is the user, `?2` the time to start before and `?3` the zone.
fn statement() -> String {
    format!(
        "SELECT {}, read_at, \
           CAST(julianday(date(read_at / 1000, 'unixepoch', ?3)) - 2440587.5 AS INTEGER) \
         FROM progress_entries AS entry INDEXED BY progress_entries_read \
         WHERE {} AND read_at < ?2 \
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
        },
        day: row.get(9)?,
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
    let values = (user.as_text(), before.read_at_millis, modifier(query.zone));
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
