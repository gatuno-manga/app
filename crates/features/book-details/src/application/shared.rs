//! What the tasks and the commands of one screen share.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::{Chapter, ChapterQuery, Order};
use gatuno_core::{BookId, ErrorCode};
use gatuno_progress::Scope;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::domain::{
    BookInfo, Changes, Details, Failure, Inputs, Library, Paging, Readings, Source, State, States,
    primary, rows,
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
#[derive(Debug)]
pub(super) struct Shown {
    pub(super) info: BookInfo,
    pub(super) source: Source,
}

/// The chapters loaded and where the paging stands.
#[derive(Debug)]
pub(super) struct List {
    pub(super) chapters: Vec<Chapter>,
    pub(super) cursor: Option<String>,
    pub(super) source: Option<Source>,
    pub(super) paging: Paging,
}

impl List {
    pub(super) const fn empty() -> Self {
        Self {
            chapters: Vec::new(),
            cursor: None,
            source: None,
            paging: Paging::Loading,
        }
    }
}

/// What the commands and the tasks change, under one lock.
#[derive(Debug)]
pub(super) struct Inner {
    pub(super) phase: Phase,
    /// Counts the loads that restart the list, so a load that was replaced cannot publish.
    pub(super) generation: u64,
    pub(super) order: Order,
    pub(super) book: Option<Shown>,
    pub(super) failure: Option<Failure>,
    pub(super) list: List,
    /// The load in flight: the book and the first page, or one page.
    pub(super) loader: Option<JoinHandle<()>>,
    /// What keeps the join true.
    pub(super) watcher: Option<JoinHandle<()>>,
}

impl Inner {
    pub(super) fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }

    /// Ends every task and the commands.
    pub(super) fn stop(&mut self) {
        self.phase = Phase::Closed;
        let tasks = [self.loader.take(), self.watcher.take()];
        tasks.iter().flatten().for_each(JoinHandle::abort);
    }

    /// Starts another load: the one in flight is replaced.
    pub(super) fn restart(&mut self) -> u64 {
        self.generation = self.generation.saturating_add(1);
        self.loader.take().iter().for_each(JoinHandle::abort);
        self.generation
    }
}

#[derive(Debug)]
pub(super) struct Shared {
    pub(super) ports: Ports,
    pub(super) runtime: Handle,
    pub(super) book: BookId,
    /// The scope the screen was opened in: nothing is read or kept for another one (a sign-out,
    /// a sign-in or another user).
    pub(super) scope: Scope,
    pub(super) state: watch::Sender<State>,
    pub(super) inner: Mutex<Inner>,
}

/// Locks, ignoring a poisoned lock: nothing under it is left half written.
pub(super) fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Shared {
    /// The query of a page of the list.
    pub(super) fn query(&self, inner: &Inner, cursor: Option<String>) -> ChapterQuery {
        let mut query = ChapterQuery::new(self.book.clone());
        query.cursor = cursor;
        query.order = inner.order;
        query
    }

    /// Whether the session is still the one the screen was opened in.
    pub(super) fn standing(&self) -> bool {
        self.ports.readings.scope().is_current(&self.scope)
    }

    pub(super) fn shown(&self, inner: &Inner) -> State {
        match (&inner.book, inner.failure) {
            (Some(book), _) => State::Loaded(Box::new(self.details(inner, book))),
            (None, Some(failure)) => State::Failed(failure),
            (None, None) => State::Loading,
        }
    }

    fn details(&self, inner: &Inner, book: &Shown) -> Details {
        let reads = self.ports.readings.of_book(&self.scope, &self.book);
        let downloads = self.ports.states.of_book(&self.book);
        let inputs = Inputs {
            chapters: &inner.list.chapters,
            reads: &reads,
            downloads: &downloads,
        };
        let rows = rows(&inputs);
        let library = &self.ports.library;
        let next = |chapter: &_| library.cached_chapter(chapter)?.neighbours?.next;
        let primary = primary(&rows, reads.progress.first(), &next);
        Details {
            book: book.info.clone(),
            book_source: book.source,
            order: inner.order,
            chapters: rows,
            chapters_source: inner.list.source,
            paging: inner.list.paging,
            primary,
        }
    }
}

/// Publishes what `inner` holds, or ends the screen when the session changed: it stops reading
/// and shows the end of the session. Does nothing after the close.
pub(super) fn publish(shared: &Shared, inner: &mut Inner) {
    if inner.is_open() {
        let next = view(shared, inner);
        shared.state.send_if_modified(|state| replaced(state, next));
    }
}

fn view(shared: &Shared, inner: &mut Inner) -> State {
    if shared.standing() {
        return shared.shown(inner);
    }
    let ended = Failure::Code(ErrorCode::SessionEnded);
    inner.book = None;
    inner.failure = Some(ended);
    inner.stop();
    State::Failed(ended)
}

fn replaced(state: &mut State, next: State) -> bool {
    let changed = *state != next;
    if changed {
        *state = next;
    }
    changed
}
