//! The loads of the book and of the pages of the chapter list.

use std::sync::{Arc, MutexGuard};

use gatuno_content::{Book, ChapterPage, ChapterQuery, ContentError, Loaded, Order};
use gatuno_core::{Ask, ErrorCode};

use crate::application::shared::{Choice, Data, Inner, Shared, Shown, locked, prune_picked};
use crate::application::{asking, choosing};
use crate::domain::{BookInfo, Failure, Paging, Source, failure_of, source_of};

/// What a load fetches.
#[derive(Debug, Clone)]
pub(super) enum Job {
    /// The book, then the first page of its chapters.
    Book(Ask),
    /// A page of the chapters, from the start when there is no cursor.
    Page(Option<String>, Ask),
    /// What came without the server, from it: a saved book, and a saved list from its first page or
    /// the one page that failed. What is on screen stays until each is here.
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
    let page = matches!(data.list.paging, Paging::Failed(failure) if is_silence(failure));
    let saved = data.list.source.is_some_and(Source::is_saved) || is_book_saved(data);
    (page || saved).then_some(Job::Renew)
}

pub(super) fn is_book_saved(data: &Data) -> bool {
    let book = data.book.as_ref();
    book.is_some_and(|book| book.source.is_saved())
}

/// The page that got no answer, to ask for it alone: the chapters before it stay.
pub(super) fn unanswered_page(data: &mut Data, ask: Ask) -> Option<Job> {
    match data.list.paging {
        Paging::Failed(failure) if is_silence(failure) => {
            data.list.paging = Paging::LoadingMore;
            Some(Job::Page(data.list.cursor.clone(), ask))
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

async fn renew(shared: &Arc<Shared>, generation: u64) {
    if is_book_saved(&locked(&shared.inner).data) {
        renew_book(shared, generation).await;
    }
    let (source, page) = {
        let data = &mut locked(&shared.inner).data;
        (data.list.source, unanswered_page(data, Ask::ServerOnly))
    };
    match (source, page) {
        (Some(Source::Cache | Source::Limited), _) => renew_list(shared, generation).await,
        (_, Some(Job::Page(cursor, ask))) => self::page(shared, generation, (cursor, ask)).await,
        _ => {}
    }
}

async fn renew_book(shared: &Shared, generation: u64) {
    let asked = shared.ports.library.book(&shared.book, Ask::ServerOnly);
    let (Ok(book), Some(mut inner)) = (asked.await, current(shared, generation)) else {
        return;
    };
    inner.data.book = Some(shown(&book));
    drop(inner);
    shared.changed.notify_one();
}

async fn renew_list(shared: &Shared, generation: u64) {
    let query = shared.query(None);
    let asked = asking::chapters(shared, &query, Ask::ServerOnly);
    let (Ok(page), Some(mut inner)) = (asked.await, current(shared, generation)) else {
        return;
    };
    let data = &mut inner.data;
    data.drop_list();
    take_languages(data, &page);
    let _learned = learn_page(data, &query, &page);
    data.list.append(Ok(page));
    prune_picked(data);
    drop(inner);
    shared.changed.notify_one();
}

fn shown(book: &Loaded<Book>) -> Shown {
    Shown {
        info: BookInfo::of(&book.value),
        source: source_of(book.origin),
    }
}

async fn book(shared: &Arc<Shared>, generation: u64, ask: Ask) {
    let loaded = shared.ports.library.book(&shared.book, ask).await;
    if took_book(shared, generation, loaded) {
        recall(shared, generation);
        page(shared, generation, (None, ask)).await;
    }
}

/// Keeps the book that was read, or its failure. Whether the first page follows.
/// Reads the choice of this device and the languages of the chapters it saved, once, before the
/// first page is asked for.
fn recall(shared: &Shared, generation: u64) {
    if locked(&shared.inner).data.choice == Choice::Read {
        return;
    }
    let library = &shared.ports.library;
    let chosen = library.chosen_language(&shared.book);
    let cached = library.cached_chapters(&shared.book);
    let Some(mut inner) = current(shared, generation) else {
        return;
    };
    inner.data.language = chosen;
    inner.data.choice = Choice::Read;
    Arc::make_mut(&mut inner.data.tongues).learn(&cached);
}

/// Takes what a page says of the languages of the book, and answers whether the server says
/// the book no longer has the language chosen.
fn take_languages(data: &mut Data, found: &Loaded<ChapterPage>) -> bool {
    let page = &found.value;
    Arc::make_mut(&mut data.tongues).learn(&page.chapters);
    if !page.available_languages.is_empty() && *data.available != page.available_languages {
        data.available = Arc::new(page.available_languages.clone());
    }
    is_gone(data, found)
}

/// Whether the server says the book no longer has the language chosen.
fn is_gone(data: &Data, found: &Loaded<ChapterPage>) -> bool {
    let chosen = data.language.as_ref();
    let listed = served(found).map(|page| &page.available_languages);
    chosen
        .zip(listed)
        .is_some_and(|(chosen, languages)| !languages.is_empty() && !languages.contains(chosen))
}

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
    data.drop_list();
    data.failure = found.as_ref().err().copied().map(failure_of);
    data.book = found.ok();
    data.book.is_some()
}

/// Saved chapters do not continue a list of the server: they would make all of it a saved one,
/// which the next reconnect takes back to its first page.
fn is_of_server(shared: &Shared) -> bool {
    locked(&shared.inner).data.list.source == Some(Source::Server)
}

async fn page(shared: &Arc<Shared>, generation: u64, (cursor, ask): (Option<String>, Ask)) {
    let mut wanted = Some(cursor);
    while let Some(cursor) = wanted {
        wanted = one_page(shared, generation, (cursor, ask)).await.map(Some);
    }
}

/// Loads a page into the list. The cursor of the page to load at once, when this one brought no
/// chapter that is not listed.
async fn one_page(
    shared: &Arc<Shared>,
    generation: u64,
    (cursor, ask): (Option<String>, Ask),
) -> Option<String> {
    let continues = cursor.is_some() && is_of_server(shared);
    let query = shared.query(cursor);
    let ask = if continues { Ask::ServerOnly } else { ask };
    let loaded = asking::chapters(shared, &query, ask).await;
    let mut inner = current(shared, generation)?;
    let next = take_page(shared, &mut inner, (&query, loaded));
    drop(inner);
    shared.changed.notify_one();
    next
}

/// Adds the answer to a page to the list, and gives the cursor to go on to when it brought
/// nothing.
fn take_page(
    shared: &Arc<Shared>,
    inner: &mut Inner,
    (query, loaded): (&ChapterQuery, Result<Loaded<ChapterPage>, ContentError>),
) -> Option<String> {
    let gone = loaded
        .as_ref()
        .is_ok_and(|found| take_languages(&mut inner.data, found));
    if gone {
        choosing::choose(shared, inner, None);
        return None;
    }
    let _learned = loaded
        .as_ref()
        .ok()
        .and_then(|found| learn_page(&mut inner.data, query, found));
    let list = &mut inner.data.list;
    let held = list.chapters.len();
    list.append(loaded);
    let next = list.beyond_repeats(held, query.cursor.as_deref());
    prune_picked(&mut inner.data);
    next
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
