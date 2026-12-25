//! What the tasks and the commands of one screen share.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::{ChapterQuery, Order};
use gatuno_core::BookId;
use tokio::runtime::Handle;
use tokio::sync::{Notify, watch};
use tokio::task::JoinHandle;

use crate::application::list::List;
use crate::domain::{
    Ask, BookInfo, Changes, Failure, Learned, Library, Readings, Source, State, States,
};

/// The domains the screen is joined from.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The book and its chapters.
    pub library: Arc<dyn Library>,
    /// The reading progress.
    pub readings: Arc<dyn Readings>,
    /// The download states.
    pub states: Arc<dyn States>,
    /// What wakes the join.
    pub changes: Arc<dyn Changes>,
}

/// Whether the object takes commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Phase {
    Open,
    Closed,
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
    pub(super) order: Order,
    pub(super) book: Option<Shown>,
    pub(super) failure: Option<Failure>,
    pub(super) list: List,
    pub(super) learned: Arc<Learned>,
    /// The lookups that failed, and why: not asked again until a Retry or a reconnection lets
    /// them, so that a server that fails is not asked at every change of the state.
    pub(super) missed: HashMap<Ask, Miss>,
    /// Counts the times failed lookups were let go again, so that one in flight then starts over.
    pub(super) round: u64,
}

/// Why a lookup gave nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Miss {
    /// The server could not be reached; the cache may have answered.
    Offline,
    /// It was reached and gave no answer: an error, or a timeout.
    Failed,
}

impl Data {
    /// Retry: every lookup that failed can be asked again.
    pub(super) fn rearm(&mut self) {
        self.round = self.round.saturating_add(1);
        self.missed.clear();
    }

    /// The server answers again: what failed for being offline can be asked again, and nothing
    /// else. A lookup that times out itself makes the server count as gone and then as back, so
    /// asking for it again here would never end.
    pub(super) fn reconnected(&mut self) {
        self.round = self.round.saturating_add(1);
        self.missed.retain(|_, miss| *miss != Miss::Offline);
    }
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
}

impl Inner {
    /// A screen not yet loaded, open to commands.
    pub(super) fn new() -> Self {
        Self {
            phase: Phase::Open,
            generation: 0,
            data: Data {
                order: Order::Asc,
                book: None,
                failure: None,
                list: List::empty(),
                learned: Arc::default(),
                missed: HashMap::new(),
                round: 0,
            },
            loader: None,
            joiner: None,
            resolver: None,
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }

    /// Ends every task and the commands.
    pub(super) fn stop(&mut self) {
        self.phase = Phase::Closed;
        let tasks = [self.loader.take(), self.joiner.take(), self.resolver.take()];
        tasks.iter().flatten().for_each(JoinHandle::abort);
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
        query.order = locked(&self.inner).data.order;
        query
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
