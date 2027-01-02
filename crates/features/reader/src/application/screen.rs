//! The object of the reader screen (decision 10): built from the inputs of the destination, a
//! state a subscriber sees at once, commands, and one session at a time.
//!
//! The functions that branch are free functions: the lints of the workspace allow two levels of
//! nesting, and a method of an `impl` already is one.

use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::ChapterId;
use gatuno_progress::{ChapterProgress, Elsewhere};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use crate::application::follow::{self, Open};
use crate::application::live::{Live, Refresh, Update, keep};
use crate::application::reporting::{Finished, Finishing, Flusher, Reporter};
use crate::application::session::{Ports, Session, Unopened};
use crate::domain::{
    Attending, ContentType, DocumentError, Following, ImageSource, Loaded, Offline, PageError,
    Place, ProgressLog, Reach, Source, StartAt, State, Watcher,
};

/// What a screen is built from: the chapter and the page of the destination.
#[derive(Debug, Clone)]
pub struct Start {
    /// The chapter.
    pub chapter: ChapterId,
    /// The page it opens at. `None` when the destination gave none: the page kept in `progress`
    /// for the chapter then, or 0 when there is none or the chapter is finished (`BOOK-C15`),
    /// which the number of pages of the chapter that was loaded says.
    pub page: Option<u32>,
}

/// Whether the object takes commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Open,
    Closed,
}

/// Whether the user is on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reader {
    Present,
    /// Left for another chapter, the object kept for the way back.
    Away,
}

/// Why a load started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Trigger {
    /// The object was built.
    Open,
    /// The Retry command.
    Retry,
    /// The server answers again after the chapter went offline (`READ-O4`).
    Reconnect,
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
    /// What keeps the open chapter true (`live`).
    live: Option<JoinHandle<()>>,
    /// What takes the server's position of the open chapter (`follow`).
    follow: Option<JoinHandle<()>>,
    /// What tells `progress` whether the followed chapter is on the screen.
    attendance: Option<Box<dyn Attending>>,
    reader_at: Reader,
    /// Why the load in flight started; none once it published. A load that waits for the server
    /// to answer again is not in flight.
    loading: Option<Trigger>,
    /// The failed tries of Retry while the state is offline; none in any other state.
    tries: Option<Offline>,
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
        self.loading = None;
        let load = self.load.take();
        load.iter().for_each(JoinHandle::abort);
        let live = self.live.take();
        live.iter().for_each(JoinHandle::abort);
        let follow = self.follow.take();
        follow.iter().for_each(JoinHandle::abort);
        self.attendance = None;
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
    /// Changes with every reload and with the close, which cancels what waits on it.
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
            live: None,
            follow: None,
            attendance: None,
            reader_at: Reader::Present,
            loading: None,
            tries: None,
            phase: Phase::Open,
        };
        let shared = Arc::new(Shared {
            ports,
            runtime: runtime.clone(),
            state: watch::Sender::new(State::Loading),
            current: Mutex::new(current),
            epoch: watch::Sender::new(0),
        });
        begin(&shared);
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

    /// The Retry command (`READ-C4`, `READ-O3`): loads the chapter again, unless it is loading.
    /// The first request of the load is the probe of the server: when the chapter is offline and
    /// the server still does not answer, the state stays offline with one more failed try, and
    /// nothing else is asked. While offline the state does not go through loading, so the
    /// screen keeps its place. After the close it does nothing.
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
    /// the session of the open chapter and returns at once, before anything is stored. A lower
    /// page is saved like a higher one; the page the chapter was opened at, and a page on the
    /// way to it, is not a move and is not saved. It does nothing while no chapter is open and
    /// after the close.
    pub fn page_visible(&self, page: u32) {
        when_open(&self.shared, |current| visible(current, page));
    }

    /// The "text visible" command (`READ-C30`): the screen of a text chapter shows the text from
    /// `first`, at its top, to `last`, at its bottom. It reports the page that stands for to
    /// `progress` like [`Screen::page_visible`] and returns at once. A place past the end of the
    /// document is ignored. It does nothing while no text chapter is open and after the close.
    pub fn text_visible(&self, first: Place, last: Place) {
        when_open(&self.shared, |current| seen(current, first, last));
    }

    /// The "chapter finished" command (`READ-C29`), for the way to the next chapter: stores the
    /// last page, which completes the chapter, and then the read mark, and returns when both are
    /// stored, or with the typed answer that they are not. So the screen leaves the chapter
    /// after it. A text chapter over the limit of the parser, which has no page to store, gets the
    /// read mark alone, and a document chapter, which this version cannot show, gets nothing. A page that becomes visible
    /// before the return is not saved; once the reader moves on in this chapter again, it is.
    /// It does nothing while no chapter is open and after the close.
    pub async fn mark_finished(&self) -> Finished {
        match finishing(&self.shared) {
            Some(each) => each.wait().await,
            None => Finished::Nothing,
        }
    }

    /// The user scrolled or zoomed the open chapter: no position of another device moves it
    /// from now on (`READ-C31`). A page that becomes visible says so by itself.
    pub fn scrolled(&self) {
        when_open(&self.shared, scrolled);
    }

    /// The reader is left for another chapter, with the object kept for the way back: nothing
    /// moves this one any more, and what waits is sent at once (`SYNC-C13`).
    pub fn leave(&self) {
        let shared = &self.shared;
        when_open(shared, |current| left(shared, current));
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
    /// reporting. A save that failed before is tried once more. The screen never needs it; a caller that wants to know what is kept does.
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
    /// [`PageError::Superseded`] when the chapter was loaded again before the answer.
    pub async fn page(&self, position: u32) -> Result<PathBuf, PageError> {
        // The session and the epoch are read under one lock, and every change of either happens
        // under it: a request cannot pair an old session with a new epoch.
        let pinned = self.shared.pinned()?;
        let shared = Arc::clone(&self.shared);
        cancellable(&shared, pinned, position).await
    }

    /// Waits until page `position`, whose [`Screen::page`] just failed, may be asked for again
    /// (#865). False at once when it may not, and when the chapter is loaded again or the object
    /// closes.
    pub async fn may_ask_again(&self, position: u32) -> bool {
        asked_again(self.shared.pinned().ok(), position).await
    }

    /// The file of the document of the open chapter (PDF or EPUB): the download, else the
    /// server through the document cache.
    ///
    /// # Errors
    ///
    /// [`DocumentError`] says why there is none; [`DocumentError::Closed`] when the object
    /// closed and [`DocumentError::Superseded`] when the chapter was loaded again before the answer.
    pub async fn document(&self) -> Result<PathBuf, DocumentError> {
        let pinned = self.shared.pinned().map_err(document_error)?;
        let shared = Arc::clone(&self.shared);
        cancellable_document(&shared, pinned).await
    }

    /// The file of the image that the text of the open chapter shows from `source` (#785): the
    /// reference is resolved to a URL in Rust and fetched through the page cache.
    ///
    /// # Errors
    ///
    /// [`PageError`], as for [`Screen::page`]; [`PageError::OutOfRange`] when the open chapter
    /// shows no such image.
    pub async fn image(&self, source: &ImageSource) -> Result<PathBuf, PageError> {
        let pinned = self.shared.pinned()?;
        let shared = Arc::clone(&self.shared);
        cancellable_image(&shared, pinned, source).await
    }

    /// The caller found the file of the image from `source` gone when it opened it.
    pub fn report_image_missing(&self, source: &ImageSource) {
        image_missing(self.shared.session().ok(), source);
    }

    /// The caller found the file of the image from `source` there but not decodable.
    pub fn report_image_undecodable(&self, source: &ImageSource) {
        image_undecodable(self.shared.session().ok(), source);
    }

    /// The caller found the file of the document gone when it opened it.
    pub async fn report_document_missing(&self) {
        let session = self.shared.session().ok();
        document_missing(session).await;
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

/// The user does something with a chapter that was left: they are back on it.
fn returned(current: &mut Current) {
    if std::mem::replace(&mut current.reader_at, Reader::Present) == Reader::Away {
        current.attendance.iter().for_each(|each| each.back());
    }
}

fn visible(current: &mut Current, page: u32) {
    returned(current);
    current.reporter.iter().for_each(|each| each.visible(page));
}

fn seen(current: &mut Current, first: Place, last: Place) {
    returned(current);
    current
        .reporter
        .iter()
        .for_each(|each| each.seen(first, last));
}

fn touch(current: &Current) {
    current.reporter.iter().for_each(Reporter::touch);
}

fn scrolled(current: &mut Current) {
    returned(current);
    touch(current);
}

fn left(shared: &Arc<Shared>, current: &mut Current) {
    touch(current);
    current.reader_at = Reader::Away;
    let flusher = current.reporter.as_ref().map(Reporter::flusher);
    shared.runtime.spawn(depart(Arc::clone(shared), flusher));
}

/// Says that the reader was left, once what it reported is saved: the send that asks for takes
/// it.
async fn depart(shared: Arc<Shared>, flusher: Option<Flusher>) {
    waited(flusher).await;
    departed(&shared);
}

fn departed(shared: &Shared) {
    let current = locked(&shared.current);
    let away = current.reader_at == Reader::Away;
    match current.attendance.as_ref().filter(|_| away) {
        Some(attendance) => attendance.left(),
        None => shared.ports.progress.send_now(),
    }
}

/// Asks for a send once what was reported so far is saved.
fn send_after(shared: &Shared, flusher: Option<Flusher>) {
    let log = Arc::clone(&shared.ports.progress);
    shared.runtime.spawn(send(log, flusher));
}

async fn send(log: Arc<dyn ProgressLog>, flusher: Option<Flusher>) {
    waited(flusher).await;
    log.send_now();
}

/// Starts the run beside an opened chapter, once its opening row is saved, so that the run
/// carries it.
async fn open_run(log: Arc<dyn ProgressLog>, flusher: Flusher) {
    flusher.wait().await;
    log.opened();
}

/// Starts the end of the open chapter, in one step with the handle that waits for it.
fn finishing(shared: &Shared) -> Option<Finishing> {
    let mut current = locked(&shared.current);
    returned(&mut current);
    let reporter = current.reporter.as_ref();
    let finishing = reporter.map(Reporter::finish);
    drop(current);
    finishing
}

async fn waited(flusher: Option<Flusher>) {
    if let Some(each) = flusher {
        each.wait().await;
    }
}

fn close(shared: &Shared) {
    when_open(shared, |current| closed(shared, current));
}

fn closed(shared: &Shared, current: &mut Current) {
    let flusher = current.reporter.as_ref().map(Reporter::flusher);
    current.close(&shared.epoch);
    send_after(shared, flusher);
}

const fn bump(epoch: &mut u64) {
    *epoch = epoch.saturating_add(1);
}

fn begin(shared: &Arc<Shared>) {
    when_open(shared, |current| start_load(shared, current, Trigger::Open));
}

fn reload(shared: &Arc<Shared>, current: &mut Current) {
    if current.loading.is_none() {
        restart(shared, current, Trigger::Retry);
    }
}

/// Ends the session and loads the chapter from the start, in the same object. A Retry from the
/// offline state does not show loading: the screen keeps what it shows until the answer.
fn restart(shared: &Arc<Shared>, current: &mut Current, trigger: Trigger) {
    current.stop();
    shared.epoch.send_modify(bump);
    if !quiet(current, trigger) {
        shared.state.send_replace(State::Loading);
    }
    start_load(shared, current, trigger);
}

fn quiet(current: &Current, trigger: Trigger) -> bool {
    trigger == Trigger::Retry && current.tries.is_some()
}

fn start_load(shared: &Arc<Shared>, current: &mut Current, trigger: Trigger) {
    current.generation = current.generation.saturating_add(1);
    current.loading = Some(trigger);
    let generation = current.generation;
    let load = load(
        Arc::clone(shared),
        (generation, trigger),
        current.start.clone(),
    );
    current.load = Some(shared.runtime.spawn(load));
}

/// Opens the chapter, publishes what it found and, when that is the offline state, waits for
/// the server to answer again and loads once more (`READ-O4`). The watcher of the server is made
/// before any I/O, so an answer that comes back while the load runs is not missed. The task ends
/// with the load it belongs to: a Retry and the close abort it.
async fn load(shared: Arc<Shared>, (generation, trigger): (u64, Trigger), start: Start) {
    let reach = shared.ports.server.watch();
    // Before the kept row is read: a position that arrives between the two is told.
    let following = shared.ports.progress.follow(&start.chapter);
    let opening = opening_of(&shared.ports, &start).await;
    let found = Session::open(shared.ports.clone(), &start.chapter, opening).await;
    let offline = matches!(found, Err(Unopened::Offline));
    let outcome = Outcome {
        generation,
        trigger,
        found,
        following,
    };
    publish(&shared, outcome);
    if offline && armed(trigger, reach.current()) {
        auto_reload(&shared, generation, reach).await;
    }
}

/// Whether a load that ended offline waits for the server to answer again. A load that was
/// itself the reload on reconnect does so only when the server went down in between: one that
/// ends offline with the server still said to be reachable would otherwise reload for ever.
fn armed(trigger: Trigger, now: Reach) -> bool {
    trigger != Trigger::Reconnect || now == Reach::Unreachable
}

/// Reloads once when the server is reachable again, unless the source of the value is gone.
async fn auto_reload(shared: &Arc<Shared>, generation: u64, reach: Watcher<Reach>) {
    if reconnected(reach).await.is_some() {
        reload_on_reconnect(shared, generation);
    }
}

/// Waits until the server is reachable; `None` when the source of the value is gone.
async fn reconnected(mut reach: Watcher<Reach>) -> Option<Reach> {
    let mut now = reach.changed().await;
    while still_down(now) {
        now = reach.changed().await;
    }
    now
}

/// Whether the wait goes on after a change: the server is still down.
fn still_down(next: Option<Reach>) -> bool {
    next == Some(Reach::Unreachable)
}

fn reload_on_reconnect(shared: &Arc<Shared>, generation: u64) {
    when_open(shared, |current| on_reconnect(shared, current, generation));
}

fn on_reconnect(shared: &Arc<Shared>, current: &mut Current, generation: u64) {
    if current.generation == generation {
        restart(shared, current, Trigger::Reconnect);
    }
}

/// What a load found, with the load that found it.
struct Outcome {
    generation: u64,
    trigger: Trigger,
    found: Result<Session, Unopened>,
    following: Option<Box<dyn Following>>,
}

/// Where a load opens the chapter: at the page given, else where `progress` has it, read off
/// the async threads.
async fn opening_of(ports: &Ports, start: &Start) -> StartAt {
    match start.page {
        Some(page) => StartAt::Given(page),
        None => StartAt::Kept(kept(ports, &start.chapter).await),
    }
}

async fn kept(ports: &Ports, chapter: &ChapterId) -> Option<ChapterProgress> {
    let (log, chapter) = (Arc::clone(&ports.progress), chapter.clone());
    let found = tokio::task::spawn_blocking(move || log.kept(&chapter)).await;
    found.ok().flatten()
}

/// Publishes what a load found, unless the load was replaced or the object closed.
fn publish(shared: &Arc<Shared>, outcome: Outcome) {
    when_open(shared, |current| apply(shared, current, outcome));
}

fn apply(shared: &Arc<Shared>, current: &mut Current, outcome: Outcome) {
    if current.generation == outcome.generation {
        current.loading = None;
        let state = settle(shared, current, outcome);
        shared.state.send_replace(state);
        send_without_chapter(shared, current);
    }
}

/// Without a chapter there is no run of its own: what an earlier one left is sent.
fn send_without_chapter(shared: &Shared, current: &Current) {
    if current.session.is_none() {
        send_after(shared, None);
    }
}

fn settle(shared: &Arc<Shared>, current: &mut Current, outcome: Outcome) -> State {
    let tries = current.tries.take();
    match outcome.found {
        Ok(session) => adopt(shared, current, (session, outcome.following)),
        Err(Unopened::NotReady(reason)) => State::NotReady(reason),
        Err(Unopened::Failed(code)) => State::Failed(code),
        Err(Unopened::Offline) => offline(current, counted(outcome.trigger, tries)),
    }
}

const fn offline(current: &mut Current, state: Offline) -> State {
    current.tries = Some(state);
    State::Offline(state)
}

/// The failed tries after a load that found the server not answering: a Retry from the offline
/// state adds one, the reload on reconnect keeps the count, and any other start begins at none.
fn counted(trigger: Trigger, before: Option<Offline>) -> Offline {
    match (trigger, before) {
        (Trigger::Retry, Some(each)) => each.tried_again(),
        (Trigger::Reconnect, Some(each)) => each,
        _ => Offline::default(),
    }
}

fn adopt(
    shared: &Arc<Shared>,
    current: &mut Current,
    (session, following): (Session, Option<Box<dyn Following>>),
) -> State {
    let loaded = session.loaded().clone();
    current.reporter = Some(Reporter::start(
        &shared.ports.progress,
        &shared.runtime,
        &loaded,
    ));
    let refresh = match loaded.source {
        Source::Downloaded => Refresh::Wanted,
        Source::Online => Refresh::NotWanted,
    };
    let live = Live {
        ports: shared.ports.clone(),
        chapter: loaded.chapter_id.clone(),
        links: session.links().clone(),
        refresh,
        source: session.watch_source(),
        next: loaded.names.next.clone(),
    };
    let sink = Arc::clone(shared);
    let generation = current.generation;
    let keeping = keep(live, move |update| live_update(&sink, generation, &update));
    current.live = Some(shared.runtime.spawn(keeping));
    current.session = Some(Arc::new(session));
    sync_beside(shared, current, (loaded.content_type, following));
    State::Loaded(loaded)
}

/// A chapter with pages is followed, and a run starts beside it (`READ-C31`). For a document
/// nothing is asked and nothing moves: what an earlier chapter left is sent.
fn sync_beside(
    shared: &Arc<Shared>,
    current: &mut Current,
    (content, following): (ContentType, Option<Box<dyn Following>>),
) {
    let flusher = current.reporter.as_ref().map(Reporter::flusher);
    if content == ContentType::Document {
        send_after(shared, flusher);
        return;
    }
    let open = match current.start.page {
        Some(_) => Open::AtGivenPage,
        None => Open::Since(Instant::now()),
    };
    current.attendance = following.as_ref().map(|each| each.attendance());
    current.follow = following.map(|each| listen(shared, (current.generation, open), each));
    if let Some(flusher) = flusher {
        let log = Arc::clone(&shared.ports.progress);
        shared.runtime.spawn(open_run(log, flusher));
    }
}

fn listen(
    shared: &Arc<Shared>,
    chapter: (u64, Open),
    following: Box<dyn Following>,
) -> JoinHandle<()> {
    let sink = Arc::clone(shared);
    let take = move |news| server_position(&sink, chapter, news);
    let sink = Arc::clone(shared);
    let save = move || save_held(&sink, chapter.0);
    shared
        .runtime
        .spawn(follow::follow(following, (take, save)))
}

/// Saves where the user of the load `generation` is, after a move that was held back.
fn save_held(shared: &Shared, generation: u64) {
    when_open(shared, |current| save_of_load(current, generation));
}

fn save_of_load(current: &Current, generation: u64) {
    let reporter = current.reporter.as_ref();
    let reporter = reporter.filter(|_| current.generation == generation);
    reporter.map(Reporter::save_held).unwrap_or_default();
}

/// A position of the server for the chapter of the load `chapter`. Under the lock the moves are
/// reported under, so it is taken before a move of the user or not at all.
fn server_position(shared: &Shared, chapter: (u64, Open), news: Elsewhere) {
    when_open(shared, |current| {
        take_position(shared, current, (chapter, news));
    });
}

fn take_position(
    shared: &Shared,
    current: &Current,
    ((generation, open), news): ((u64, Open), Elsewhere),
) {
    let reporter = current.reporter.as_ref();
    let Some(reporter) = reporter.filter(|_| current.generation == generation) else {
        return;
    };
    shared
        .state
        .send_if_modified(|state| follow::apply(state, (open, reporter), news));
}

/// Puts what the live task found in the state of the chapter, unless the chapter was loaded again.
fn live_update(shared: &Shared, generation: u64, update: &Update) {
    let target = (generation, update);
    when_open(shared, |current| keep_state(shared, current, target));
}

fn keep_state(shared: &Shared, current: &Current, (generation, update): (u64, &Update)) {
    if current.generation == generation {
        shared
            .state
            .send_if_modified(|state| refreshed(state, update));
    }
}

fn refreshed(state: &mut State, update: &Update) -> bool {
    match state {
        State::Loaded(loaded) => moved(loaded, update),
        _ => false,
    }
}

/// Puts the update in the chapter; whether it changed anything.
fn moved(loaded: &mut Loaded, update: &Update) -> bool {
    let changed = loaded.source != update.source
        || loaded.neighbours != update.neighbours
        || loaded.names.next != update.next;
    if changed {
        loaded.source = update.source;
        loaded.neighbours.clone_from(&update.neighbours);
        loaded.names.next.clone_from(&update.next);
    }
    changed
}

/// The page, unless the chapter loads again or the object closes first.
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

/// Whether the page may be asked again, unless the chapter loads again or the object closes
/// first.
async fn asked_again(pinned: Option<Pinned>, position: u32) -> bool {
    let Some(Pinned {
        session,
        epoch,
        mut changes,
    }) = pinned
    else {
        return false;
    };
    tokio::select! {
        answer = session.may_ask_again(position) => answer,
        _ = changes.wait_for(|now| *now != epoch) => false,
    }
}

/// The image, unless the chapter loads again or the object closes first.
async fn cancellable_image(
    shared: &Shared,
    pinned: Pinned,
    source: &ImageSource,
) -> Result<PathBuf, PageError> {
    let Pinned {
        session,
        epoch,
        mut changes,
    } = pinned;
    tokio::select! {
        answer = session.image(source) => answer,
        _ = changes.wait_for(|now| *now != epoch) => Err(ended(shared)),
    }
}

fn image_missing(session: Option<Arc<Session>>, source: &ImageSource) {
    if let Some(each) = session {
        each.report_image_missing(source);
    }
}

fn image_undecodable(session: Option<Arc<Session>>, source: &ImageSource) {
    if let Some(each) = session {
        each.report_image_undecodable(source);
    }
}

async fn document_missing(session: Option<Arc<Session>>) {
    if let Some(each) = session {
        each.report_document_missing().await;
    }
}

async fn cancellable_document(shared: &Shared, pinned: Pinned) -> Result<PathBuf, DocumentError> {
    let Pinned {
        session,
        epoch,
        mut changes,
    } = pinned;
    tokio::select! {
        answer = session.document() => answer,
        _ = changes.wait_for(|now| *now != epoch) => Err(document_error(ended(shared))),
    }
}

/// The session was not there for a document request: the page error says why.
const fn document_error(error: PageError) -> DocumentError {
    match error {
        PageError::Closed => DocumentError::Closed,
        PageError::Superseded => DocumentError::Superseded,
        _ => DocumentError::NotLoaded,
    }
}

async fn undecodable(session: Option<Arc<Session>>, position: u32) {
    if let Some(each) = session {
        each.report_undecodable(position).await;
    }
}

/// Why a request in flight ended: the object closed, or only its chapter was loaded again.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reload_on_reconnect_waits_again_only_when_the_server_went_down() {
        assert!(!armed(Trigger::Reconnect, Reach::Reachable));
        assert!(armed(Trigger::Reconnect, Reach::Unreachable));
        assert!(armed(Trigger::Open, Reach::Reachable));
        assert!(armed(Trigger::Retry, Reach::Reachable));
    }

    #[test]
    fn the_wait_ends_on_reachable_or_when_the_source_is_gone() {
        assert!(still_down(Some(Reach::Unreachable)));
        assert!(!still_down(Some(Reach::Reachable)));
        assert!(!still_down(None));
    }
}
