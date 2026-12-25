//! The loads of the book and of the pages of the chapter list.

use std::sync::{Arc, MutexGuard};

use gatuno_content::{Book, ChapterPage, ChapterQuery, ContentError, Loaded, Order};

use crate::application::list::List;
use crate::application::shared::{Data, Inner, Shared, Shown, locked};
use crate::domain::{BookInfo, Source, failure_of, source_of};

/// What a load fetches.
#[derive(Debug, Clone)]
pub(super) enum Job {
    /// The book, then the first page of its chapters.
    Book,
    /// A page of the chapters, from the start when there is no cursor.
    Page(Option<String>),
}

/// Starts `job`, replacing the load in flight; a closed screen starts none. The lock is held, so
/// that no command sees a generation without its task.
pub(super) fn launch(shared: &Arc<Shared>, inner: &mut Inner, job: Job) {
    if !inner.is_open() {
        return;
    }
    let generation = inner.restart();
    let task = shared
        .runtime
        .spawn(run(Arc::clone(shared), generation, job));
    inner.loader = Some(task);
}

async fn run(shared: Arc<Shared>, generation: u64, job: Job) {
    match job {
        Job::Book => book(&shared, generation).await,
        Job::Page(cursor) => page(&shared, generation, cursor).await,
    }
}

async fn book(shared: &Shared, generation: u64) {
    let loaded = shared.ports.library.book(&shared.book).await;
    if took_book(shared, generation, loaded) {
        page(shared, generation, None).await;
    }
}

/// Keeps the book that was read, or its failure. Whether the first page follows.
fn took_book(shared: &Shared, generation: u64, loaded: Result<Loaded<Book>, ContentError>) -> bool {
    let found = loaded.map(|book| Shown {
        info: BookInfo::of(&book.value),
        source: source_of(book.origin),
    });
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

async fn page(shared: &Shared, generation: u64, cursor: Option<String>) {
    let query = shared.query(cursor);
    let loaded = shared.ports.library.chapters(&query).await;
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
