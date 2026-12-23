//! The cached profile: one row of the `account_profile` table (`USER-C4`). It replaces the
//! `user_profile.json` file of v0.4.1.

use std::sync::Arc;

use gatuno_core::{RequestScope, UserId};
use gatuno_session::Session;
use gatuno_store::rusqlite::{self, Connection, OptionalExtension, Row, named_params};
use gatuno_store::{Database, Migration};

use crate::domain::{BanState, BanStatus, CacheError, Profile, Timestamp};

/// The migrations of the crate's set. The table holds one row at most: the last profile the
/// server gave, with the user it belongs to.
pub const MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    sql: "CREATE TABLE account_profile (\
              slot INTEGER PRIMARY KEY CHECK (slot = 1), \
              user_id TEXT NOT NULL, \
              email TEXT NOT NULL, \
              name TEXT, \
              username TEXT, \
              avatar_url TEXT, \
              banner_url TEXT, \
              roles TEXT NOT NULL, \
              max_sensitive_content_weight INTEGER NOT NULL, \
              ban_state TEXT, \
              suspended_until TEXT, \
              suspension_reason TEXT, \
              created_at TEXT, \
              updated_at TEXT);",
}];

const SELECT: &str = "SELECT user_id, email, name, username, avatar_url, banner_url, roles, \
     max_sensitive_content_weight, ban_state, suspended_until, suspension_reason, created_at, \
     updated_at FROM account_profile WHERE slot = 1 AND user_id = :user_id";

const REPLACE: &str = "INSERT OR REPLACE INTO account_profile (slot, user_id, email, name, \
     username, avatar_url, banner_url, roles, max_sensitive_content_weight, ban_state, \
     suspended_until, suspension_reason, created_at, updated_at) VALUES (1, :user_id, :email, \
     :name, :username, :avatar_url, :banner_url, :roles, :weight, :ban_state, \
     :suspended_until, :suspension_reason, :created_at, :updated_at)";

const DELETE: &str = "DELETE FROM account_profile";

const DELETE_OF: &str = "DELETE FROM account_profile WHERE user_id = :user_id";

const BANNED: &str = "banned";
const NOT_BANNED: &str = "not_banned";

/// What became of a profile handed to [`Cache::store`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Stored {
    /// The row holds it.
    Written,
    /// The session moved on since the request started: nothing was written.
    Stale,
}

/// The cached profile row, and the session a write is checked against.
#[derive(Debug, Clone)]
pub(super) struct Cache {
    database: Arc<Database>,
    session: Arc<Session>,
}

impl Cache {
    pub(super) const fn new(database: Arc<Database>, session: Arc<Session>) -> Self {
        Self { database, session }
    }

    /// The cached profile, only when it is the profile of `user`. A row that cannot be read
    /// back as a profile counts as none.
    pub(super) fn read(&self, user: &UserId) -> Result<Option<Profile>, CacheError> {
        let connection = self.database.connection();
        let found = connection
            .query_row(SELECT, named_params! {":user_id": user.as_str()}, stored)
            .optional();
        drop(connection);
        found.map(Option::flatten).map_err(|cause| failed(&cause))
    }

    /// Writes the profile while `scope` is still the scope of the session. The check runs
    /// with the store locked, and so does [`Cache::clear`]: a clear that follows a sign-out
    /// also removes a row written just before it.
    pub(super) fn store(
        &self,
        scope: &RequestScope,
        profile: &Profile,
    ) -> Result<Stored, CacheError> {
        let connection = self.database.connection();
        let current = scope.is_current(&self.session.scope());
        let written = current.then(|| write(&connection, profile)).transpose();
        drop(connection);
        written
            .map(|done| done.map_or(Stored::Stale, |()| Stored::Written))
            .map_err(|cause| failed(&cause))
    }

    /// Removes the row of `user`, when the row is theirs.
    pub(super) fn forget(&self, user: &UserId) -> Result<(), CacheError> {
        let connection = self.database.connection();
        let deleted = connection.execute(DELETE_OF, named_params! {":user_id": user.as_str()});
        drop(connection);
        deleted.map(drop).map_err(|cause| failed(&cause))
    }

    /// Removes the row, whoever it belongs to.
    pub(super) fn clear(&self) -> Result<(), CacheError> {
        let connection = self.database.connection();
        let deleted = connection.execute(DELETE, []);
        drop(connection);
        deleted.map(drop).map_err(|cause| failed(&cause))
    }
}

fn failed(cause: &rusqlite::Error) -> CacheError {
    tracing::warn!(%cause, "the profile cache failed");
    CacheError
}

fn write(connection: &Connection, profile: &Profile) -> rusqlite::Result<()> {
    let roles = serde_json::to_string(&profile.roles).unwrap_or_else(|_| "[]".to_owned());
    let ban = profile.ban.as_ref();
    let values = named_params! {
        ":user_id": profile.user_id.as_str(),
        ":email": profile.email,
        ":name": profile.name,
        ":username": profile.username,
        ":avatar_url": profile.avatar_url,
        ":banner_url": profile.banner_url,
        ":roles": roles,
        ":weight": profile.max_sensitive_content_weight,
        ":ban_state": ban.map(|status| state_text(status.state)),
        ":suspended_until": ban.and_then(|status| text_of(status.suspended_until.as_ref())),
        ":suspension_reason": ban.and_then(|status| status.reason.as_deref()),
        ":created_at": text_of(profile.created_at.as_ref()),
        ":updated_at": text_of(profile.updated_at.as_ref()),
    };
    connection.execute(REPLACE, values).map(drop)
}

fn text_of(timestamp: Option<&Timestamp>) -> Option<&str> {
    timestamp.map(Timestamp::as_str)
}

const fn state_text(state: BanState) -> &'static str {
    match state {
        BanState::Banned => BANNED,
        BanState::NotBanned => NOT_BANNED,
    }
}

/// The profile of a row. `None` when the user id or the roles are not what this crate writes.
fn stored(row: &Row<'_>) -> rusqlite::Result<Option<Profile>> {
    let (user, roles): (String, String) = (row.get("user_id")?, row.get("roles")?);
    let (Ok(user_id), Ok(roles)) = (UserId::new(&user), serde_json::from_str(&roles)) else {
        return Ok(None);
    };
    Ok(Some(Profile {
        user_id,
        email: row.get("email")?,
        name: row.get("name")?,
        username: row.get("username")?,
        avatar_url: row.get("avatar_url")?,
        banner_url: row.get("banner_url")?,
        roles,
        max_sensitive_content_weight: row.get("max_sensitive_content_weight")?,
        ban: ban_of(row)?,
        created_at: timestamp(row, "created_at")?,
        updated_at: timestamp(row, "updated_at")?,
    }))
}

fn timestamp(row: &Row<'_>, column: &str) -> rusqlite::Result<Option<Timestamp>> {
    let text: Option<String> = row.get(column)?;
    Ok(text.map(Timestamp::new))
}

fn ban_of(row: &Row<'_>) -> rusqlite::Result<Option<BanStatus>> {
    let state: Option<String> = row.get("ban_state")?;
    let Some(state) = state.as_deref().and_then(state_of) else {
        return Ok(None);
    };
    Ok(Some(BanStatus {
        state,
        suspended_until: timestamp(row, "suspended_until")?,
        reason: row.get("suspension_reason")?,
    }))
}

fn state_of(text: &str) -> Option<BanState> {
    match text {
        BANNED => Some(BanState::Banned),
        NOT_BANNED => Some(BanState::NotBanned),
        _ => None,
    }
}
