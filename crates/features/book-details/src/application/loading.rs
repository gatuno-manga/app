//! The tasks of a screen: the watch that keeps the join true, and the loads of the book and of
//! the pages of the chapter list.

use std::sync::Arc;

use gatuno_content::{Book, ChapterPage, ContentError, Loaded};

use crate::application::shared::{Inner, List, Shared, Shown, locked, publish};
use crate::domain::{BookInfo, Paging, Source, failure_of, source_of};

/// What a load fetches.
#[derive(Debug, Clone)]
pub(super) enum Job {
    /// The book, then the first page of its chapters.
    Book,
    /// A page of the chapters, from the start when there is no cursor.
    Page(Option<String>),
}

/// Starts `job`, replacing the load in flight. The lock is held, so that no command sees a
/// generation without its task.
pub(super) fn launch(shared: &Arc<Shared>, inner: &mut Inner, job: Job) {
    let generation = inner.restart();
    let task = shared
        .runtime
        .spawn(run(Arc::clone(shared), generation, job));
    inner.loader = Some(task);
}

/// Wakes on every change of the sources of the join and publishes it again.
pub(super) async fn watch(shared: Arc<Shared>) {
    // The watcher is made before the first load reads, so no change falls between the two.
    let mut wake = shared.ports.changes.watch(&shared.book);
    launch(&shared, &mut locked(&shared.inner), Job::Book);
    while wake.changed().await.is_some() {
        publish(&shared, &mut locked(&shared.inner));
    }
}

async fn run(shared: Arc<Shared>, generation: u64, job: Job) {
    match job {
        Job::Book => book(&shared, generation).await,
        Job::Page(cursor) => page(&shared, generation, cursor).await,
    }
}

async fn book(shared: &Arc<Shared>, generation: u64) {
    let loaded = shared.ports.library.book(&shared.book).await;
    if took_book(shared, generation, loaded) {
        page(shared, generation, None).await;
    }
}

/// Keeps the book that was read, or its failure. Whether the first page follows.
fn took_book(shared: &Shared, generation: u64, loaded: Result<Loaded<Book>, ContentError>) -> bool {
    let mut inner = locked(&shared.inner);
    if !current(&inner, generation) {
        return false;
    }
    let found = loaded.map(|book| Shown {
        info: BookInfo::of(&book.value),
        source: source_of(book.origin),
    });
    let kept = keep(&mut inner, found);
    publish(shared, &mut inner);
    drop(inner);
    kept
}

fn keep(inner: &mut Inner, found: Result<Shown, ContentError>) -> bool {
    inner.list = List::empty();
    match found {
        Ok(shown) => {
            inner.book = Some(shown);
            inner.failure = None;
        }
        Err(error) => {
            inner.book = None;
            inner.failure = Some(failure_of(error));
        }
    }
    inner.book.is_some()
}

async fn page(shared: &Arc<Shared>, generation: u64, cursor: Option<String>) {
    let query = shared.query(&locked(&shared.inner), cursor);
    let loaded = shared.ports.library.chapters(&query).await;
    let mut inner = locked(&shared.inner);
    if current(&inner, generation) {
        append(&mut inner.list, loaded);
        publish(shared, &mut inner);
    }
    drop(inner);
}

/// Whether the load of `generation` may still publish.
fn current(inner: &Inner, generation: u64) -> bool {
    inner.is_open() && inner.generation == generation
}

fn append(list: &mut List, loaded: Result<Loaded<ChapterPage>, ContentError>) {
    match loaded {
        Ok(found) => {
            list.source = Some(source_of(found.origin));
            list.paging = paging_after(&found);
            list.cursor.clone_from(&found.value.next_cursor);
            list.chapters.extend(found.value.chapters);
        }
        Err(error) => list.paging = Paging::Failed(failure_of(error)),
    }
}

/// Where the paging stands after a page: only the server says that a list is whole.
const fn paging_after(found: &Loaded<ChapterPage>) -> Paging {
    match (&found.value.next_cursor, source_of(found.origin)) {
        (Some(_), _) => Paging::More,
        (None, Source::Server) => Paging::End,
        (None, Source::Cache) => Paging::Cached,
    }
}
