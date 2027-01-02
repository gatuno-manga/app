//! The tag list and the author list: `GET /tags` and `GET /authors` through the read-through
//! helper of the store, each stored whole.
//!
//! Read from `gatuno-manga/api` at `1bddf0d48a1db8288c8bfcd128ac03ac799d8cee`
//! (`books/infrastructure/http/controllers/{tags,authors}.controller.ts`): both routes answer
//! a bare array of entities (`id`, `name`, and fields this crate ignores), with no envelope. The
//! server filters the lists by the sensitive-content weight of the signed-in user, so the copy
//! stored is the one for the session that fetched it. A guest may read both.

use std::sync::Arc;

use gatuno_core::{Ask, ErrorCode, RequestScope, Waiting};
use gatuno_http::{Http, HttpError, endpoint};
use gatuno_session::Session;
use gatuno_store::rusqlite;
use gatuno_store::{Database, HasErrorCode, ReadError, Source, read_through};
use serde::Deserialize;

use super::body::value_in;
use super::owner::{OwnedRows, Shelf};
use crate::domain::{CacheError, ContentError, LabelRepository, Loaded, Named, Origin, PortFuture};

/// The two lists, each with the table that holds it and the route that serves it.
#[derive(Debug, Clone, Copy)]
enum List {
    Tags,
    Authors,
}

impl List {
    const fn table(self) -> &'static str {
        match self {
            Self::Tags => "content_tag_list",
            Self::Authors => "content_author_list",
        }
    }

    const fn route(self) -> &'static str {
        match self {
            Self::Tags => endpoint::TAGS,
            Self::Authors => endpoint::AUTHORS,
        }
    }

    const fn key(self) -> &'static str {
        match self {
            Self::Tags => "tags",
            Self::Authors => "authors",
        }
    }
}

#[derive(Deserialize)]
struct Entry {
    #[serde(rename = "id")]
    identifier: String,
    name: String,
}

/// The tag and author endpoints of the server and the stored lists.
#[derive(Debug, Clone)]
pub struct ServerLabels {
    http: Arc<Http>,
    rows: OwnedRows,
}

/// A failed request, as the read-through helper wants it: with its shared code.
#[derive(Debug, Clone, Copy)]
struct Failure(HttpError);

impl HasErrorCode for Failure {
    fn error_code(&self) -> ErrorCode {
        self.0.code()
    }
}

impl ServerLabels {
    /// The repository over the client, and over the store and the session a write is checked
    /// against.
    #[must_use]
    pub const fn new(http: Arc<Http>, database: Arc<Database>, session: Arc<Session>) -> Self {
        Self {
            http,
            rows: OwnedRows::new(database, session),
        }
    }

    async fn fetch(&self, list: List, waiting: Waiting) -> Result<Vec<Named>, Failure> {
        let request = self.http.get(list.route()).waiting(waiting);
        let reply = request.send().await.map_err(Failure)?;
        let entries: Vec<Entry> = value_in(reply.body()).ok_or(Failure(HttpError::Malformed))?;
        Ok(entries
            .into_iter()
            .map(|entry| Named {
                identifier: entry.identifier,
                name: entry.name,
            })
            .collect())
    }

    async fn load(&self, list: List) -> Result<Loaded<Vec<Named>>, ContentError> {
        let scope = self.rows.scope();
        let read = read_through(
            (&*self.http, Ask::Saved),
            |waiting| self.fetch(list, waiting),
            (
                // A cache that cannot be read counts as nothing cached.
                || Ok(self.read(&scope, list).unwrap_or(None)),
                // A write that fails is logged; the list is still good.
                |names| self.store(&scope, (list, names)).or(Ok(())),
            ),
        )
        .await;
        match read {
            Ok(read) => Ok(Loaded {
                value: read.value,
                origin: origin_of(read.source),
            }),
            Err(ReadError::Offline) => Err(ContentError::Offline),
            Err(ReadError::Failed(failure)) => Err(ContentError::Failed(failure.0.code())),
        }
    }

    /// The stored list, asked in `scope`; `None` when it was never loaded.
    fn read(&self, scope: &RequestScope, list: List) -> Result<Option<Vec<Named>>, CacheError> {
        let found = self.rows.read_for(scope, |shelf| read_list(shelf, list));
        found.map_err(|cause| failed(&cause))
    }

    /// Replaces the stored list, while `scope` is the session's: the answer to a session that
    /// has moved on is not stored.
    fn store(&self, scope: &RequestScope, whole: (List, &[Named])) -> Result<(), CacheError> {
        let written = self.rows.write(scope, |shelf| write_list(shelf, whole));
        written.map_err(|cause| failed(&cause))
    }
}

impl LabelRepository for ServerLabels {
    fn tags(&self) -> PortFuture<'_, Result<Loaded<Vec<Named>>, ContentError>> {
        Box::pin(self.load(List::Tags))
    }

    fn authors(&self) -> PortFuture<'_, Result<Loaded<Vec<Named>>, ContentError>> {
        Box::pin(self.load(List::Authors))
    }

    fn clear(&self) -> Result<(), CacheError> {
        let cleared = self.rows.wipe(clear_lists);
        cleared.map_err(|cause| failed(&cause))
    }
}

fn read_list(shelf: Shelf<'_>, list: List) -> rusqlite::Result<Option<Vec<Named>>> {
    let loaded: i64 = shelf.connection.query_row(
        "SELECT COUNT(*) FROM content_list_loads WHERE owner = ?1 AND list = ?2",
        [shelf.owner, list.key()],
        |row| row.get(0),
    )?;
    if loaded == 0 {
        return Ok(None);
    }
    let sql = format!(
        "SELECT id, name FROM {} WHERE owner = ?1 ORDER BY position",
        list.table()
    );
    let mut statement = shelf.connection.prepare(&sql)?;
    let rows = statement.query_map([shelf.owner], |row| {
        Ok(Named {
            identifier: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map(Some)
}

fn write_list(shelf: Shelf<'_>, whole: (List, &[Named])) -> rusqlite::Result<()> {
    let (list, names) = whole;
    let delete = format!("DELETE FROM {} WHERE owner = ?1", list.table());
    shelf.connection.execute(&delete, [shelf.owner])?;
    let insert = format!(
        "INSERT OR REPLACE INTO {} (owner, id, name, position) VALUES (?1, ?2, ?3, ?4)",
        list.table()
    );
    let mut statement = shelf.connection.prepare(&insert)?;
    for (position, named) in names.iter().enumerate() {
        statement.execute(rusqlite::params![
            shelf.owner,
            named.identifier,
            named.name,
            i64::try_from(position).unwrap_or(i64::MAX)
        ])?;
    }
    shelf
        .connection
        .execute(
            "INSERT OR REPLACE INTO content_list_loads (owner, list, cached_at) \
             VALUES (?1, ?2, unixepoch())",
            [shelf.owner, list.key()],
        )
        .map(drop)
}

/// Deletes both lists and their load records of every owner but the one of `spared`. The
/// language chosen per book (#1044) stays, each owner's under its own name: the automatic
/// download of the book outlives a sign-out too, and would otherwise take every language.
fn clear_lists(spared: Shelf<'_>) -> rusqlite::Result<()> {
    for table in [
        List::Tags.table(),
        List::Authors.table(),
        "content_list_loads",
    ] {
        let delete = format!("DELETE FROM {table} WHERE owner <> ?1");
        spared.connection.execute(&delete, [spared.owner])?;
    }
    Ok(())
}

fn failed(cause: &rusqlite::Error) -> CacheError {
    tracing::warn!(%cause, "the tag and author lists cache failed");
    CacheError
}

const fn origin_of(source: Source) -> Origin {
    match source {
        Source::Network => Origin::Server,
        Source::Cache => Origin::Cache,
        Source::Limited => Origin::Limited,
    }
}

#[cfg(test)]
mod tests {
    use gatuno_core::{Generation, RequestScope};

    use super::super::owner::OwnedRows;
    use super::super::scope_fixture::parts;
    use super::{List, read_list, write_list};
    use crate::domain::Named;
    use gatuno_store::rusqlite;

    fn rows() -> OwnedRows {
        let (database, session) = parts();
        OwnedRows::new(database, session)
    }

    fn one() -> Vec<Named> {
        vec![Named {
            identifier: "t1".to_owned(),
            name: "Action".to_owned(),
        }]
    }

    #[test]
    fn a_write_for_the_session_that_asked_is_stored() {
        let (rows, list) = (rows(), one());
        let whole = (List::Tags, list.as_slice());
        let written = rows.write(&rows.scope(), |shelf| write_list(shelf, whole));
        written.expect("write");
        let stored = rows.read(|shelf| read_list(shelf, List::Tags));
        assert_eq!(stored.expect("read"), Some(list));
    }

    #[test]
    fn a_write_after_the_session_moved_on_is_skipped() {
        let rows = rows();
        let asked = RequestScope::new(Generation::new(u64::MAX), None);
        rows.write(&asked, |shelf| write_list(shelf, (List::Tags, &one())))
            .expect("skipped, not failed");
        let stored = rows.read(|shelf| read_list(shelf, List::Tags));
        assert_eq!(stored.expect("read"), None);
    }

    fn seed_choices(shelf: super::Shelf<'_>) -> rusqlite::Result<()> {
        let sql = "INSERT INTO content_book_languages (owner, book_id, language_code) \
                   VALUES (?1, 'kept', 'en'), ('another', 'dropped', 'en')";
        shelf.connection.execute(sql, [shelf.owner]).map(drop)
    }

    fn books_with_a_choice(shelf: super::Shelf<'_>) -> rusqlite::Result<String> {
        let sql = "SELECT GROUP_CONCAT(book_id) FROM content_book_languages";
        shelf.connection.query_row(sql, [], |row| row.get(0))
    }

    #[test]
    fn a_wipe_keeps_the_language_chosen_by_every_user() {
        let rows = rows();
        rows.write(&rows.scope(), seed_choices).expect("seeded");
        rows.wipe(super::clear_lists).expect("wiped");
        let left = rows.read(books_with_a_choice);
        assert_eq!(left.expect("read"), "dropped,kept");
    }
}
