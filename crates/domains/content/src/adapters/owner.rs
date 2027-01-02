//! Whose cached rows they are (#804).
//!
//! Every table of the cache has an `owner` column, and every read and write goes through a
//! [`Shelf`]: the rows of one owner. So the answer to a read never depends on whether the wipe
//! of a sign-out ran, is slow or failed, nor on a restart in between. Rows another user left
//! behind, because the wipe has not run or because a download pins their book, are there for
//! that user only.

use std::sync::Arc;

use gatuno_core::{RequestScope, UserId};
use gatuno_session::Session;
use gatuno_store::Database;
use gatuno_store::rusqlite::{self, Connection};

/// The user a row was stored for: a signed-in account, or the guest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Owner(String);

impl Owner {
    /// The guest's word, as in the tables of `progress` and `downloads`. A user id is a
    /// hyphenated UUID, so it never equals it.
    const GUEST: &'static str = "guest";

    pub(super) fn of(user: Option<&UserId>) -> Self {
        Self(user.map_or(Self::GUEST, UserId::as_str).to_owned())
    }

    /// The user a request started for.
    pub(super) fn of_scope(scope: &RequestScope) -> Self {
        Self::of(scope.user_id())
    }

    /// The user of the session now.
    ///
    /// It reads the auth state and not [`Session::scope`], whose lock is held during a write of
    /// the secret store. The auth state is also the first thing a sign-out changes.
    pub(super) fn now(session: &Session) -> Self {
        Self::of(session.auth_state().current().user_id())
    }

    /// The text of the `owner` column.
    pub(super) fn as_text(&self) -> &str {
        &self.0
    }
}

/// The rows of one owner. The functions over the tables take it in place of a connection, so
/// none can leave the owner out.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shelf<'open> {
    pub(super) connection: &'open Connection,
    pub(super) owner: &'open str,
}

impl<'open> Shelf<'open> {
    pub(super) fn new(connection: &'open Connection, owner: &'open Owner) -> Self {
        Self {
            connection,
            owner: owner.as_text(),
        }
    }
}

/// The store and the session: the one way to the cached rows.
#[derive(Debug, Clone)]
pub(super) struct OwnedRows {
    database: Arc<Database>,
    session: Arc<Session>,
}

impl OwnedRows {
    pub(super) const fn new(database: Arc<Database>, session: Arc<Session>) -> Self {
        Self { database, session }
    }

    /// The scope of the session now, read when a request starts.
    pub(super) fn scope(&self) -> RequestScope {
        self.session.scope()
    }

    /// Numbers a request for books, which belongs to no user.
    pub(super) fn number_request(&self) -> rusqlite::Result<u64> {
        let connection = self.database.connection();
        let number = super::standing::next_request(&connection);
        drop(connection);
        number
    }

    /// Reads the rows of the user of the session now.
    pub(super) fn read<T>(
        &self,
        body: impl FnOnce(Shelf<'_>) -> rusqlite::Result<T>,
    ) -> rusqlite::Result<T> {
        let connection = self.database.connection();
        let found = body(Shelf::new(&connection, &Owner::now(&self.session)));
        drop(connection);
        found
    }

    /// Reads the rows of the user the request of `scope` started for. `None` when the session
    /// has another user by now: the answer is for neither of the two.
    pub(super) fn read_for<T>(
        &self,
        scope: &RequestScope,
        body: impl FnOnce(Shelf<'_>) -> rusqlite::Result<Option<T>>,
    ) -> rusqlite::Result<Option<T>> {
        let asked = Owner::of_scope(scope);
        let connection = self.database.connection();
        let still = asked == Owner::now(&self.session);
        let found = still.then(|| body(Shelf::new(&connection, &asked)));
        drop(connection);
        found.transpose().map(Option::flatten)
    }

    /// Writes in one transaction the answer to a request that started in `scope`, under its
    /// user. The answer to a session that has moved on is not stored: the check runs with the
    /// store locked, as the write does, so a wipe that follows a sign-out finds nothing new.
    pub(super) fn write(
        &self,
        scope: &RequestScope,
        body: impl FnOnce(Shelf<'_>) -> rusqlite::Result<()>,
    ) -> rusqlite::Result<()> {
        let connection = self.database.connection();
        let current = scope.is_current(&self.session.scope());
        let written = current.then(|| commit(&connection, &Owner::of_scope(scope), body));
        drop(connection);
        written.unwrap_or(Ok(()))
    }

    /// Runs a wipe of the rows the user of the session cannot read. The body gets the shelf of
    /// that user, the one it must spare.
    pub(super) fn wipe(
        &self,
        body: impl FnOnce(Shelf<'_>) -> rusqlite::Result<()>,
    ) -> rusqlite::Result<()> {
        let connection = self.database.connection();
        let wiped = commit(&connection, &Owner::now(&self.session), body);
        drop(connection);
        wiped
    }
}

fn commit(
    connection: &Connection,
    owner: &Owner,
    body: impl FnOnce(Shelf<'_>) -> rusqlite::Result<()>,
) -> rusqlite::Result<()> {
    let transaction = connection.unchecked_transaction()?;
    body(Shelf::new(&transaction, owner))?;
    transaction.commit()
}

#[cfg(test)]
mod tests {
    use gatuno_core::{Generation, RequestScope};
    use gatuno_session::{Credentials, Token};
    use gatuno_store::rusqlite;

    use super::super::scope_fixture::parts;
    use super::{OwnedRows, Shelf};

    const ANA: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
    const ANA_ID: &str = "123e4567-e89b-12d3-a456-426614174000";

    fn signed_in() -> OwnedRows {
        let (database, session) = parts();
        let address = gatuno_core::ServerAddress::new("http://127.0.0.1:1").expect("address");
        let (access, refresh) = (Token::new(ANA), Token::new("refresh"));
        let held = Credentials::new(address.origin().clone(), access, refresh);
        session.store_sign_in(held).expect("sign in");
        OwnedRows::new(database, session)
    }

    fn owner_for(rows: &OwnedRows, scope: &RequestScope) -> Option<String> {
        rows.read_for(scope, |shelf| Ok(Some(shelf.owner.to_owned())))
            .expect("read")
    }

    #[test]
    fn a_read_is_of_the_user_of_the_session_now() {
        let rows = signed_in();
        let now = |rows: &OwnedRows| rows.read(|shelf| Ok(shelf.owner.to_owned())).expect("read");
        assert_eq!(now(&rows), ANA_ID);
        rows.session.detach().cleared().expect("cleared");
        assert_eq!(now(&rows), "guest");
    }

    #[test]
    fn a_request_whose_user_left_while_it_ran_reads_nothing() {
        let rows = signed_in();
        let asked = rows.scope();
        assert_eq!(owner_for(&rows, &asked).as_deref(), Some(ANA_ID));
        rows.session.detach().cleared().expect("cleared");
        assert_eq!(owner_for(&rows, &asked), None);
        assert_eq!(owner_for(&rows, &rows.scope()).as_deref(), Some("guest"));
    }

    fn refused(_: Shelf<'_>) -> rusqlite::Result<()> {
        Err(rusqlite::Error::InvalidQuery)
    }

    #[test]
    fn a_write_of_a_scope_that_moved_on_does_not_run() {
        let rows = signed_in();
        let stale = RequestScope::new(Generation::new(u64::MAX), rows.scope().user_id().cloned());
        rows.write(&stale, refused).expect("skipped");
        rows.write(&rows.scope(), refused).expect_err("it runs");
    }
}
