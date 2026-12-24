//! The tag list and the author list: `GET /tags` and `GET /authors` through the read-through
//! helper of the store, each stored whole.
//!
//! Read from `gatuno-manga/api` at `1bddf0d48a1db8288c8bfcd128ac03ac799d8cee`
//! (`books/infrastructure/http/controllers/{tags,authors}.controller.ts`): both routes answer
//! an array of entities (`id`, `name`, and fields this crate ignores), which
//! `DataEnvelopeInterceptor` wraps as `{"data": [...], "meta": null, "links": null}`. The
//! server filters the lists by the sensitive-content weight of the signed-in user, so the copy
//! stored is the one for the session that fetched it. A guest may read both.

use std::sync::Arc;

use gatuno_core::{ErrorCode, RequestScope};
use gatuno_http::{Http, HttpError, endpoint};
use gatuno_session::Session;
use gatuno_store::rusqlite::{self, Connection};
use gatuno_store::{Database, HasErrorCode, ReadError, Source, read_through};
use serde::Deserialize;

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
struct Envelope {
    data: Vec<Entry>,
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
    database: Arc<Database>,
    session: Arc<Session>,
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
            database,
            session,
        }
    }

    async fn fetch(&self, list: List) -> Result<Vec<Named>, Failure> {
        let reply = self.http.get(list.route()).send().await.map_err(Failure)?;
        let envelope: Envelope =
            serde_json::from_slice(reply.body()).map_err(|_| Failure(HttpError::Malformed))?;
        Ok(envelope
            .data
            .into_iter()
            .map(|entry| Named {
                identifier: entry.identifier,
                name: entry.name,
            })
            .collect())
    }

    async fn load(&self, list: List) -> Result<Loaded<Vec<Named>>, ContentError> {
        let scope = self.session.scope();
        let read = read_through(
            || self.fetch(list),
            // A cache that cannot be read counts as nothing cached.
            || Ok(self.read(list).unwrap_or(None)),
            // A write that fails is logged; the list is still good.
            |names| self.store(&scope, (list, names)).or(Ok(())),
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

    /// The stored list, `None` when it was never loaded.
    fn read(&self, list: List) -> Result<Option<Vec<Named>>, CacheError> {
        let connection = self.database.connection();
        let found = read_list(&connection, list);
        drop(connection);
        found.map_err(|cause| failed(&cause))
    }

    /// Replaces the stored list, while `scope` is the session's: the answer to a session that
    /// has moved on is not stored. The check runs with the store locked, as the write does.
    fn store(&self, scope: &RequestScope, whole: (List, &[Named])) -> Result<(), CacheError> {
        let connection = self.database.connection();
        let written = write_if_current(&connection, (scope, &self.session.scope()), whole);
        drop(connection);
        written.map(drop).map_err(|cause| failed(&cause))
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
        let connection = self.database.connection();
        let cleared = clear_lists(&connection);
        drop(connection);
        cleared.map_err(|cause| failed(&cause))
    }
}

fn read_list(connection: &Connection, list: List) -> rusqlite::Result<Option<Vec<Named>>> {
    let loaded: i64 = connection.query_row(
        "SELECT COUNT(*) FROM content_list_loads WHERE list = ?1",
        [list.key()],
        |row| row.get(0),
    )?;
    if loaded == 0 {
        return Ok(None);
    }
    let sql = format!("SELECT id, name FROM {} ORDER BY position", list.table());
    let mut statement = connection.prepare(&sql)?;
    let rows = statement.query_map([], |row| {
        Ok(Named {
            identifier: row.get(0)?,
            name: row.get(1)?,
        })
    })?;
    rows.collect::<rusqlite::Result<Vec<_>>>().map(Some)
}

/// Writes the list unless the scope asked under is no longer the session's (`(asked, now)`);
/// whether it did.
fn write_if_current(
    connection: &Connection,
    (asked, now): (&RequestScope, &RequestScope),
    whole: (List, &[Named]),
) -> rusqlite::Result<bool> {
    if !asked.is_current(now) {
        return Ok(false);
    }
    write_list(connection, whole).map(|()| true)
}

fn write_list(connection: &Connection, whole: (List, &[Named])) -> rusqlite::Result<()> {
    let (list, names) = whole;
    let transaction = connection.unchecked_transaction()?;
    transaction.execute(&format!("DELETE FROM {}", list.table()), [])?;
    let insert = format!(
        "INSERT OR REPLACE INTO {} (id, name, position) VALUES (?1, ?2, ?3)",
        list.table()
    );
    let mut statement = transaction.prepare(&insert)?;
    for (position, named) in names.iter().enumerate() {
        statement.execute(rusqlite::params![
            named.identifier,
            named.name,
            i64::try_from(position).unwrap_or(i64::MAX)
        ])?;
    }
    drop(statement);
    transaction.execute(
        "INSERT OR REPLACE INTO content_list_loads (list, cached_at) VALUES (?1, unixepoch())",
        [list.key()],
    )?;
    transaction.commit()
}

/// Deletes both lists and their load records in one transaction.
fn clear_lists(connection: &Connection) -> rusqlite::Result<()> {
    let transaction = connection.unchecked_transaction()?;
    for list in [List::Tags, List::Authors] {
        transaction.execute(&format!("DELETE FROM {}", list.table()), [])?;
    }
    transaction.execute("DELETE FROM content_list_loads", [])?;
    transaction.commit()
}

fn failed(cause: &rusqlite::Error) -> CacheError {
    tracing::warn!(%cause, "the tag and author lists cache failed");
    CacheError
}

const fn origin_of(source: Source) -> Origin {
    match source {
        Source::Network => Origin::Server,
        Source::Cache => Origin::Cache,
    }
}

#[cfg(test)]
mod tests {
    use gatuno_core::{Generation, RequestScope};
    use gatuno_store::rusqlite::Connection;

    use super::{List, read_list, write_if_current};
    use crate::adapters::MIGRATIONS;
    use crate::domain::Named;

    fn connection() -> Connection {
        let connection = Connection::open_in_memory().expect("store");
        let lists = MIGRATIONS
            .iter()
            .find(|each| each.version == 3)
            .expect("the lists migration");
        connection.execute_batch(lists.sql).expect("tables");
        connection
    }

    fn one() -> Vec<Named> {
        vec![Named {
            identifier: "t1".to_owned(),
            name: "Action".to_owned(),
        }]
    }

    #[test]
    fn a_write_for_the_session_that_asked_is_stored() {
        let connection = connection();
        let scope = RequestScope::new(Generation::new(1), None);
        let list = one();
        let written = write_if_current(&connection, (&scope, &scope), (List::Tags, &list));
        assert!(written.expect("write"));
        assert_eq!(
            read_list(&connection, List::Tags).expect("read"),
            Some(list)
        );
    }

    #[test]
    fn a_write_after_the_session_moved_on_is_skipped() {
        let connection = connection();
        let asked = RequestScope::new(Generation::new(1), None);
        let now = RequestScope::new(Generation::new(2), None);
        let written = write_if_current(&connection, (&asked, &now), (List::Tags, &one()));
        assert!(!written.expect("skipped, not failed"));
        assert_eq!(read_list(&connection, List::Tags).expect("read"), None);
    }
}
