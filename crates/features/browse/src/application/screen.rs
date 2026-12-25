//! The object of the books list screen: built from the query of the destination, a state a
//! subscriber sees at once, and commands.
//!
//! The list is paginated by page number. Every restart (a new search or sort, a refresh, a
//! change of the sensitive-content value, a change of the session) bumps a generation; a load
//! that finds the generation moved on, or the session scope changed, drops its answer, so an
//! older query never replaces a newer one and an answer fetched for one user is not kept for
//! another.
//!
//! The commands run on the main thread, so they never read the scope: it can wait for a write to
//! the secret store. Only the spawned load reads it, before it asks and after the answer, and
//! never while it holds the lock the commands take.
//!
//! The functions that branch are free functions: the lints of the workspace allow two levels of
//! nesting, and a method of an `impl` already is one.

use std::future::pending;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::{Book, BookPage, ContentError, Loaded};
use gatuno_core::{RequestScope, UserId};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::domain::{Books, DEBOUNCE, Failure, Load, More, Query, Scope, Sort, State, Watcher};

/// What a screen is built over.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The book list.
    pub books: Arc<dyn Books>,
    /// The scope of the session.
    pub scope: Arc<dyn Scope>,
}

/// Whether a restart keeps the books on screen until the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keep {
    /// The books go at once: the query or the rule behind them changed.
    Nothing,
    /// The books stay until the first page arrives (refresh and Retry).
    Books,
}

/// Whether the object takes commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    Closed,
}

/// One page request in flight.
#[derive(Debug, Clone)]
struct Job {
    generation: u64,
    page: u32,
    query: Query,
}

#[derive(Debug)]
struct Current {
    query: Query,
    /// The scope the listed books came under; `None` while there are none.
    held: Option<RequestScope>,
    /// Counts the restarts, so an answer to an older one cannot publish.
    generation: u64,
    /// The next page to ask for: 1 after a restart.
    next: u32,
    load: Option<JoinHandle<()>>,
    debounce: Option<JoinHandle<()>>,
    watches: Option<JoinHandle<()>>,
    phase: Phase,
}

impl Current {
    fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }

    /// Ends the page request in flight and the wait of the debounce.
    fn cancel_work(&mut self) {
        let load = self.load.take();
        load.iter().for_each(JoinHandle::abort);
        let debounce = self.debounce.take();
        debounce.iter().for_each(JoinHandle::abort);
    }

    fn close(&mut self) {
        self.phase = Phase::Closed;
        self.cancel_work();
        let watches = self.watches.take();
        watches.iter().for_each(JoinHandle::abort);
    }
}

#[derive(Debug)]
struct Shared {
    ports: Ports,
    runtime: Handle,
    state: watch::Sender<State>,
    current: Mutex<Current>,
}

/// One books list screen. Dropping it closes it.
#[derive(Debug)]
pub struct Screen {
    shared: Arc<Shared>,
}

impl Screen {
    /// A screen on `query`, loading at once on `runtime`. It returns with the state
    /// [`Load::Loading`], before any I/O.
    #[must_use]
    pub fn open(ports: Ports, runtime: &Handle, query: Query) -> Self {
        // The watchers come before the first load, so a change during it is not missed.
        let sensitive = ports.books.sensitive_content();
        let session = ports.scope.watch();
        let current = Current {
            query: query.clone(),
            held: None,
            generation: 0,
            next: 1,
            load: None,
            debounce: None,
            watches: None,
            phase: Phase::Open,
        };
        let shared = Arc::new(Shared {
            ports,
            runtime: runtime.clone(),
            state: watch::Sender::new(State::opening(query)),
            current: Mutex::new(current),
        });
        begin(&shared, (sensitive, session));
        Self { shared }
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> State {
        self.shared.state.borrow().clone()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<State> {
        self.shared.state.subscribe()
    }

    /// The search command (`BOOK-C3`, `BOOK-G3`): the query shows `text` at once, the list is
    /// emptied, and the first page of it is asked for when `text` stays unchanged for
    /// [`DEBOUNCE`]. A request in flight for the old text is dropped now. The same text does
    /// nothing, and a text that differs only in its outer spaces is shown without a reload.
    /// After the close it does nothing.
    pub fn search(&self, text: &str) {
        let shared = &self.shared;
        when_open(shared, |current| search(shared, current, text));
    }

    /// The sort command (`BOOK-C4`): restarts from page 1 with `sort`. The same sort does
    /// nothing. After the close it does nothing.
    pub fn sort(&self, sort: Sort) {
        let shared = &self.shared;
        when_open(shared, |current| resort(shared, current, sort));
    }

    /// The load more command: asks for the next page when the list is ready and has one. It does
    /// nothing while a page loads, after a failure (Retry is the way out) and after the close.
    pub fn load_more(&self) {
        let shared = &self.shared;
        when_open(shared, |current| more(shared, current));
    }

    /// The refresh command (`BOOK-C2`): reloads from page 1, keeping the books on screen until
    /// the answer. After the close it does nothing.
    pub fn refresh(&self) {
        let shared = &self.shared;
        when_open(shared, |current| restart(shared, current, Keep::Books));
    }

    /// The Retry command: after a failed first page it asks for page 1 again; after a failed
    /// append it asks for that page again. In any other state it does nothing.
    pub fn retry(&self) {
        let shared = &self.shared;
        when_open(shared, |current| retry(shared, current));
    }

    /// Closes the object: ends its watches and drops the request in flight, and makes every
    /// later command do nothing. The state stays at what it was.
    pub fn close(&self) {
        close(&self.shared);
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        close(&self.shared);
    }
}

fn locked(current: &Mutex<Current>) -> MutexGuard<'_, Current> {
    current.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `act` on the current query when the object takes commands.
fn when_open(shared: &Shared, act: impl FnOnce(&mut Current)) {
    let mut current = locked(&shared.current);
    if current.is_open() {
        act(&mut current);
    }
}

fn close(shared: &Shared) {
    locked(&shared.current).close();
}

fn begin(
    shared: &Arc<Shared>,
    watchers: (
        Watcher<gatuno_content::SensitiveContent>,
        Watcher<Option<UserId>>,
    ),
) {
    when_open(shared, |current| {
        let keeping = keep_fresh(Arc::clone(shared), watchers);
        current.watches = Some(shared.runtime.spawn(keeping));
        spawn_load(shared, current, 1);
    });
}

fn search(shared: &Arc<Shared>, current: &mut Current, text: &str) {
    if current.query.search == text {
        return;
    }
    let asked = current.query.term().to_owned();
    text.clone_into(&mut current.query.search);
    if current.query.term() == asked {
        shared
            .state
            .send_modify(|state| text.clone_into(&mut state.query.search));
        return;
    }
    prepare(shared, current, Keep::Nothing);
    let generation = current.generation;
    current.debounce = Some(
        shared
            .runtime
            .spawn(debounced(Arc::clone(shared), generation)),
    );
}

fn resort(shared: &Arc<Shared>, current: &mut Current, sort: Sort) {
    if current.query.sort != sort {
        current.query.sort = sort;
        restart(shared, current, Keep::Nothing);
    }
}

fn more(shared: &Arc<Shared>, current: &mut Current) {
    let ready = matches!(shared.state.borrow().load, Load::Ready(More::Available));
    if ready {
        ask_next(shared, current);
    }
}

fn retry(shared: &Arc<Shared>, current: &mut Current) {
    let load = shared.state.borrow().load;
    match load {
        Load::Failed(_) => restart(shared, current, Keep::Books),
        Load::AppendFailed(_) => ask_next(shared, current),
        Load::Loading | Load::Refreshing | Load::Ready(_) | Load::LoadingMore => {}
    }
}

/// Asks for the page after the last one loaded.
fn ask_next(shared: &Arc<Shared>, current: &mut Current) {
    shared
        .state
        .send_modify(|state| state.load = Load::LoadingMore);
    let page = current.next;
    spawn_load(shared, current, page);
}

/// Ends what is in flight, moves the generation on and shows the new query: the point after
/// which no answer to an older query can publish.
fn prepare(shared: &Shared, current: &mut Current, keep: Keep) {
    current.cancel_work();
    current.generation = current.generation.saturating_add(1);
    current.next = 1;
    if keep == Keep::Nothing {
        current.held = None;
    }
    let query = current.query.clone();
    shared
        .state
        .send_modify(|state| restarted(state, query, keep));
}

fn restarted(state: &mut State, query: Query, keep: Keep) {
    state.query = query;
    if keep == Keep::Nothing || state.books.is_empty() {
        state.books.clear();
        state.total = 0;
        state.load = Load::Loading;
    } else {
        state.load = Load::Refreshing;
    }
}

/// Loads the first page of the query again.
fn restart(shared: &Arc<Shared>, current: &mut Current, keep: Keep) {
    prepare(shared, current, keep);
    spawn_load(shared, current, 1);
}

fn spawn_load(shared: &Arc<Shared>, current: &mut Current, page: u32) {
    let job = Job {
        generation: current.generation,
        page,
        query: current.query.clone(),
    };
    current.load = Some(shared.runtime.spawn(load(Arc::clone(shared), job)));
}

async fn load(shared: Arc<Shared>, job: Job) {
    let request = job.query.page(job.page);
    let asked = shared.ports.scope.current();
    let answer = Box::pin(shared.ports.books.page(&request)).await;
    // Read before the lock is taken. A change after this is told by the watcher of `keep_fresh`.
    let scopes = Scopes {
        asked,
        now: shared.ports.scope.current(),
    };
    when_open(&shared, |current| {
        settle(&shared, current, (&job, scopes, answer));
    });
}

/// Waits out the debounce and loads the first page, unless something moved the generation on.
async fn debounced(shared: Arc<Shared>, generation: u64) {
    tokio::time::sleep(DEBOUNCE).await;
    when_open(&shared, |current| due(&shared, current, generation));
}

fn due(shared: &Arc<Shared>, current: &mut Current, generation: u64) {
    if current.generation == generation {
        // The handle is this task's own: dropping it detaches, it does not abort.
        current.debounce = None;
        spawn_load(shared, current, 1);
    }
}

type Answer = Result<Loaded<BookPage>, ContentError>;

/// The scope of the session when a page was asked for, and when its answer came.
#[derive(Debug)]
struct Scopes {
    asked: RequestScope,
    now: RequestScope,
}

impl Scopes {
    /// Whether the answer, and the books `held` it would join or replace, are all of the session
    /// as it is now.
    fn agree(&self, held: Option<&RequestScope>) -> bool {
        self.asked.is_current(&self.now) && held.is_none_or(|held| held.is_current(&self.now))
    }
}

/// Publishes what a page request found, when it is still the one the list waits for.
fn settle(
    shared: &Arc<Shared>,
    current: &mut Current,
    (job, scopes, answer): (&Job, Scopes, Answer),
) {
    if current.generation != job.generation {
        return;
    }
    current.load = None;
    if !scopes.agree(current.held.as_ref()) {
        restart(shared, current, Keep::Nothing);
        return;
    }
    match answer {
        Ok(loaded) => {
            current.held = Some(scopes.now);
            accept(shared, current, (job.page, &loaded.value));
        }
        Err(error) => reject(shared, job.page, Failure::from(error)),
    }
}

fn accept(shared: &Shared, current: &mut Current, (page, found): (u32, &BookPage)) {
    current.next = page.saturating_add(1);
    let more = if page < found.total_pages && !found.books.is_empty() {
        More::Available
    } else {
        More::Exhausted
    };
    shared.state.send_modify(|state| {
        extend(state, page, found);
        state.load = Load::Ready(more);
    });
}

/// Page 1 replaces the books; a later page appends the books not listed yet, because a book
/// added to the server in between moves the others down a page.
fn extend(state: &mut State, page: u32, found: &BookPage) {
    if page <= 1 {
        state.books.clone_from(&found.books);
    } else {
        let fresh: Vec<Book> = found
            .books
            .iter()
            .filter(|book| !state.books.iter().any(|held| held.book_id == book.book_id))
            .cloned()
            .collect();
        state.books.extend(fresh);
    }
    state.total = found.total;
}

fn reject(shared: &Shared, page: u32, failure: Failure) {
    let load = if page <= 1 {
        Load::Failed(failure)
    } else {
        Load::AppendFailed(failure)
    };
    shared.state.send_modify(|state| state.load = load);
}

/// Reloads from page 1 whenever the sensitive-content value or the signed-in user changes
/// (`BOOK-C9`, and the session scope of the screen). The books go at once: they were fetched under the old
/// rule or for the old user.
async fn keep_fresh(
    shared: Arc<Shared>,
    (mut sensitive, mut session): (
        Watcher<gatuno_content::SensitiveContent>,
        Watcher<Option<UserId>>,
    ),
) {
    loop {
        tokio::select! {
            _ = never_ends(&mut sensitive) => {}
            _ = never_ends(&mut session) => {}
        }
        when_open(&shared, |current| restart(&shared, current, Keep::Nothing));
    }
}

/// The next value of a watcher; when its source is gone it waits for ever, so the task is ended
/// by the screen and does not spin.
async fn never_ends<T: Send>(watcher: &mut Watcher<T>) -> T {
    match watcher.changed().await {
        Some(value) => value,
        None => pending().await,
    }
}
