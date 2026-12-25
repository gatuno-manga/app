//! The loads of the book and of the pages of the chapter list.

use std::sync::{Arc, MutexGuard};

use gatuno_content::{Book, ChapterPage, ChapterQuery, ContentError, Loaded, Order};
use gatuno_core::{Ask, ErrorCode};

use crate::application::list::List;
use crate::application::shared::{Data, Inner, Shared, Shown, locked};
use crate::domain::{BookInfo, Failure, Paging, Source, failure_of, source_of};

/// What a load fetches.
#[derive(Debug, Clone)]
pub(super) enum Job {
    /// The book, then the first page of its chapters.
    Book(Ask),
    /// A page of the chapters, from the start when there is no cursor.
    Page(Option<String>, Ask),
    /// The book and the first page of its chapters from the server, in place of the saved ones,
    /// which stay until both are here.
    Renew,
}

/// Starts `job`, replacing the load in flight; a closed screen starts none. The lock is held, so
/// that no command sees a generation without its task.
pub(super) fn launch(shared: &Arc<Shared>, inner: &mut Inner, job: Job) {
    if !inner.is_open() {
        return;
    }
    let started = Started {
        generation: inner.restart(),
        round: inner.data.round,
    };
    let task = shared.runtime.spawn(run(Arc::clone(shared), started, job));
    inner.loader = Some(task);
}

/// What a load started under.
#[derive(Debug, Clone, Copy)]
struct Started {
    generation: u64,
    /// The round of the data, which a reconnection moves.
    round: u64,
}

async fn run(shared: Arc<Shared>, started: Started, job: Job) {
    let generation = started.generation;
    match job {
        Job::Book(ask) => book(&shared, generation, ask).await,
        Job::Page(cursor, ask) => page(&shared, generation, (cursor, ask)).await,
        Job::Renew => renew(&shared, generation).await,
    }
    finish(&shared, started);
}

/// The server came back while the load ran: what it brought may still be the saved copy.
fn finish(shared: &Arc<Shared>, started: Started) {
    let Some(mut inner) = current(shared, started.generation) else {
        return;
    };
    // The handle is this task's own: dropping it detaches, it does not abort.
    inner.loader = None;
    if inner.data.round != started.round {
        repeat(shared, &mut inner);
    }
}

/// The server answers again: asks once for what came without it. A load in flight is judged when
/// it ends.
pub(super) fn reconnected(shared: &Arc<Shared>) {
    let mut inner = locked(&shared.inner);
    if inner.loader.is_none() {
        repeat(shared, &mut inner);
    }
}

fn repeat(shared: &Arc<Shared>, inner: &mut Inner) {
    let Some(job) = missing(&mut inner.data) else {
        return;
    };
    launch(shared, inner, job);
    shared.changed.notify_one();
}

/// What the screen lacks because the server did not answer. An error of the server is not that:
/// it is left to Retry.
fn missing(data: &mut Data) -> Option<Job> {
    if data.failure.is_some_and(is_silence) {
        data.failure = None;
        return Some(Job::Book(Ask::Saved));
    }
    let saved = Some(Source::Cache);
    if data.book.as_ref().map(|book| book.source) == saved || data.list.source == saved {
        return Some(Job::Renew);
    }
    match data.list.paging {
        Paging::Failed(failure) if is_silence(failure) => {
            data.list.paging = Paging::LoadingMore;
            Some(Job::Page(data.list.cursor.clone(), Ask::Saved))
        }
        _ => None,
    }
}

const fn is_silence(failure: Failure) -> bool {
    matches!(
        failure,
        Failure::Offline | Failure::Code(ErrorCode::Offline | ErrorCode::Transient)
    )
}

async fn renew(shared: &Shared, generation: u64) {
    let library = &shared.ports.library;
    let Ok(book) = library.book(&shared.book, Ask::ServerOnly).await else {
        return;
    };
    let query = shared.query(None);
    let Ok(page) = library.chapters(&query, Ask::ServerOnly).await else {
        return;
    };
    let Some(mut inner) = current(shared, generation) else {
        return;
    };
    let data = &mut inner.data;
    data.book = Some(shown(&book));
    data.list = List::empty();
    let _learned = learn_page(data, &query, &page);
    data.list.append(Ok(page));
    drop(inner);
    shared.changed.notify_one();
}

fn shown(book: &Loaded<Book>) -> Shown {
    Shown {
        info: BookInfo::of(&book.value),
        source: source_of(book.origin),
    }
}

async fn book(shared: &Shared, generation: u64, ask: Ask) {
    let loaded = shared.ports.library.book(&shared.book, ask).await;
    if took_book(shared, generation, loaded) {
        page(shared, generation, (None, ask)).await;
    }
}

/// Keeps the book that was read, or its failure. Whether the first page follows.
fn took_book(shared: &Shared, generation: u64, loaded: Result<Loaded<Book>, ContentError>) -> bool {
    let found = loaded.map(|book| shown(&book));
    let Some(mut inner) = current(shared, generation) else {
        return false;
    };
    let kept = keep(&mut inner.data, found);
    drop(inner);
    shared.changed.notify_one();
    kept
}

fn keep(data: &mut Data, found: Result<Shown, ContentError>) -> bool {
    data.list = List::empty();
    data.failure = found.as_ref().err().copied().map(failure_of);
    data.book = found.ok();
    data.book.is_some()
}

async fn page(shared: &Shared, generation: u64, (cursor, ask): (Option<String>, Ask)) {
    let query = shared.query(cursor);
    let loaded = shared.ports.library.chapters(&query, ask).await;
    let Some(mut inner) = current(shared, generation) else {
        return;
    };
    let _learned = loaded
        .as_ref()
        .ok()
        .and_then(|found| learn_page(&mut inner.data, &query, found));
    inner.data.list.append(loaded);
    drop(inner);
    shared.changed.notify_one();
}

/// Learns from a page of the list the server answered: the status of its chapters and, from the
/// first page in ascending order, which chapter is the first. None when the cache answered: its
/// page can be a part of the list, so it says neither.
pub(super) fn learn_page(
    data: &mut Data,
    query: &ChapterQuery,
    found: &Loaded<ChapterPage>,
) -> Option<()> {
    let page = served(found)?;
    let learned = Arc::make_mut(&mut data.learned);
    match (&query.cursor, query.order) {
        (None, Order::Asc) => learned.take_first_page(page),
        _ => learned.take_page(page),
    }
    Some(())
}

/// The value the server answered; none when the cache did.
pub(super) fn served<T>(found: &Loaded<T>) -> Option<&T> {
    (source_of(found.origin) == Source::Server).then_some(&found.value)
}

/// The data, while the load of `generation` may still change it.
fn current(shared: &Shared, generation: u64) -> Option<MutexGuard<'_, Inner>> {
    let inner = locked(&shared.inner);
    (inner.is_open() && inner.generation == generation).then_some(inner)
}
