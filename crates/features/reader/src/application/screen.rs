//! The object of the reader screen (decision 10): built from the inputs of the destination, a
//! state a subscriber sees at once, commands, and one session at a time.
//!
//! The functions that branch are free functions: the lints of the workspace allow two levels of
//! nesting, and a method of an `impl` already is one.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::ChapterId;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::application::reporting::{Flusher, Reporter};
use crate::application::session::{Ports, Session, Unopened};
use crate::domain::{PageError, State};

/// What a screen is built from: the chapter and the page of the destination.
#[derive(Debug, Clone)]
pub struct Start {
    /// The chapter.
    pub chapter: ChapterId,
    /// The page it opens at. `None` when the destination gave none: the page kept in `progress`
    /// for the chapter then, or 0 when there is none.
    pub page: Option<u32>,
}

/// Whether the object takes commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    Closed,
}

/// The chapter the object shows, and what loads it.
#[derive(Debug)]
struct Current {
    start: Start,
    /// Counts the loads, so a load that was replaced cannot publish.
    generation: u64,
    session: Option<Arc<Session>>,
    /// The reports of the session; it ends with the session, which flushes them.
    reporter: Option<Reporter>,
    load: Option<JoinHandle<()>>,
    phase: Phase,
}

impl Current {
    fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }

    /// Ends the session and the load in flight.
    fn stop(&mut self) {
        self.session = None;
        self.reporter = None;
        let load = self.load.take();
        load.iter().for_each(JoinHandle::abort);
    }

    fn close(&mut self, epoch: &watch::Sender<u64>) {
        self.phase = Phase::Closed;
        self.stop();
        epoch.send_modify(bump);
    }

    fn open_session(&self) -> Result<Arc<Session>, PageError> {
        match self.phase {
            Phase::Closed => Err(PageError::Closed),
            Phase::Open => self.session.clone().ok_or(PageError::NotLoaded),
        }
    }
}

/// A session with the epoch it was read at.
struct Pinned {
    session: Arc<Session>,
    epoch: u64,
    changes: watch::Receiver<u64>,
}

#[derive(Debug)]
struct Shared {
    ports: Ports,
    runtime: Handle,
    state: watch::Sender<State>,
    current: Mutex<Current>,
    /// Changes with every chapter change and with the close, which cancels what waits on it.
    epoch: watch::Sender<u64>,
}

/// One reader screen. Dropping it closes it.
#[derive(Debug)]
pub struct Screen {
    shared: Arc<Shared>,
}

impl Screen {
    /// A screen for `start`, loading at once on `runtime`. It returns with the state
    /// [`State::Loading`], before any I/O.
    #[must_use]
    pub fn open(ports: Ports, runtime: &Handle, start: Start) -> Self {
        let current = Current {
            start,
            generation: 0,
            session: None,
            reporter: None,
            load: None,
            phase: Phase::Open,
        };
        let shared = Arc::new(Shared {
            ports,
            runtime: runtime.clone(),
            state: watch::Sender::new(State::Loading),
            current: Mutex::new(current),
            epoch: watch::Sender::new(0),
        });
        when_open(&shared, |current| start_load(&shared, current));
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

    /// The "change chapter" command (`READ-R3`): ends the session and loads `chapter` in this
    /// object with fresh state, starting at page 0. After the close it does nothing.
    pub fn change_chapter(&self, chapter: ChapterId) {
        let shared = &self.shared;
        when_open(shared, |current| retarget(shared, current, chapter));
    }

    /// The Retry command (`READ-C4`): loads the chapter again, unless it is loading. After the
    /// close it does nothing.
    pub fn retry(&self) {
        let shared = &self.shared;
        when_open(shared, |current| reload(shared, current));
    }

    /// Closes the object: ends the session, cancels the load and the page requests, and makes
    /// every later command do nothing. The state stays at what it was.
    pub fn close(&self) {
        close(&self.shared);
    }

    /// The "page visible" command: `page` is on screen. It reports the page to `progress` for
    /// the session of the open chapter and returns at once, before anything is stored. It does
    /// nothing while no chapter is open and after the close.
    pub fn page_visible(&self, page: u32) {
        when_open(&self.shared, |current| visible(current, page));
    }

    /// The page the reader is on: the one the object opened at (the kept page when the
    /// destination gave none) until a page becomes visible; while the chapter loads, the page
    /// the destination gave, else 0.
    #[must_use]
    pub fn current_page(&self) -> u32 {
        let current = locked(&self.shared.current);
        let opening = current.start.page.unwrap_or(0);
        current.reporter.as_ref().map_or(opening, Reporter::page)
    }

    /// Returns when every report made before the call is stored, or the session stopped
    /// reporting. The screen never needs it; a caller that wants to know what is kept does.
    pub async fn flush(&self) {
        let flusher = locked(&self.shared.current)
            .reporter
            .as_ref()
            .map(Reporter::flusher);
        waited(flusher).await;
    }

    /// The file of page `position` of the open chapter.
    ///
    /// # Errors
    ///
    /// [`PageError`] says why there is none; [`PageError::Closed`] when the object closed and
    /// [`PageError::Superseded`] when the chapter changed before the answer.
    pub async fn page(&self, position: u32) -> Result<PathBuf, PageError> {
        // The session and the epoch are read under one lock, and every change of either happens
        // under it: a request cannot pair an old session with a new epoch.
        let pinned = self.shared.pinned()?;
        let shared = Arc::clone(&self.shared);
        cancellable(&shared, pinned, position).await
    }

    /// The caller found the file of page `position` gone when it opened it.
    pub async fn report_page_missing(&self, position: u32) {
        let session = self.shared.session().ok();
        missing(session, position).await;
    }

    /// The caller found the file of page `position` there but not decodable. A cached page is
    /// dropped; a downloaded one makes the session open the download again, which pauses a
    /// broken record, and read online from then on.
    pub async fn report_page_undecodable(&self, position: u32) {
        let session = self.shared.session().ok();
        undecodable(session, position).await;
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        close(&self.shared);
    }
}

impl Shared {
    /// The session, the epoch it belongs to and a receiver of the epoch, read under one lock.
    /// Every change of the session or of the epoch happens under that lock.
    fn pinned(&self) -> Result<Pinned, PageError> {
        let current = locked(&self.current);
        let session = current.open_session();
        let epoch = *self.epoch.borrow();
        let changes = self.epoch.subscribe();
        drop(current);
        let session = session?;
        Ok(Pinned {
            session,
            epoch,
            changes,
        })
    }

    /// The session of the chapter that is open.
    fn session(&self) -> Result<Arc<Session>, PageError> {
        locked(&self.current).open_session()
    }
}

/// Runs `act` on the current chapter when the object takes commands.
fn when_open(shared: &Shared, act: impl FnOnce(&mut Current)) {
    let mut current = locked(&shared.current);
    if current.is_open() {
        act(&mut current);
    }
}

fn visible(current: &Current, page: u32) {
    current.reporter.iter().for_each(|each| each.visible(page));
}

async fn waited(flusher: Option<Flusher>) {
    if let Some(each) = flusher {
        each.wait().await;
    }
}

fn close(shared: &Shared) {
    when_open(shared, |current| current.close(&shared.epoch));
}

const fn bump(epoch: &mut u64) {
    *epoch = epoch.saturating_add(1);
}

fn retarget(shared: &Arc<Shared>, current: &mut Current, chapter: ChapterId) {
    current.start = Start {
        chapter,
        page: Some(0),
    };
    restart(shared, current);
}

fn reload(shared: &Arc<Shared>, current: &mut Current) {
    if !matches!(*shared.state.borrow(), State::Loading) {
        restart(shared, current);
    }
}

/// Ends the session and loads the chapter from the start, in the same object.
fn restart(shared: &Arc<Shared>, current: &mut Current) {
    current.stop();
    shared.epoch.send_modify(bump);
    shared.state.send_replace(State::Loading);
    start_load(shared, current);
}

fn start_load(shared: &Arc<Shared>, current: &mut Current) {
    current.generation = current.generation.saturating_add(1);
    let generation = current.generation;
    let load = load(Arc::clone(shared), generation, current.start.clone());
    current.load = Some(shared.runtime.spawn(load));
}

async fn load(shared: Arc<Shared>, generation: u64, start: Start) {
    let page = opening_page(&shared.ports, &start).await;
    let found = Session::open(shared.ports.clone(), &start.chapter, page).await;
    publish(&shared, generation, found);
}

/// The page a load opens at: the one given, else the one `progress` kept, read off the async
/// threads.
async fn opening_page(ports: &Ports, start: &Start) -> u32 {
    match start.page {
        Some(page) => page,
        None => kept(ports, &start.chapter).await,
    }
}

async fn kept(ports: &Ports, chapter: &ChapterId) -> u32 {
    let (log, chapter) = (Arc::clone(&ports.progress), chapter.clone());
    let found = tokio::task::spawn_blocking(move || log.kept_page(&chapter)).await;
    found.ok().flatten().unwrap_or(0)
}

/// Publishes what a load found, unless the load was replaced or the object closed.
fn publish(shared: &Shared, generation: u64, found: Result<Session, Unopened>) {
    let found = (generation, found);
    when_open(shared, |current| apply(shared, current, found));
}

fn apply(shared: &Shared, current: &mut Current, (generation, found): Found) {
    if current.generation == generation {
        let state = settle(shared, current, found);
        shared.state.send_replace(state);
    }
}

/// What a load found, with the generation that started it.
type Found = (u64, Result<Session, Unopened>);

fn settle(shared: &Shared, current: &mut Current, found: Result<Session, Unopened>) -> State {
    match found {
        Ok(session) => adopt(shared, current, session),
        Err(Unopened::NotReady(reason)) => State::NotReady(reason),
        Err(Unopened::Failed(failure)) => State::Failed(failure),
    }
}

fn adopt(shared: &Shared, current: &mut Current, session: Session) -> State {
    let loaded = session.loaded().clone();
    current.reporter = Some(Reporter::start(
        &shared.ports.progress,
        &shared.runtime,
        &loaded,
    ));
    current.session = Some(Arc::new(session));
    State::Loaded(loaded)
}

/// The page, unless the chapter changes or the object closes first.
async fn cancellable(shared: &Shared, pinned: Pinned, position: u32) -> Result<PathBuf, PageError> {
    let Pinned {
        session,
        epoch,
        mut changes,
    } = pinned;
    tokio::select! {
        answer = session.page(position) => answer,
        _ = changes.wait_for(|now| *now != epoch) => Err(ended(shared)),
    }
}

async fn undecodable(session: Option<Arc<Session>>, position: u32) {
    if let Some(each) = session {
        each.report_undecodable(position).await;
    }
}

/// Why a request in flight ended: the object closed, or only its chapter changed.
fn ended(shared: &Shared) -> PageError {
    if locked(&shared.current).is_open() {
        PageError::Superseded
    } else {
        PageError::Closed
    }
}

async fn missing(session: Option<Arc<Session>>, position: u32) {
    if let Some(each) = session {
        each.report_missing(position).await;
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
