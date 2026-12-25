//! The saved requests: the `book_requests_saved` table, whose rows belong to a user.
//!
//! Every call first compares the session with the one the table was last used under and deletes
//! the rows of a session that is over, all under the lock of the store. So a read or a write
//! that comes after a sign-out or a change of user, and before the task that follows the session
//! has run, finds no row of the user before; and a call made under a scope that is no longer the
//! session's reads and writes nothing.

use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::{RequestScope, UserId};
use gatuno_session::Session;
use gatuno_store::rusqlite::{self, Connection, Row, named_params};
use gatuno_store::{Database, Migration};

use crate::domain::{BookRequest, CacheError, Journal, Mark, Moment, RequestId, Status};

/// The migrations of the crate's set. A row is a request of a user; `position` orders them, the
/// smallest on top.
pub const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: "CREATE TABLE book_requests_saved (\
              user_id TEXT NOT NULL, \
              id TEXT NOT NULL, \
              position INTEGER NOT NULL, \
              title TEXT NOT NULL, \
              url TEXT NOT NULL, \
              reason TEXT, \
              status TEXT NOT NULL, \
              rejection_message TEXT, \
              created_at INTEGER, \
              PRIMARY KEY (user_id, id));",
}];

const SELECT: &str = "SELECT id, title, url, reason, status, rejection_message, created_at \
     FROM book_requests_saved WHERE user_id = ?1 ORDER BY position";

const UPSERT_LAST: &str = "INSERT INTO book_requests_saved (user_id, id, position, title, url, \
     reason, status, rejection_message, created_at) VALUES (:user_id, :id, \
     (SELECT COALESCE(MAX(position), 0) + 1 FROM book_requests_saved WHERE user_id = :user_id), \
     :title, :url, :reason, :status, :rejection_message, :created_at) \
     ON CONFLICT (user_id, id) DO UPDATE SET title = excluded.title, url = excluded.url, \
     reason = excluded.reason, status = excluded.status, \
     rejection_message = excluded.rejection_message, created_at = excluded.created_at";

/// A request the table has already came from the server, which knows it better.
const INSERT_FIRST: &str = "INSERT INTO book_requests_saved (user_id, id, position, title, url, \
     reason, status, rejection_message, created_at) VALUES (:user_id, :id, \
     (SELECT COALESCE(MIN(position), 0) - 1 FROM book_requests_saved WHERE user_id = :user_id), \
     :title, :url, :reason, :status, :rejection_message, :created_at) \
     ON CONFLICT (user_id, id) DO NOTHING";

const DELETE_OF: &str = "DELETE FROM book_requests_saved WHERE user_id = ?1";
const DELETE_ALL: &str = "DELETE FROM book_requests_saved";
/// `IS NOT` so that a guest, whose id is null, keeps no row.
const DELETE_OTHERS: &str = "DELETE FROM book_requests_saved WHERE user_id IS NOT ?1";

/// The table, with the session its rows are checked against.
#[derive(Debug)]
pub(super) struct Cache {
    database: Arc<Database>,
    session: Arc<Session>,
    journal: Arc<Journal>,
    /// The scope the rows were last checked for. Locked only with the store locked.
    settled: Mutex<Option<RequestScope>>,
}

impl Cache {
    pub(super) fn new(
        (database, session): (Arc<Database>, Arc<Session>),
        journal: Arc<Journal>,
    ) -> Self {
        Self {
            database,
            session,
            journal,
            settled: Mutex::new(None),
        }
    }

    /// Runs `work` with the store locked and the rows of a session that is over gone. `None`,
    /// with nothing run, when `scope` is not the scope of the session now or has no user.
    fn under<T>(
        &self,
        scope: &RequestScope,
        work: impl FnOnce(&mut Connection, &UserId) -> rusqlite::Result<T>,
    ) -> Result<Option<T>, CacheError> {
        let mut connection = self.database.connection();
        let now = self.session.scope();
        let user = scope.user_id().filter(|_| scope.is_current(&now));
        let done = self
            .purge(&connection, &now)
            .and_then(|()| user.map(|user| work(&mut connection, user)).transpose());
        drop(connection);
        done.map_err(|cause| failed(&cause))
    }

    /// Deletes what a session that is over left. A failure is tried again by the next call.
    fn purge(&self, connection: &Connection, now: &RequestScope) -> rusqlite::Result<()> {
        let mut settled = self.settled.lock().unwrap_or_else(PoisonError::into_inner);
        let done = match settled.as_ref() {
            Some(before) if before == now => Ok(0),
            Some(_) => connection.execute(DELETE_ALL, []),
            // The first use of the process: rows of an earlier run of the same user stay.
            None => connection.execute(DELETE_OTHERS, [now.user_id().map(UserId::as_str)]),
        };
        let checked = done.map(|_| *settled = Some(now.clone()));
        drop(settled);
        checked
    }

    /// Deletes the rows of whoever is not in the session any more.
    pub(super) fn forget_departed(&self) -> Result<(), CacheError> {
        let scope = self.session.scope();
        self.under(&scope, |_, _| Ok(())).map(drop)
    }

    /// The saved requests of the user of `scope`. `None` when there are none.
    pub(super) fn read(
        &self,
        scope: &RequestScope,
    ) -> Result<Option<Vec<BookRequest>>, CacheError> {
        let found = self.under(scope, |connection, user| select(connection, user))?;
        Ok(found.filter(|requests| !requests.is_empty()))
    }

    /// Puts a list asked for at `since` in the place of the saved one, with the requests created
    /// since. The journal is read with the store locked: a creation is recorded before it is
    /// saved, so it is either in the journal here or saved after this.
    pub(super) fn replace(
        &self,
        (scope, since): (&RequestScope, Mark),
        requests: &[BookRequest],
    ) -> Result<(), CacheError> {
        let complete = || self.journal.complete((scope, since), requests.to_vec());
        let write = |open: &mut Connection, user: &UserId| replace(open, user, complete);
        self.under(scope, write).map(drop)
    }

    /// Adds the requests of a later page at the end; one that is saved already is updated.
    pub(super) fn append(
        &self,
        scope: &RequestScope,
        requests: &[BookRequest],
    ) -> Result<(), CacheError> {
        let write = |open: &mut Connection, user: &UserId| append(open, (user, requests));
        self.under(scope, write).map(drop)
    }

    /// Adds a request just created, on top.
    pub(super) fn insert(
        &self,
        scope: &RequestScope,
        request: &BookRequest,
    ) -> Result<(), CacheError> {
        let added = (INSERT_FIRST, request);
        self.under(scope, |connection, user| write(connection, user, added))
            .map(drop)
    }
}

fn failed(cause: &rusqlite::Error) -> CacheError {
    tracing::warn!(%cause, "the saved book requests failed");
    CacheError
}

fn select(connection: &Connection, user: &UserId) -> rusqlite::Result<Vec<BookRequest>> {
    let mut statement = connection.prepare(SELECT)?;
    let rows = statement.query_map([user.as_str()], stored)?;
    let found: rusqlite::Result<Vec<Option<BookRequest>>> = rows.collect();
    Ok(found?.into_iter().flatten().collect())
}

fn replace(
    connection: &mut Connection,
    user: &UserId,
    complete: impl FnOnce() -> Vec<BookRequest>,
) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    transaction.execute(DELETE_OF, [user.as_str()])?;
    write_all(&transaction, (user, &complete()))?;
    transaction.commit()
}

fn append(connection: &mut Connection, added: (&UserId, &[BookRequest])) -> rusqlite::Result<()> {
    let transaction = connection.transaction()?;
    write_all(&transaction, added)?;
    transaction.commit()
}

fn write_all(
    connection: &Connection,
    (user, requests): (&UserId, &[BookRequest]),
) -> rusqlite::Result<()> {
    requests
        .iter()
        .try_for_each(|request| write(connection, user, (UPSERT_LAST, request)))
}

fn write(
    connection: &Connection,
    user: &UserId,
    (sql, request): (&str, &BookRequest),
) -> rusqlite::Result<()> {
    let values = named_params! {
        ":user_id": user.as_str(),
        ":id": request.request_id.as_str(),
        ":title": request.title,
        ":url": request.url,
        ":reason": request.reason,
        ":status": status_text(request.status),
        ":rejection_message": request.rejection_message,
        ":created_at": request.created_at.map(Moment::as_millis),
    };
    connection.execute(sql, values).map(drop)
}

fn stored(row: &Row<'_>) -> rusqlite::Result<Option<BookRequest>> {
    let (found, status): (String, String) = (row.get("id")?, row.get("status")?);
    let created_at: Option<i64> = row.get("created_at")?;
    let Some(request_id) = RequestId::new(&found) else {
        return Ok(None);
    };
    Ok(Some(BookRequest {
        request_id,
        title: row.get("title")?,
        url: row.get("url")?,
        reason: row.get("reason")?,
        status: status_of(&status),
        rejection_message: row.get("rejection_message")?,
        created_at: created_at.map(Moment::from_millis),
    }))
}

/// The status as the api writes it.
pub(super) const fn status_text(status: Status) -> &'static str {
    match status {
        Status::Pending => "PENDING",
        Status::Approved => "APPROVED",
        Status::Rejected => "REJECTED",
        Status::Unknown => "UNKNOWN",
    }
}

/// The status the api means by `text`.
pub(super) fn status_of(text: &str) -> Status {
    match text {
        "PENDING" => Status::Pending,
        "APPROVED" => Status::Approved,
        "REJECTED" => Status::Rejected,
        _ => Status::Unknown,
    }
}
