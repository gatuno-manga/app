//! One device: the real store, `progress`, its triggers and the reader screen, with a session and
//! signals the driver sets.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

use gatuno_content::Content;
use gatuno_core::{Generation, RequestScope, UserId};
use gatuno_progress::{
    Conditions, Progress, Scope, ScopeSource, Server as Link, Shown, StoredProgress, SyncServer,
    SyncSignals, Syncing, UserKey,
};
use gatuno_reader::application::{Screen, Start};
use gatuno_reader::domain::State;
use gatuno_store::rusqlite::{self, Row};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::in_memory_store;
use gatuno_testkit::time::Instant;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use super::common::chapter;
use super::model::Server;
use super::ports::{Death, ports};
use super::server::{Api, Line, Position, Reading, User, locked};

/// The key of a user of the test: 0 is the guest.
#[must_use]
pub fn key(number: usize) -> UserKey {
    let ids = ["a1", "b2"];
    let found = number.checked_sub(1).and_then(|index| ids.get(index));
    found.map_or(UserKey::Guest, |suffix| {
        let text = format!("123e4567-e89b-12d3-a456-4266141740{suffix}");
        UserKey::User(UserId::new(&text).expect("id"))
    })
}

/// The number of a user of the test.
#[must_use]
pub fn user_number(user: &UserKey) -> usize {
    (1..=2).find(|number| key(*number) == *user).unwrap_or(0)
}

fn scope(generation: u64, user: &UserKey) -> Scope {
    let account = match user {
        UserKey::Guest => None,
        UserKey::User(account) => Some(account.clone()),
    };
    Scope::new(&RequestScope::new(Generation::new(generation), account))
}

/// The scope of nobody.
#[must_use]
pub fn guest(generation: u64) -> Scope {
    scope(generation, &UserKey::Guest)
}

/// What the triggers watch, as the test sets it.
#[derive(Debug, Clone, Copy)]
pub struct Values {
    /// The values the port gives.
    pub conditions: Conditions,
}

/// The session of a device, as the test sets it.
#[derive(Debug)]
pub struct Switch {
    scope: Mutex<Scope>,
    /// The signals, which wake at every change of the session too.
    pub values: watch::Sender<Values>,
}

impl Switch {
    fn new(scope: Scope) -> Self {
        let conditions = Conditions {
            server: Link::Reachable,
            app: Shown::Foreground,
        };
        Self {
            scope: Mutex::new(scope),
            values: watch::Sender::new(Values { conditions }),
        }
    }

    /// Sets the session.
    pub fn set(&self, scope: Scope) {
        *locked(&self.scope) = scope;
        self.values.send_modify(|_| {});
    }
}

impl ScopeSource for Switch {
    fn current(&self) -> Scope {
        locked(&self.scope).clone()
    }
}

#[derive(Debug)]
struct Signals(watch::Receiver<Values>);

impl SyncSignals for Signals {
    fn conditions(&self) -> Conditions {
        self.0.borrow().conditions
    }

    fn changed(&mut self) -> Pin<Box<dyn Future<Output = Option<()>> + Send + '_>> {
        Box::pin(async move { self.0.changed().await.ok() })
    }
}

/// What happened to the open chapter, in order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Seen {
    /// The screen was told to show this page, at this moment.
    Page(u32, Instant),
    /// The user moved or left.
    Moved,
}

/// The open chapter.
#[derive(Debug)]
pub struct Open {
    /// The screen.
    pub screen: Screen,
    /// The chapter.
    pub chapter: u32,
    /// Who opened it.
    pub user: usize,
    /// Whether it was opened at a given page.
    pub restored: Option<u32>,
    /// What happened to it.
    pub seen: Arc<Mutex<Vec<Seen>>>,
    watcher: JoinHandle<()>,
}

impl Drop for Open {
    fn drop(&mut self) {
        self.watcher.abort();
    }
}

async fn watching(mut states: watch::Receiver<State>, seen: Arc<Mutex<Vec<Seen>>>) {
    let mut last = None;
    loop {
        let page = match &*states.borrow_and_update() {
            State::Loaded(loaded) => Some(loaded.start_page),
            _ => None,
        };
        if page.is_some() && page != last {
            last = page;
            let told = page.map(|page| Seen::Page(page, Instant::now()));
            locked(&seen).extend(told);
        }
        if states.changed().await.is_err() {
            break;
        }
    }
}

/// A held move: the opening it is of, who reads, and the chapter.
#[derive(Debug, Clone, Copy)]
pub struct Owed {
    /// The opening.
    pub opening: u64,
    /// The user.
    pub user: usize,
    /// The chapter.
    pub chapter: u32,
}

/// A device.
#[derive(Debug)]
pub struct Device {
    /// What a request touches.
    pub line: Arc<Line>,
    /// Its object.
    pub progress: Progress,
    /// The session's generation.
    pub generation: u64,
    /// Who is signed in, 0 for the guest.
    pub user: usize,
    /// The open chapter.
    pub open: Option<Open>,
    /// The last chapter and page shown, for a screen restored after a death.
    pub left_at: Option<(u32, u32)>,
    /// The death of the process as its reader is told.
    pub death: Arc<Death>,
    /// The openings made.
    pub openings: u64,
    /// A move that was held while a position was on its way to the reader, which the reader has
    /// to save once it has seen it.
    pub owed: Option<Owed>,
    server: Arc<Mutex<Server>>,
    syncing: Option<Syncing>,
}

fn object(line: &Line) -> Progress {
    let scopes: Arc<dyn ScopeSource> = Arc::<Switch>::clone(&line.switch);
    let store = StoredProgress::new(Arc::clone(&line.database), Arc::clone(&scopes));
    Progress::new(Arc::new(store), scopes)
}

impl Device {
    /// A device the first user signed in on, with its app running.
    #[must_use]
    pub fn new(number: usize, server: Arc<Mutex<Server>>) -> Self {
        let sets = [Content::set(), Progress::set()];
        let line = Arc::new(Line {
            device: number,
            faults: Mutex::new(VecDeque::new()),
            reading: Mutex::new(None),
            died: Mutex::new(false),
            switch: Arc::new(Switch::new(scope(0, &key(1)))),
            database: Arc::new(in_memory_store(&sets).expect("store")),
        });
        let mut device = Self {
            progress: object(&line),
            line,
            generation: 0,
            user: 1,
            open: None,
            left_at: None,
            death: Arc::default(),
            openings: 0,
            owed: None,
            server,
            syncing: None,
        };
        device.start();
        device
    }

    fn start(&mut self) {
        let api: Arc<dyn SyncServer> = Arc::new(Api {
            server: Arc::clone(&self.server),
            line: Arc::clone(&self.line),
        });
        let signals: Box<dyn SyncSignals> = Box::new(Signals(self.line.switch.values.subscribe()));
        let syncing = self.progress.start_sync(&Handle::current(), (api, signals));
        self.syncing = Some(syncing);
    }

    /// Closes the open chapter.
    pub fn close(&mut self) {
        if let Some(open) = self.open.take() {
            self.left_at = Some((open.chapter, open.screen.current_page()));
            open.screen.close();
        }
        *locked(&self.line.reading) = None;
    }

    /// Another user signs in, or the guest. A guest who signs in keeps the chapter open; a
    /// session that ends closes it, as the app does.
    pub fn sign(&mut self, user: usize) {
        // Nobody signs out who is not signed in.
        if user == 0 && self.user == 0 {
            return;
        }
        if self.user != 0 {
            self.close();
            self.left_at = None;
        }
        self.generation = self.generation.saturating_add(1);
        self.user = user;
        self.line.switch.set(scope(self.generation, &key(user)));
    }

    /// The process dies and starts again.
    pub fn restart(&mut self) {
        self.syncing = None;
        if let Some(open) = self.open.take() {
            self.left_at = Some((open.chapter, open.screen.current_page()));
        }
        *locked(&self.line.reading) = None;
        *locked(&self.line.died) = false;
        self.death = Arc::default();
        self.progress = object(&self.line);
        self.start();
    }

    /// Opens `number`, at `page` when the screen kept one.
    pub fn open(&mut self, number: u32, page: Option<u32>) {
        self.close();
        self.openings = self.openings.saturating_add(1);
        self.death.waiting.store(false, Ordering::SeqCst);
        *locked(&self.line.reading) = Some(Reading {
            opening: self.openings,
            chapter: number,
            user: User::Still,
            position: Position::Local,
        });
        let start = Start {
            chapter: chapter(number),
            page,
        };
        let ports = ports(&self.progress, &self.death);
        let screen = Screen::open(ports, &Handle::current(), start);
        let seen = Arc::new(Mutex::new(Vec::new()));
        let watcher = tokio::spawn(watching(screen.watch(), Arc::clone(&seen)));
        self.open = Some(Open {
            screen,
            chapter: number,
            user: self.user,
            restored: page,
            seen,
            watcher,
        });
    }

    /// The user did something with the open chapter.
    pub fn moved(&self) {
        if let Some(open) = &self.open {
            locked(&open.seen).push(Seen::Moved);
        }
        if let Some(reading) = locked(&self.line.reading).as_mut() {
            reading.user = User::Moved;
        }
    }

    /// The row stored under exactly this user: its page, whether it waits and its completion.
    #[must_use]
    pub fn own(&self, user: usize, number: &str) -> Option<Stored> {
        let connection = self.line.database.connection();
        let sql = "SELECT page, sync_state, completion FROM progress_entries \
                   WHERE user_key = ?1 AND chapter_id = ?2";
        let found = connection.query_row(sql, [key(user).as_text(), number], stored);
        drop(connection);
        found.ok()
    }
}

/// The stamps of the rows a store holds as the server's.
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
