//! The tasks of a screen: the watch that keeps the join true, and the loads of the book and of
//! the pages of the chapter list.

use std::collections::HashSet;
use std::sync::Arc;

use gatuno_content::{Book, ChapterPage, ChapterQuery, ContentError, Loaded, Order};
use gatuno_core::ChapterId;

use crate::application::shared::{Inner, List, Shared, Shown, Wanted, Wish, locked, publish};
use crate::domain::{BookInfo, First, Follow, Openable, Paging, Source, failure_of, source_of};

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
        learn_first(&mut inner, &query, &loaded);
        append(&mut inner.list, loaded);
        publish(shared, &mut inner);
    }
    drop(inner);
}

/// The first page of the list in ascending order, from the server, says which chapter is the
/// first. Any other page does not.
fn learn_first(
    inner: &mut Inner,
    query: &ChapterQuery,
    loaded: &Result<Loaded<ChapterPage>, ContentError>,
) {
    let fresh = query.cursor.is_none() && query.order == Order::Asc;
    let found = loaded.as_ref().ok().filter(|_| fresh).and_then(real_first);
    inner.first = found.unwrap_or_else(|| inner.first.clone());
}

/// The first chapter of an ascending first page the server answered; none from the cache, which
/// can hold a part of the list.
fn real_first(found: &Loaded<ChapterPage>) -> Option<First> {
    let served = source_of(found.origin) == Source::Server;
    let lowest = found
        .value
        .chapters
        .iter()
        .min_by(|left, right| left.index.total_cmp(&right.index));
    let first = lowest.map_or(First::NotOpenable, |chapter| {
        match Openable::of(chapter.status) {
            Openable::Ready => First::Ready(chapter.chapter_id.clone()),
            Openable::NotReady(_) => First::NotOpenable,
        }
    });
    served.then_some(first)
}

/// Whether the load of `generation` may still publish.
fn current(inner: &Inner, generation: u64) -> bool {
    inner.is_open() && inner.generation == generation
}

fn append(list: &mut List, loaded: Result<Loaded<ChapterPage>, ContentError>) {
    match loaded {
        Ok(found) => take(list, found),
        Err(error) => list.paging = Paging::Failed(failure_of(error)),
    }
}

/// Adds a page. A chapter already in the list is not added again, so a list that shifted
/// between two pages repeats no row. One page from the cache makes the whole list a cached one:
/// it is never reported as whole.
fn take(list: &mut List, found: Loaded<ChapterPage>) {
    let cached = source_of(found.origin) == Source::Cache || list.source == Some(Source::Cache);
    let source = if cached {
        Source::Cache
    } else {
        Source::Server
    };
    list.source = Some(source);
    list.paging = paging_after(found.value.next_cursor.as_ref(), source);
    list.cursor.clone_from(&found.value.next_cursor);
    let held: HashSet<ChapterId> = list
        .chapters
        .iter()
        .map(|each| each.chapter_id.clone())
        .collect();
    let new = found
        .value
        .chapters
        .into_iter()
        .filter(|each| !held.contains(&each.chapter_id));
    list.chapters.extend(new);
}

/// Where the paging stands after a page: only the server says that a list is whole.
const fn paging_after(cursor: Option<&String>, source: Source) -> Paging {
    match (cursor, source) {
        (Some(_), _) => Paging::More,
        (None, Source::Server) => Paging::End,
        (None, Source::Cache) => Paging::Cached,
    }
}

/// What the resolver has already asked for, so that a failed lookup is not asked again at every
/// change of the state.
#[derive(Debug, Default)]
struct Tried {
    first: Wish,
    next: Option<ChapterId>,
}

/// Looks up what the pages do not say, when the join wants it: the first chapter of the book
/// from an ascending first page (the pages shown may be descending, or a part), and the chapter
/// after a completed one from its neighbours.
pub(super) async fn resolve(shared: Arc<Shared>) {
    let mut states = shared.state.subscribe();
    let mut tried = Tried::default();
    while states.changed().await.is_ok() {
        let wanted = locked(&shared.wanted).clone();
        look_for_first(&shared, &wanted, &mut tried).await;
        look_for_next(&shared, &wanted, &mut tried).await;
    }
}

async fn look_for_first(shared: &Arc<Shared>, wanted: &Wanted, tried: &mut Tried) {
    if wanted.first == Wish::Skip || tried.first == Wish::Look {
        return;
    }
    tried.first = Wish::Look;
    let query = ChapterQuery::new(shared.book.clone());
    let loaded = shared.ports.library.chapters(&query).await;
    let mut inner = locked(&shared.inner);
    if let Some(found) = loaded.ok().as_ref().and_then(real_first) {
        inner.first = found;
        publish(shared, &mut inner);
    }
    drop(inner);
}

async fn look_for_next(shared: &Arc<Shared>, wanted: &Wanted, tried: &mut Tried) {
    let Some(done) = wanted.next.clone() else {
        return;
    };
    if tried.next.as_ref() == Some(&done) {
        return;
    }
    tried.next = Some(done.clone());
    let neighbours = shared.ports.library.neighbours(&done).await;
    let mut inner = locked(&shared.inner);
    if let Ok(Some(found)) = neighbours {
        let follow = found.next.map_or(Follow::Last, Follow::Next);
        inner.follows.insert(done, follow);
        publish(shared, &mut inner);
    }
    drop(inner);
}

#[cfg(test)]
mod tests {
    use gatuno_content::{ChapterPage, Origin};

    use super::{List, Loaded, Paging, Source, take};

    fn page(next: Option<&str>, origin: Origin) -> Loaded<ChapterPage> {
        let value = ChapterPage {
            chapters: Vec::new(),
            next_cursor: next.map(str::to_owned),
            available_languages: Vec::new(),
        };
        Loaded { value, origin }
    }

    #[test]
    fn a_cached_page_followed_by_a_server_page_is_never_reported_as_whole() {
        let mut list = List::empty();
        take(&mut list, page(Some("next"), Origin::Cache));
        assert_eq!(list.paging, Paging::More);
        take(&mut list, page(None, Origin::Server));
        assert_eq!(list.paging, Paging::Cached);
        assert_eq!(list.source, Some(Source::Cache));
    }

    #[test]
    fn server_pages_only_end_the_list() {
        let mut list = List::empty();
        take(&mut list, page(Some("next"), Origin::Server));
        take(&mut list, page(None, Origin::Server));
        assert_eq!(list.paging, Paging::End);
        assert_eq!(list.source, Some(Source::Server));
    }
}
