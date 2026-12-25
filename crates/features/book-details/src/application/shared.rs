//! What the tasks and the commands of one screen share.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::{Chapter, ChapterQuery, Order};
use gatuno_core::{BookId, ChapterId, ErrorCode};
use gatuno_progress::Scope;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::domain::{
    BookInfo, Changes, ChapterRow, Context, Details, Failure, First, Follow, Inputs, Knowledge,
    Library, Openable, Paging, Primary, Readings, Source, State, States, primary, rows,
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
    /// What looks up what the pages do not say: the first chapter, and the one after a
    /// completed chapter.
    pub(super) resolver: Option<JoinHandle<()>>,
    /// The first chapter of the book, whatever order or pages are shown.
    pub(super) first: First,
    /// The chapter after a chapter, as the server said it.
    pub(super) follows: HashMap<ChapterId, Follow>,
}

impl Inner {
    /// A screen not yet loaded, open to commands.
    pub(super) fn new() -> Self {
        Self {
            phase: Phase::Open,
            generation: 0,
            order: Order::Asc,
            book: None,
            failure: None,
            list: List::empty(),
            loader: None,
            watcher: None,
            resolver: None,
            first: First::Unknown,
            follows: HashMap::new(),
        }
    }

    pub(super) fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }

    /// Ends every task and the commands.
    pub(super) fn stop(&mut self) {
        self.phase = Phase::Closed;
        let tasks = [
            self.loader.take(),
            self.watcher.take(),
            self.resolver.take(),
        ];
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
    /// What the last join could not answer and a lookup would: set while it is built, read by
    /// the resolver. Never held together with `inner` by the resolver.
    pub(super) wanted: Mutex<Wanted>,
}

/// Whether the first chapter is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Wish {
    #[default]
    Skip,
    Look,
}

/// What a lookup would settle.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Wanted {
    pub(super) first: Wish,
    /// The completed chapter whose next is unknown.
    pub(super) next: Option<ChapterId>,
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
        self.scope.is_current(&self.ports.readings.scope())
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
        let primary = self.primary_of(inner, (&rows, reads.progress.first()));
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

    fn primary_of(
        &self,
        inner: &Inner,
        (rows, last): (&[ChapterRow], Option<&gatuno_progress::ChapterProgress>),
    ) -> Primary {
        let know = Known {
            shared: self,
            inner,
            rows,
        };
        let context = Context {
            last,
            first: &inner.first,
            know: &know,
        };
        self.want(inner, &context);
        primary(&context)
    }

    /// Notes what a lookup would settle, for the resolver.
    fn want(&self, inner: &Inner, context: &Context<'_>) {
        let loaded = inner.list.paging != Paging::Loading;
        let first = match (loaded, &inner.first) {
            (true, First::Unknown) => Wish::Look,
            _ => Wish::Skip,
        };
        let unknown = |done: &ChapterId| context.know.follow(done) == Follow::Unknown;
        let next = context
            .last
            .filter(|row| row.completion == gatuno_progress::Completion::Completed)
            .map(|row| row.chapter.clone())
            .filter(unknown);
        *locked(&self.wanted) = Wanted { first, next };
    }
}

/// What the screen knows of the chapters, from the rows, what the server said and the cache.
#[derive(Debug)]
struct Known<'data> {
    shared: &'data Shared,
    inner: &'data Inner,
    rows: &'data [ChapterRow],
}

impl Known<'_> {
    fn row(&self, chapter: &ChapterId) -> Option<&ChapterRow> {
        self.rows.iter().find(|row| row.chapter_id == *chapter)
    }

    /// The loaded chapters are a run from one end of the list, so the next index among them is
    /// the next chapter.
    fn loaded_after(&self, index: f64) -> Option<ChapterId> {
        let higher = self.rows.iter().filter(|row| row.index > index);
        let next = higher.min_by(|left, right| left.index.total_cmp(&right.index));
        next.map(|row| row.chapter_id.clone())
    }
}

impl Known<'_> {
    /// What the cache says of the chapter after `chapter`, when no page and no lookup did.
    fn cached_follow(&self, chapter: &ChapterId, loaded: Option<&ChapterRow>) -> Follow {
        let whole = loaded.is_some() && self.inner.list.paging == Paging::End;
        let cached = self.shared.ports.library.cached_chapter(chapter);
        match cached.and_then(|found| found.neighbours) {
            Some(neighbours) => neighbours.next.map_or(Follow::Last, Follow::Next),
            None if whole => Follow::Last,
            None => Follow::Unknown,
        }
    }
}

impl Knowledge for Known<'_> {
    fn follow(&self, chapter: &ChapterId) -> Follow {
        let loaded = self.row(chapter);
        let after = loaded.and_then(|row| self.loaded_after(row.index));
        let said = self.inner.follows.get(chapter).cloned();
        after
            .map(Follow::Next)
            .or(said)
            .unwrap_or_else(|| self.cached_follow(chapter, loaded))
    }

    fn openable(&self, chapter: &ChapterId) -> Openable {
        let cached = || cached_openable(self.shared.ports.library.as_ref(), chapter);
        self.row(chapter).map_or_else(cached, |row| row.openable)
    }
}

/// Whether the cache says a chapter that is not in the rows can be opened; one it knows nothing
/// of can.
fn cached_openable(library: &dyn Library, chapter: &ChapterId) -> Openable {
    let found = library.cached_chapter(chapter);
    Openable::of(found.and_then(|each| each.status))
}

/// Publishes what `inner` holds, or ends the screen when the session changed: it stops reading
/// and shows the end of the session. Does nothing after the close.
pub(super) fn publish(shared: &Shared, inner: &mut Inner) {
    // The join reads `progress` and `downloads` with the lock held: both are local store reads
    // that never wait on the network, and holding it keeps the state, the list and the reads of
    // one publish consistent with one another.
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
