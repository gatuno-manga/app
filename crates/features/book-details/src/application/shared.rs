//! What the tasks and the commands of one screen share.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::{Chapter, ChapterQuery, Order as Direction};
use gatuno_core::{BookId, ChapterId, RequestScope};
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedSender;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use crate::application::list::List;
use crate::domain::{
    Ask, BookInfo, Changes, Desk, Failure, Learned, Library, Notice, Order, Paging, Readings, Run,
    Source, State, Tongues,
};

/// The domains the screen is joined from.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The book and its chapters.
    pub library: Arc<dyn Library>,
    /// The reading progress.
    pub readings: Arc<dyn Readings>,
    /// The downloads, and the actions on them.
    pub desk: Arc<dyn Desk>,
    /// What wakes the join.
    pub changes: Arc<dyn Changes>,
}

/// Whether the object takes commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Open,
    Closed,
}

/// Whether the language chosen on this device was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Choice {
    /// Not yet.
    Unread,
    /// It was.
    Read,
}

/// The book as it was read.
#[derive(Debug, Clone)]
pub(super) struct Shown {
    pub(super) info: BookInfo,
    pub(super) source: Source,
}

/// What the loads and the lookups brought, which the join reads as one copy.
#[derive(Debug, Clone)]
pub(super) struct Data {
    pub(super) order: Direction,
    pub(super) book: Option<Shown>,
    pub(super) failure: Option<Failure>,
    pub(super) list: List,
    /// The chapters of the last list without a gap that was put away.
    pub(super) before: Arc<Vec<Chapter>>,
    pub(super) learned: Arc<Learned>,
    /// The lookups that failed, and why: not asked again until a Retry or a reconnection lets
    /// them, so that a server that fails is not asked at every change of the state.
    pub(super) missed: HashMap<Ask, Miss>,
    /// Counts the times failed lookups were let go again, so that one in flight then starts over.
    pub(super) round: u64,
    /// The chapters picked, loaded now or before; none outside the selection mode.
    pub(super) picked: Option<Arc<HashSet<ChapterId>>>,
    /// What the last action could not do.
    pub(super) notice: Option<Notice>,
    /// The one language listed (#1044); none is every language.
    pub(super) language: Option<String>,
    /// Whether the choice of this device was read.
    pub(super) choice: Choice,
    /// The languages of the book, as the last page of the list says them.
    pub(super) available: Arc<Vec<String>>,
    /// The language of each chapter seen.
    pub(super) tongues: Arc<Tongues>,
}

/// Why a lookup gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Miss {
    /// The server did not answer; the cache may have.
    Silent,
    /// It answered with an error.
    Failed,
}

impl Data {
    /// Nothing loaded yet.
    fn empty() -> Self {
        Self {
            order: Direction::Asc,
            book: None,
            failure: None,
            list: List::empty(),
            before: Arc::default(),
            learned: Arc::default(),
            missed: HashMap::new(),
            round: 0,
            picked: None,
            notice: None,
            language: None,
            choice: Choice::Unread,
            available: Arc::default(),
            tongues: Arc::default(),
        }
    }

    /// Retry: every lookup that failed can be asked again.
    pub(super) fn rearm(&mut self) {
        self.round = self.round.saturating_add(1);
        self.missed.clear();
    }

    /// Puts the list away to load another one. What follows from its places stays known, so that
    /// the primary action stands meanwhile.
    pub(super) fn drop_list(&mut self) {
        let dropped = std::mem::replace(&mut self.list, List::empty());
        let whole = (dropped.run() == Run::Unbroken).then_some(dropped.chapters);
        self.before = whole.unwrap_or_else(|| Arc::clone(&self.before));
    }

    /// The server answers again: what got no answer can be asked again, once, and nothing else.
    /// A lookup that times out on a server that is there causes no reconnection (#814), so asking
    /// again here ends.
    pub(super) fn reconnected(&mut self) {
        self.round = self.round.saturating_add(1);
        self.missed.retain(|_, miss| *miss != Miss::Silent);
    }
}

/// The chapters of `picked` that are in `listed`.
fn listed_of(picked: &HashSet<ChapterId>, listed: &[Chapter]) -> HashSet<ChapterId> {
    let ids = listed.iter().map(|each| &each.chapter_id);
    ids.filter(|each| picked.contains(each)).cloned().collect()
}

/// A list the server gave whole says which chapters the book has: one picked that is not in it
/// is gone, and the selection ends when nothing of it is left.
pub(super) fn prune_picked(data: &mut Data) {
    let whole = data.list.paging == Paging::End && data.list.run() == Run::Unbroken;
    let picked = data.picked.as_deref().filter(|_| whole);
    let pruned = picked.map(|held| (held.len(), listed_of(held, &data.list.chapters)));
    let Some((_, kept)) = pruned.filter(|(held, kept)| kept.len() < *held) else {
        return;
    };
    data.picked = (!kept.is_empty()).then(|| Arc::new(kept));
}

fn select(data: &mut Data, change: impl FnOnce(&[Chapter], &mut Option<HashSet<ChapterId>>)) {
    if data.book.is_none() {
        return;
    }
    let mut picked = data.picked.take().map(Arc::unwrap_or_clone);
    change(&data.list.chapters, &mut picked);
    data.picked = picked.map(Arc::new);
    prune_picked(data);
}

/// What the commands and the tasks change, under one lock. The lock is only ever held to read or
/// change memory, because the commands take it on the main thread: no store, session or port
/// call runs under it.
#[derive(Debug)]
pub(super) struct Inner {
    pub(super) phase: Phase,
    /// Counts the loads that restart the list, so a load that was replaced cannot publish.
    pub(super) generation: u64,
    pub(super) data: Data,
    /// The load in flight: the book and the first page, or one page.
    pub(super) loader: Option<JoinHandle<()>>,
    /// What keeps the join true.
    pub(super) joiner: Option<JoinHandle<()>>,
    /// What looks up what the pages do not say.
    pub(super) resolver: Option<JoinHandle<()>>,
    /// The session the actions are of; none until the joiner read it.
    pub(super) scope: Option<RequestScope>,
    /// The way to the task that carries the orders out; none once the screen takes no more. That
    /// task ends by itself, after what it was given.
    pub(super) orders: Option<UnboundedSender<Order>>,
    /// The whole book being listed.
    pub(super) listing: Option<Listing>,
    /// The chapters the summary counts while one language is listed: what its action is for.
    pub(super) counted: Vec<ChapterId>,
    /// Counts the lists of the whole book, so that one that was stopped queues nothing.
    listings: u64,
    /// The change of the automatic download asked for last.
    pub(super) turning: Option<JoinHandle<()>>,
}

/// The chapter list of the whole book on its way, to be queued.
#[derive(Debug)]
pub(super) struct Listing {
    pub(super) number: u64,
    pub(super) task: JoinHandle<()>,
}

impl Inner {
    /// A screen not yet loaded, open to commands.
    pub(super) fn new(orders: UnboundedSender<Order>) -> Self {
        Self {
            phase: Phase::Open,
            generation: 0,
            data: Data::empty(),
            loader: None,
            joiner: None,
            resolver: None,
            scope: None,
            orders: Some(orders),
            listing: None,
            counted: Vec::new(),
            listings: 0,
            turning: None,
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }

    /// Ends the commands and the tasks of the screen. The actions already asked for are the
    /// user's, and go on.
    pub(super) fn stop(&mut self) {
        self.phase = Phase::Closed;
        self.orders = None;
        let tasks = [self.loader.take(), self.joiner.take(), self.resolver.take()];
        tasks.iter().flatten().for_each(JoinHandle::abort);
    }

    /// Ends the screen with its session: the list of the whole book is dropped too, and what was
    /// ordered stops by itself, by its scope.
    pub(super) fn end(&mut self) {
        self.stop();
        self.stop_listing();
    }

    /// The number of the next list of the whole book.
    pub(super) const fn next_listing(&mut self) -> u64 {
        self.listings = self.listings.saturating_add(1);
        self.listings
    }

    /// Drops the list of the whole book that is on its way: it queues nothing.
    pub(super) fn stop_listing(&mut self) {
        let stopped = self.listing.take();
        stopped.map(|each| each.task.abort()).unwrap_or_default();
    }

    /// Starts another load: the one in flight is replaced.
    pub(super) fn restart(&mut self) -> u64 {
        self.generation = self.generation.saturating_add(1);
        self.loader.take().iter().for_each(JoinHandle::abort);
        self.generation
    }
}

/// What the resolver is to look up, in which round.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Wanted {
    pub(super) ask: Ask,
    pub(super) round: u64,
}

#[derive(Debug)]
pub(super) struct Shared {
    pub(super) ports: Ports,
    pub(super) runtime: Handle,
    pub(super) book: BookId,
    pub(super) state: watch::Sender<State>,
    pub(super) inner: Mutex<Inner>,
    /// Tells the joiner that `inner` changed. One that comes while it works is kept.
    pub(super) changed: Notify,
    /// What the last join could not settle. A channel of its own: it can change while the state
    /// stays equal.
    pub(super) wanted: watch::Sender<Wanted>,
    /// Held by the change of the automatic download that is being made.
    pub(super) turn: tokio::sync::Mutex<()>,
    /// Held while the chosen language is written, so that the last choice is the one kept.
    pub(super) choosing: tokio::sync::Mutex<()>,
}

/// Locks, ignoring a poisoned lock: nothing under it is left half written.
pub(super) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    /// The query of a page of the list.
    pub(super) fn query(&self, cursor: Option<String>) -> ChapterQuery {
        let mut query = ChapterQuery::new(self.book.clone());
        query.cursor = cursor;
        let data = &locked(&self.inner).data;
        query.order = data.order;
        query.language_code.clone_from(&data.language);
        query
    }

    /// Changes the chapters picked on a screen that shows a book, given those loaded.
    pub(super) fn select(&self, change: impl FnOnce(&[Chapter], &mut Option<HashSet<ChapterId>>)) {
        self.update(|data| select(data, change));
    }

    /// Changes the data of an open screen and has it joined again.
    pub(super) fn update(&self, change: impl FnOnce(&mut Data)) {
        let mut inner = locked(&self.inner);
        let open = inner.is_open().then_some(&mut inner.data);
        let _done = open.map(change);
        drop(inner);
        self.changed.notify_one();
    }
}
