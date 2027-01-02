//! One device of the randomised test: the real store and object, and a reader that does as
//! #943 will.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use gatuno_content::Content;
use gatuno_progress::{Elsewhere, Opening, Progress, Scope, ScopeSource, StoredProgress};
use gatuno_store::rusqlite::{self, Row};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::in_memory_store;
use gatuno_testkit::time::timeout;

use super::common::scope_at;
use super::server::key;

/// The session of a device, as the test sets it.
#[derive(Debug)]
pub struct Switch(Mutex<Scope>);

impl Switch {
    /// # Panics
    /// Never: no holder panics.
    pub fn set(&self, scope: Scope) {
        *self.0.lock().expect("lock") = scope;
    }
}

impl ScopeSource for Switch {
    fn current(&self) -> Scope {
        self.0.lock().expect("lock").clone()
    }
}

/// The open chapter.
#[derive(Debug)]
pub struct Reader {
    /// The chapter.
    pub chapter: u32,
    /// Who opened it.
    pub user: usize,
    /// The page it shows.
    pub page: u32,
    /// Its registration, as #943 makes it; none for a reader of today.
    pub opening: Option<Opening>,
    /// What it was told and did not look at.
    pub news: Option<Elsewhere>,
}

/// A device.
#[derive(Debug)]
pub struct Device {
    /// Its store.
    pub database: Arc<Database>,
    /// Its session.
    pub switch: Arc<Switch>,
    /// Its object.
    pub progress: Progress,
    /// The session's generation.
    pub generation: u64,
    /// Who is signed in, 0 for the guest.
    pub user: usize,
    /// The open chapter.
    pub reader: Option<Reader>,
}

fn object(database: &Arc<Database>, switch: &Arc<Switch>) -> Progress {
    let scopes: Arc<dyn ScopeSource> = Arc::<Switch>::clone(switch);
    let store = StoredProgress::new(Arc::clone(database), Arc::clone(&scopes));
    Progress::new(Arc::new(store), scopes)
}

impl Default for Device {
    fn default() -> Self {
        Self::new()
    }
}

impl Device {
    /// A device the first user signed in on.
    ///
    /// # Panics
    /// When the store cannot be opened.
    #[must_use]
    pub fn new() -> Self {
        let sets = [Content::set(), Progress::set()];
        let database = Arc::new(in_memory_store(&sets).expect("store"));
        let switch = Arc::new(Switch(Mutex::new(scope_at(0, &key(1)))));
        Self {
            progress: object(&database, &switch),
            database,
            switch,
            generation: 0,
            user: 1,
            reader: None,
        }
    }

    /// Another user signs in, or the guest.
    pub fn sign(&mut self, user: usize) {
        self.generation = self.generation.saturating_add(1);
        self.user = user;
        self.switch.set(scope_at(self.generation, &key(user)));
        self.reader = None;
    }

    /// The process dies and starts again.
    pub fn restart(&mut self) {
        self.reader = None;
        self.progress = object(&self.database, &self.switch);
    }

    /// The row stored under exactly this user: its page, whether it waits and its completion.
    ///
    /// # Panics
    /// Never: the statement is constant.
    #[must_use]
    pub fn own(&self, user: usize, chapter: &str) -> Option<Stored> {
        let connection = self.database.connection();
        let sql = "SELECT page, sync_state, completion FROM progress_entries \
                   WHERE user_key = ?1 AND chapter_id = ?2";
        let found = connection.query_row(sql, [key(user).as_text(), chapter], stored);
        drop(connection);
        found.ok()
    }
}

impl Device {
    /// The stamps of the rows the store holds as the server's.
    ///
    /// # Panics
    /// Never: the statement is constant.
    #[must_use]
    pub fn had(&self) -> Vec<String> {
        stamps(&self.database)
    }
}

/// The stamps of the rows a store holds as the server's.
///
/// # Panics
/// Never: the statement is constant.
#[must_use]
pub fn stamps(database: &Database) -> Vec<String> {
    let connection = database.connection();
    let sql = "SELECT server_stamp FROM progress_entries \
                   WHERE sync_state = 'synced' AND server_stamp IS NOT NULL";
    let mut statement = connection.prepare(sql).expect("sql");
    let rows = statement.query_map([], stamped).expect("query");
    let found = rows.map(|each| each.expect("stamp")).collect();
    drop(statement);
    drop(connection);
    found
}

fn stamped(row: &Row<'_>) -> rusqlite::Result<String> {
    row.get(0)
}

/// The page of a stored row, whether it waits and its completion.
pub type Stored = (u32, String, String);

fn stored(row: &Row<'_>) -> rusqlite::Result<Stored> {
    Ok((row.get(0)?, row.get(1)?, row.get(2)?))
}

/// Takes what the reader was told since it last looked.
pub async fn listen(reader: &mut Reader) {
    let Some(opening) = reader.opening.as_mut() else {
        return;
    };
    let told = timeout(Duration::ZERO, opening.news()).await;
    reader.news = told.ok().flatten().or(reader.news);
}
