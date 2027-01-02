//! The object of the books list screen: built from the inputs of the destination, a state a
//! subscriber sees at once, and commands. The filter commands are in `filters`, the lists they
//! choose from in `options` and the layout choice in `layouts`.
//!
//! The list is paginated by page number. Every restart (a new search, sort or filter, a refresh, a
//! change of the sensitive-content value, a change of the session) bumps a generation; a load
//! that finds the generation moved on, or the session scope changed, drops its answer, so an
//! older query never replaces a newer one and an answer fetched for one user is not kept for
//! another.
//!
//! `content` takes the books the sensitive-content setting hides out of a page, so a page can
//! come with nothing to show and not be the last. The list then asks for the next one itself, one
//! at a time and at most [`HIDDEN_RUN`] in a row, and after that load more goes on.
//!
//! The commands run on the main thread, so they never read the scope: it can wait for a write to
//! the secret store. Only the spawned load reads it, before it asks and after the answer, and
//! never while it holds the lock the commands take.
//!
//! The functions that branch are free functions: the lints of the workspace allow two levels of
//! nesting, and a method of an `impl` already is one.

use std::future::pending;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::{Book, BookPage, ContentError, Loaded, SensitiveContent};
use gatuno_core::{Ask, ErrorCode, RequestScope, UserId};
use tokio::runtime::Handle;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use super::layouts::{self, LayoutEdit, Layouts, change};
use super::offline::{
    Found, Since, Verdict, found_after, found_with, judge, mark, turned, without_server,
};
use super::options::Shelves;
use super::{filters, options, readings};
use crate::domain::{
    ActiveFilter, Books, Columns, DEBOUNCE, Draft, Failure, FilterEdit, FocusRequest, HIDDEN_RUN,
    Labels, Launch, Layout, LayoutMode, Load, More, Notice, Opening, Positions, Query, Reach,
    Scope, ServerReach, Sort, Source, State, Watcher,
};

/// What a screen is built over.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The book list.
    pub books: Arc<dyn Books>,
    /// The tag and author lists.
    pub labels: Arc<dyn Labels>,
    /// The layout choice of the device.
    pub layouts: Arc<Layouts>,
    /// How far the user is in the listed books.
    pub positions: Arc<dyn Positions>,
    /// The scope of the session.
    pub scope: Arc<dyn Scope>,
    /// Whether the server answers.
    pub server: Arc<dyn ServerReach>,
}

/// Whether a restart keeps the books on screen until the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Keep {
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
    /// The sensitive-content value the query follows.
    rule: SensitiveContent,
    /// How far it goes for an answer of the server.
    ask: Ask,
    /// [`Current::reconnects`] when the request started.
    reconnects: u64,
}

#[derive(Debug)]
pub(super) struct Current {
    pub(super) query: Query,
    /// The draft of the filter sheet, while it is open.
    pub(super) draft: Option<Draft>,
    /// The sensitive-content value the filter follows.
    pub(super) rule: SensitiveContent,
    /// The tags and the authors.
    pub(super) shelves: Shelves,
    /// The focus an intent asked for and the screen did not take yet.
    pub(super) focus: Option<FocusRequest>,
    /// The nonce of the last intent applied.
    pub(super) applied: Option<u64>,
    /// Whether the server answers, as `http` said last.
    pub(super) reach: Reach,
    /// How far the next request of a page goes: the user asked again, or the app loads on its own.
    ask: Ask,
    /// What the last answer to page 1 was.
    pub(super) found: Found,
    /// Counts how often the server was found to answer again.
    pub(super) reconnects: u64,
    /// The scope the listed books came under; `None` while there are none.
    held: Option<RequestScope>,
    /// Counts the restarts, so an answer to an older one cannot publish.
    generation: u64,
    /// The next page to ask for: 1 after a restart.
    next: u32,
    /// How many of the last pages showed nothing new because of hidden books.
    hidden_run: u32,
    load: Option<JoinHandle<()>>,
    debounce: Option<JoinHandle<()>>,
    /// The watchers' task and the one of the readings.
    watches: Vec<JoinHandle<()>>,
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
        self.shelves.cancel();
        let watches = std::mem::take(&mut self.watches);
        watches.iter().for_each(JoinHandle::abort);
    }
}

#[derive(Debug)]
pub(super) struct Shared {
    pub(super) ports: Ports,
    pub(super) runtime: Handle,
    pub(super) state: watch::Sender<State>,
    /// Told when a page of books was published.
    pub(super) listed: Notify,
    current: Mutex<Current>,
}

/// One books list screen. Dropping it closes it.
#[derive(Debug)]
pub struct Screen {
    shared: Arc<Shared>,
}

impl Screen {
    /// A screen on `opening`, loading at once on `runtime`. It returns with the state
    /// [`Load::Loading`], before any I/O. An intent that was not applied before is part of the
    /// first load.
    #[must_use]
    pub fn open(ports: Ports, runtime: &Handle, opening: Opening) -> Self {
        // The watchers come before the first load, so a change during it is not missed.
        let watchers = Watchers::of(&ports);
        let now = (ports.books.sensitive_content_now(), ports.server.current());
        let current = opened(opening, now);
        let mut state = State::opening(current.query.clone());
        state.layout = ports.layouts.current();
        filters::show(&mut state, &current);
        let shared = shared_over(ports, runtime, (state, current));
        begin(&shared, watchers);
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
    /// nothing while a page loads, after a failure (Retry is the way out), while paging is paused
    /// ([`Notice::PagingPaused`], `BOOK-O3`) and after the close.
    pub fn load_more(&self) {
        let shared = &self.shared;
        when_open(shared, |current| more(shared, current));
    }

    /// The refresh command (`BOOK-C2`): reloads from page 1, keeping the books on screen until
    /// the answer. It asks the server also while that is known to be away; when no answer comes,
    /// the list switches to the saved books (`BOOK-O2`). After the close it does nothing.
    pub fn refresh(&self) {
        let shared = &self.shared;
        when_open(shared, |current| reload(shared, current));
    }

    /// The Retry command: after a failed first page it asks for page 1 again; after a failed
    /// append it asks for that page again. In any other state it does nothing.
    pub fn retry(&self) {
        let shared = &self.shared;
        when_open(shared, |current| retry(shared, current));
    }

    /// Opens the filter sheet on a draft of the applied filter (`BOOK-C5`) and loads the tag and
    /// author lists. While it is open it does nothing, so a rotation that draws the other sheet
    /// keeps the draft (`BOOK-C7`). After the close of the screen it does nothing.
    pub fn open_filters(&self) {
        let shared = &self.shared;
        when_open(shared, |current| filters::open(shared, current));
    }

    /// Changes the draft; the list does not follow. It does nothing with no sheet open, for a tag
    /// or author that is not in the lists, and for a sensitive-content class while the setting
    /// hides them.
    pub fn edit_filter(&self, edit: &FilterEdit) {
        let shared = &self.shared;
        when_open(shared, |current| filters::edit(shared, current, edit));
    }

    /// The Clear command: empties the draft. The list follows on Apply.
    pub fn clear_filters(&self) {
        let shared = &self.shared;
        when_open(shared, |current| filters::clear(shared, current));
    }

    /// Closes the sheet and forgets the draft.
    pub fn cancel_filters(&self) {
        let shared = &self.shared;
        when_open(shared, |current| filters::cancel(shared, current));
    }

    /// The Apply command: closes the sheet and restarts from page 1 with the draft, together with
    /// a search still waiting. A draft that asks for the same books loads nothing.
    pub fn apply_filters(&self) {
        let shared = &self.shared;
        when_open(shared, |current| filters::apply(shared, current));
    }

    /// Takes one applied value out and restarts from page 1 (`BOOK-C6`). A value that is not
    /// applied any more, such as a second tap on its chip, does nothing.
    pub fn remove_filter(&self, active: &ActiveFilter) {
        let shared = &self.shared;
        when_open(shared, |current| filters::remove(shared, current, active));
    }

    /// Asks again for the tag or author lists that failed.
    pub fn retry_options(&self) {
        let shared = &self.shared;
        when_open(shared, |current| options::retry_failed(shared, current));
    }

    /// Sets the layout of the device (`BOOK-C8`). The books stay.
    pub fn set_layout(&self, mode: LayoutMode) {
        choose_layout(&self.shared, LayoutEdit::Mode(mode));
    }

    /// Sets the column count of the device (`BOOK-C8`). The books stay.
    pub fn set_columns(&self, columns: Columns) {
        choose_layout(&self.shared, LayoutEdit::Columns(columns));
    }

    /// Applies a launch intent to the open list (`BOOK-C10`): one with the nonce applied last is
    /// the same opening sent again and does nothing. Only that nonce is compared, and the nonces
    /// need not grow, so an older one is a new opening. The search text and the filter stay.
    pub fn launch(&self, launch: Launch) {
        let shared = &self.shared;
        when_open(shared, |current| relaunch(shared, current, launch));
    }

    /// The screen took the focus the intent `nonce` asked for, so it is not asked for again. The
    /// nonce of an older intent leaves a newer request alone.
    pub fn focus_taken(&self, nonce: u64) {
        let shared = &self.shared;
        when_open(shared, |current| focused(shared, current, nonce));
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

/// The screen as its tasks share it.
fn shared_over(ports: Ports, runtime: &Handle, (state, current): (State, Current)) -> Arc<Shared> {
    Arc::new(Shared {
        ports,
        runtime: runtime.clone(),
        state: watch::Sender::new(state),
        listed: Notify::new(),
        current: Mutex::new(current),
    })
}

/// What the screen holds before its first load.
fn opened(opening: Opening, (rule, reach): (SensitiveContent, Reach)) -> Current {
    let launch = opening.fresh();
    let mut query = opening.query;
    query.sort = launch.and_then(|launch| launch.sort).unwrap_or(query.sort);
    let mut current = Current {
        query,
        draft: None,
        rule,
        shelves: Shelves::new(),
        focus: launch.and_then(|launch| launch.focus_request()),
        applied: launch.map(|launch| launch.nonce).or(opening.applied),
        reach,
        ask: Ask::Saved,
        found: Found::Nothing,
        reconnects: 0,
        held: None,
        generation: 0,
        next: 1,
        hidden_run: 0,
        load: None,
        debounce: None,
        watches: Vec::new(),
        phase: Phase::Open,
    };
    filters::follow_rule(&mut current, rule);
    current
}

fn locked(current: &Mutex<Current>) -> MutexGuard<'_, Current> {
    current.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Runs `act` on the current query when the object takes commands.
pub(super) fn when_open(shared: &Shared, act: impl FnOnce(&mut Current)) {
    let mut current = locked(&shared.current);
    if current.is_open() {
        act(&mut current);
    }
}

fn close(shared: &Shared) {
    locked(&shared.current).close();
}

/// What the screen follows besides its commands.
#[derive(Debug)]
struct Watchers {
    sensitive: Watcher<SensitiveContent>,
    session: Watcher<Option<UserId>>,
    layout: watch::Receiver<Option<Layout>>,
    reach: Watcher<Reach>,
    /// The saves, which the task of the readings takes.
    saved: Option<Watcher<()>>,
}

impl Watchers {
    fn of(ports: &Ports) -> Self {
        Self {
            sensitive: ports.books.sensitive_content(),
            session: ports.scope.watch(),
            layout: ports.layouts.watch(),
            reach: ports.server.watch(),
            saved: Some(ports.positions.watch()),
        }
    }
}

fn spawn_readings(shared: &Arc<Shared>, saved: Watcher<()>) -> JoinHandle<()> {
    let following = readings::follow(Arc::clone(shared), saved);
    shared.runtime.spawn(following)
}

fn begin(shared: &Arc<Shared>, mut watchers: Watchers) {
    layouts::begin(&shared.ports.layouts);
    when_open(shared, |current| {
        let saved = watchers.saved.take();
        let following = follow(Arc::clone(shared), watchers);
        current.watches.push(shared.runtime.spawn(following));
        current
            .watches
            .extend(saved.map(|saved| spawn_readings(shared, saved)));
        spawn_load(shared, current, 1);
    });
}

fn choose_layout(shared: &Shared, edit: LayoutEdit) {
    when_open(shared, |_| {
        change(&shared.ports.layouts, edit);
        draw_layout(shared);
    });
}

fn draw_layout(shared: &Shared) {
    let layout = shared.ports.layouts.current();
    shared.state.send_if_modified(|state| {
        let before = std::mem::replace(&mut state.layout, layout);
        before != layout
    });
}

fn focused(shared: &Shared, current: &mut Current, nonce: u64) {
    if current.focus.is_some_and(|focus| focus.nonce == nonce) {
        current.focus = None;
        filters::redraw(shared, current);
    }
}

fn relaunch(shared: &Arc<Shared>, current: &mut Current, launch: Launch) {
    if current.applied == Some(launch.nonce) {
        return;
    }
    current.applied = Some(launch.nonce);
    current.focus = launch.focus_request().or(current.focus);
    let sort = launch.sort.unwrap_or(current.query.sort);
    if sort == current.query.sort {
        filters::redraw(shared, current);
    } else {
        resort(shared, current, sort);
    }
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
    let (load, notice) = {
        let state = shared.state.borrow();
        (state.load, state.notice)
    };
    let ready = matches!(load, Load::Ready(More::Available | More::OnRequest));
    if ready && notice != Some(Notice::PagingPaused) {
        ask_next(shared, current);
    }
}

fn retry(shared: &Arc<Shared>, current: &mut Current) {
    let load = shared.state.borrow().load;
    match load {
        Load::Failed(_) => reload(shared, current),
        Load::AppendFailed(_) => {
            current.ask = Ask::Server;
            ask_next(shared, current);
        }
        Load::Loading | Load::Refreshing | Load::Ready(_) | Load::LoadingMore => {}
    }
}

/// Page 1 again, because the user asked for it.
fn reload(shared: &Arc<Shared>, current: &mut Current) {
    current.ask = Ask::Server;
    restart(shared, current, Keep::Books);
}

/// Asks for the page after the last one loaded, for a command or a reconnect.
pub(super) fn ask_next(shared: &Arc<Shared>, current: &mut Current) {
    current.hidden_run = 0;
    put_load(shared, current, loading_after);
    let page = current.next;
    spawn_load(shared, current, page);
}

/// Changes where the list is in loading, and with it what it says of being offline.
fn put_load(shared: &Shared, current: &Current, load: impl FnOnce(&State) -> Load) {
    shared.state.send_modify(|state| {
        state.load = load(state);
        mark(state, current);
    });
}

/// The load of a next page: with no book listed it is what the first books wait for.
const fn loading_after(state: &State) -> Load {
    if state.books.is_empty() {
        Load::Loading
    } else {
        Load::LoadingMore
    }
}

/// Ends what is in flight, moves the generation on and shows the new query: the point after
/// which no answer to an older query can publish.
fn prepare(shared: &Shared, current: &mut Current, keep: Keep) {
    current.cancel_work();
    current.generation = current.generation.saturating_add(1);
    current.next = 1;
    current.hidden_run = 0;
    if keep == Keep::Nothing {
        current.held = None;
        current.found = Found::Nothing;
    }
    shared.state.send_modify(|state| {
        filters::show(state, current);
        restarted(state, keep);
        mark(state, current);
    });
}

fn restarted(state: &mut State, keep: Keep) {
    if keep == Keep::Nothing || state.books.is_empty() {
        state.books.clear();
        state.readings.clear();
        state.total = 0;
        state.load = Load::Loading;
    } else {
        state.load = Load::Refreshing;
    }
}

/// Loads the first page of the query again.
pub(super) fn restart(shared: &Arc<Shared>, current: &mut Current, keep: Keep) {
    prepare(shared, current, keep);
    spawn_load(shared, current, 1);
}

fn spawn_load(shared: &Arc<Shared>, current: &mut Current, page: u32) {
    let wanted = std::mem::take(&mut current.ask);
    let job = Job {
        generation: current.generation,
        page,
        query: current.query.clone(),
        rule: current.rule,
        ask: ask_for(current, page, wanted),
        reconnects: current.reconnects,
    };
    current.load = Some(shared.runtime.spawn(load(Arc::clone(shared), job)));
}

/// A saved page cannot continue a server list, so only the server is of use for it.
fn ask_for(current: &Current, page: u32, wanted: Ask) -> Ask {
    if page > 1 && current.found == Found::Page(Source::Server) {
        Ask::Server
    } else {
        wanted
    }
}

async fn load(shared: Arc<Shared>, job: Job) {
    let request = job.query.page(job.page);
    let asked = shared.ports.scope.current();
    let answer = Box::pin(shared.ports.books.page(&request, job.ask)).await;
    if job.page > 1 && without_server(&answer) {
        // Whether the page failed or the server went is known when the check of the server that
        // the failed request started has ended.
        shared.ports.server.settled().await;
    }
    // Read before the lock is taken. A change after this is told by the watcher of `follow`.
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

/// The scope of the session when something was asked for, and when its answer came.
#[derive(Debug)]
pub(super) struct Scopes {
    pub(super) asked: RequestScope,
    pub(super) now: RequestScope,
}

impl Scopes {
    /// Whether the answer, and the books `held` it would join or replace, are all of the session
    /// as it is now.
    pub(super) fn agree(&self, held: Option<&RequestScope>) -> bool {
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
    if shared.ports.books.sensitive_content_now() != job.rule {
        // Asked under another value: the watcher tells the change and `react` starts again.
        return;
    }
    if !scopes.agree(current.held.as_ref()) {
        restart(shared, current, Keep::Nothing);
        return;
    }
    // A request that could not connect moved the value already; its watcher may not have run yet.
    current.reach = shared.ports.server.current();
    let listed = shared.state.borrow().books.len();
    match judge(
        current,
        (job.page, since(current, job.reconnects), listed),
        &answer,
    ) {
        Verdict::Restart => restart(shared, current, Keep::Books),
        Verdict::Cut => put_load(shared, current, |_| Load::Ready(More::Available)),
        Verdict::Slow => reject(shared, current, (job.page, SLOW)),
        Verdict::Take => take(shared, current, (job.page, scopes.now, answer)),
    }
}

/// A request that timed out on a server that is there.
const SLOW: Failure = Failure::Code(ErrorCode::Transient);

/// What happened to the server since `reconnects` was counted.
pub(super) const fn since(current: &Current, reconnects: u64) -> Since {
    if current.reconnects == reconnects {
        Since::Same
    } else {
        Since::Reconnected
    }
}

fn take(
    shared: &Arc<Shared>,
    current: &mut Current,
    (page, now, answer): (u32, RequestScope, Answer),
) {
    match answer {
        Ok(loaded) => {
            current.held = Some(now);
            current.found = found_with(current.found, page, loaded.origin);
            accept(shared, current, (page, &loaded.value));
        }
        Err(error) => reject(shared, current, (page, Failure::from(error))),
    }
}

/// What follows a page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// The list rests.
    Rest(More),
    /// Hidden books left the page with nothing new: the next one is asked for at once.
    GoOn,
}

fn accept(shared: &Arc<Shared>, current: &mut Current, (page, found): (u32, &BookPage)) {
    current.next = page.saturating_add(1);
    current.hidden_run = if shows_nothing_new(&shared.state.borrow().books, page, found) {
        current.hidden_run.saturating_add(1)
    } else {
        0
    };
    let step = step_after(current.hidden_run, (page, found));
    shared.state.send_modify(|state| {
        extend(state, page, found);
        state.load = load_after(state, step);
        mark(state, current);
    });
    shared.listed.notify_one();
    if step == Step::GoOn {
        let next = current.next;
        spawn_load(shared, current, next);
    }
}

const fn load_after(state: &State, step: Step) -> Load {
    match step {
        Step::Rest(more) => Load::Ready(more),
        Step::GoOn => loading_after(state),
    }
}

/// Whether books of the page are hidden and none of the others is new to the `listed` ones. Page 1
/// replaces those, so all its books are new.
fn shows_nothing_new(listed: &[Book], page: u32, found: &BookPage) -> bool {
    let listed = if page <= 1 { &[] } else { listed };
    found.hidden > 0 && !found.books.iter().any(|book| is_new(listed, book))
}

fn is_new(listed: &[Book], book: &Book) -> bool {
    !listed.iter().any(|held| held.book_id == book.book_id)
}

/// The end is decided by the page as it was answered: one with no book at all, or the last one.
const fn step_after(hidden_run: u32, (page, found): (u32, &BookPage)) -> Step {
    let none = found.books.is_empty() && found.hidden == 0;
    if none || page >= found.total_pages {
        Step::Rest(More::Exhausted)
    } else if hidden_run == 0 {
        Step::Rest(More::Available)
    } else if hidden_run < HIDDEN_RUN {
        Step::GoOn
    } else {
        Step::Rest(More::OnRequest)
    }
}

/// Page 1 replaces the books; a later page appends to them. A book that is listed already is left
/// out: one added to the server in between moves the others down a page. So no book is ever listed
/// twice, also when one page repeats it, and its id is a key of the list.
fn extend(state: &mut State, page: u32, found: &BookPage) {
    if page <= 1 {
        state.books.clear();
    }
    found.books.iter().for_each(|book| append(state, book));
    state.total = found.total;
}

fn append(state: &mut State, book: &Book) {
    if is_new(&state.books, book) {
        state.books.push(book.clone());
    }
}

/// With no book listed there is nothing to append to, whatever the page.
const fn failed_after(state: &State, page: u32, failure: Failure) -> Load {
    if page <= 1 || state.books.is_empty() {
        Load::Failed(failure)
    } else {
        Load::AppendFailed(failure)
    }
}

fn reject(shared: &Shared, current: &mut Current, (page, failure): (u32, Failure)) {
    let listed = shared.state.borrow().books.len();
    current.found = found_after(current.found, listed, failure);
    put_load(shared, current, |state| failed_after(state, page, failure));
}

/// What changed outside the screen.
#[derive(Debug)]
enum Change {
    /// The sensitive-content value.
    Rule(SensitiveContent),
    /// The signed-in user.
    User,
    /// The layout choice: it was read, or another screen changed it.
    Layout,
    /// The reachability of the server.
    Reach(Reach),
}

/// Follows the watchers until the screen ends it.
async fn follow(shared: Arc<Shared>, mut watchers: Watchers) {
    loop {
        let change = next_change(&mut watchers).await;
        when_open(&shared, |current| react(&shared, current, &change));
    }
}

async fn next_change(watchers: &mut Watchers) -> Change {
    tokio::select! {
        rule = never_ends(&mut watchers.sensitive) => Change::Rule(rule),
        _ = never_ends(&mut watchers.session) => Change::User,
        () = layout_changed(&mut watchers.layout) => Change::Layout,
        reach = never_ends(&mut watchers.reach) => Change::Reach(reach),
    }
}

/// Reloads from page 1 when the sensitive-content value or the signed-in user changed
/// (`BOOK-C9`, and the session scope of the screen). The books go at once: they were fetched
/// under the old rule or for the old user. The reachability has its own rules, in `offline`.
fn react(shared: &Arc<Shared>, current: &mut Current, change: &Change) {
    match change {
        Change::Rule(rule) => filters::follow_rule(current, *rule),
        Change::User => options::change_user(shared, current),
        Change::Layout => return draw_layout(shared),
        Change::Reach(reach) => return turned(shared, current, *reach),
    }
    restart(shared, current, Keep::Nothing);
}

async fn layout_changed(layout: &mut watch::Receiver<Option<Layout>>) {
    if layout.changed().await.is_err() {
        pending::<()>().await;
    }
}

/// The next value of a watcher; when its source is gone it waits for ever, so the task is ended
/// by the screen and does not spin.
pub(super) async fn never_ends<T: Send>(watcher: &mut Watcher<T>) -> T {
    match watcher.changed().await {
        Some(value) => value,
        None => pending().await,
    }
}
