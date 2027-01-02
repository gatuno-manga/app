//! The download actions (#464). A command, on the main thread, changes memory and hands an order
//! over; the stores and the server are reached by the tasks here.
//!
//! Orders run one after the other, in the order they were given. They are the user's and not the
//! screen's: a delete tapped just before the screen closes is carried out, and the task ends after
//! the last one. Each carries the session the screen was opened in, and stops at the first
//! chapter it reaches after that session ended.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gatuno_content::Chapter;
use gatuno_core::{ChapterId, ErrorCode, RequestScope, UserId};
use gatuno_downloads::{
    CutShort, DownloadError, Listed, Readiness, Request, Selection, Setting, of_language,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::task::JoinHandle;

use crate::application::shared::{Data, Inner, Listing, Shared, locked};
use crate::domain::{
    ChapterRow, Link, Notice, Order, Pick, Source, State, Turn, fits, same_number,
};

/// Carries the orders out until the last sender is gone: the screen closed or its session ended,
/// and no list of a whole book is on its way.
pub(super) async fn serve(shared: Arc<Shared>, mut orders: UnboundedReceiver<Order>) {
    while let Some(order) = orders.recv().await {
        match shared.ports.desk.apply(order).await {
            0 => (),
            chapters => tell(&shared, Notice::Incomplete { chapters }),
        }
    }
}

fn tell(shared: &Shared, notice: Notice) {
    shared.update(|data| data.notice = Some(notice));
}

/// What an action needs of a screen that shows a book: the session it is of and the way to the
/// orders.
fn hold(inner: &Inner) -> Option<(RequestScope, UnboundedSender<Order>)> {
    inner.data.book.as_ref()?;
    inner.scope.clone().zip(inner.orders.clone())
}

/// Hands an order over. It is noted here and not when it is carried out: a pause or a delete stops
/// at once what was asked to be queued before, by this screen or another, also an order that is
/// being written.
fn give(shared: &Shared, inner: &mut Inner, (asked, target): (Request, Selection)) {
    let Some((scope, orders)) = hold(inner) else {
        return;
    };
    inner.data.notice = None;
    let order = Order {
        intent: shared.ports.desk.begin((asked, &target), &shared.book),
        scope,
        asked,
        target,
    };
    // The receiver lives as long as a sender does.
    let _sent = orders.send(order);
}

pub(super) fn on_chapter(shared: &Shared, chapter: ChapterId, asked: Request) {
    let mut inner = locked(&shared.inner);
    let one = Selection::Chapters(vec![chapter]);
    give(shared, &mut inner, (asked, one));
    drop(inner);
    shared.changed.notify_one();
}

/// Acts on the chapters that are picked and loaded, and leaves the selection mode. When it would do
/// nothing to any of them it does nothing, and the selection stays.
pub(super) fn on_selection(shared: &Shared, asked: Request) {
    let mut inner = locked(&shared.inner);
    let chapters = fitting(&shared.state.borrow(), &inner, asked);
    if !chapters.is_empty() {
        inner.data.picked = None;
        give(shared, &mut inner, (asked, Selection::Chapters(chapters)));
    }
    drop(inner);
    shared.changed.notify_one();
}

/// The picked chapters `asked` does something to, as the state shows them, in the order of the
/// list. One that is loaded and not shown yet counts as fitting: the order leaves it as it is when
/// it does not.
fn fitting(state: &State, inner: &Inner, asked: Request) -> Vec<ChapterId> {
    let Some(held) = inner.data.picked.as_ref() else {
        return Vec::new();
    };
    let rows: HashMap<&ChapterId, &ChapterRow> = match state {
        State::Loaded(details) => details
            .chapters
            .iter()
            .map(|row| (&row.chapter_id, row))
            .collect(),
        _ => HashMap::new(),
    };
    let wanted = |each: &&Chapter| {
        let shown = rows.get(&each.chapter_id);
        held.contains(&each.chapter_id) && shown.is_none_or(|row| fits(row, asked))
    };
    let chapters = inner.data.list.chapters.iter().filter(wanted);
    chapters.map(|each| each.chapter_id.clone()).collect()
}

pub(super) fn on_book(shared: &Arc<Shared>, asked: Request) {
    let mut inner = locked(&shared.inner);
    match asked {
        Request::Download => list(shared, &mut inner),
        _ => for_all(shared, &mut inner, asked),
    }
    drop(inner);
    shared.changed.notify_one();
}

/// Acts on every chapter of the book that has a download. To pause or delete all is also to stop
/// asking for all.
/// The action of the summary is for what the summary counts, so with one language listed it is
/// for its chapters alone. Delete all removes the whole book, always.
fn for_all(shared: &Shared, inner: &mut Inner, asked: Request) {
    let language = inner.data.language.clone();
    let language = language.filter(|_| asked != Request::Delete);
    // A list of the whole book that queues other languages too goes on: the pause holds back
    // the chapters of its own language.
    let listed = inner.listing.as_ref().map(|each| each.language.clone());
    let ends_listing = language.is_none() || listed.flatten() == language;
    if matches!(asked, Request::Pause | Request::Delete) && ends_listing {
        inner.stop_listing();
    }
    let book = shared.book.clone();
    // Which chapters are of the language is read when the order runs, not from what is shown.
    let target = match language {
        Some(language) => Selection::Language { book, language },
        None => Selection::Book(book),
    };
    give(shared, inner, (asked, target));
}

/// Reads the whole chapter list and then queues it; nothing while one is being read.
fn list(shared: &Arc<Shared>, inner: &mut Inner) {
    let (Some((scope, orders)), None) = (hold(inner), &inner.listing) else {
        return;
    };
    inner.data.notice = None;
    let number = inner.next_listing();
    let whole = Selection::Book(shared.book.clone());
    let intent = shared
        .ports
        .desk
        .begin((Request::Download, &whole), &shared.book);
    let order = Order {
        scope,
        asked: Request::Download,
        target: whole,
        intent,
    };
    let wanted = inner.data.language.clone();
    let language = wanted.clone();
    let task = queue_all(Arc::clone(shared), number, (order, orders, wanted));
    inner.listing = Some(Listing {
        number,
        language,
        task: shared.runtime.spawn(task),
    });
}

/// The list is read here and not by the task of the orders, so that a pause does not wait for the
/// pages of a long book.
async fn queue_all(
    shared: Arc<Shared>,
    number: u64,
    (order, orders, wanted): (Order, UnboundedSender<Order>, Option<String>),
) {
    let found = match shared.ports.desk.link() {
        Link::Online => shared.ports.desk.listed(&shared.book).await,
        Link::Offline => Err(DownloadError::NeedsConnection),
    };
    let mut inner = locked(&shared.inner);
    // One that this screen stopped meanwhile is not there any more.
    if inner
        .listing
        .take_if(|each| each.number == number)
        .is_none()
    {
        return;
    }
    // One that another screen or the notification stopped has nothing left to say.
    if !order.intent.is_stopped() {
        inner.data.notice = match found {
            Ok(listed) => queued(&inner.data, (listed, wanted), (order, orders)),
            Err(error) => Some(notice_of(error)),
        };
    }
    drop(inner);
    shared.changed.notify_one();
}

/// Hands over the order for the chapters of the list that are ready. What there is to say of it:
/// the server gave fewer chapters than it states.
fn queued(
    data: &Data,
    (listed, wanted): (Vec<Listed>, Option<String>),
    (order, orders): (Order, UnboundedSender<Order>),
) -> Option<Notice> {
    // The count of the book is of every language, so the whole list is held to it.
    let notice = cut_short(data, &listed);
    let ready = of_language(listed, wanted.as_deref())
        .into_iter()
        .filter(|each| each.readiness == Readiness::Ready);
    let _sent = orders.send(Order {
        target: Selection::Chapters(ready.map(|each| each.chapter).collect()),
        ..order
    });
    notice
}

/// The rule is the one of every download of a whole book; a count from the cache says nothing.
fn cut_short(data: &Data, listed: &[Listed]) -> Option<Notice> {
    let book = data.book.as_ref()?;
    let total = book.info.chapter_count;
    let stated = total.filter(|_| book.source == Source::Server);
    let CutShort { listed, total } = gatuno_downloads::cut_short(listed, stated)?;
    Some(Notice::ListCutShort { listed, total })
}

const fn notice_of(error: DownloadError) -> Notice {
    match error {
        DownloadError::NeedsConnection => Notice::ServerNeeded,
        DownloadError::Catalog(code) => Notice::Failed(code),
        _ => Notice::Failed(ErrorCode::Transient),
    }
}

/// Sets the automatic download of the book. A guest cannot turn it on, since no check of new
/// chapters runs for one (`DOWN-C17`), and can turn it off.
pub(super) fn turn(shared: &Arc<Shared>, setting: Setting) {
    let mut inner = locked(&shared.inner);
    match (hold(&inner), setting) {
        (None, _) => (),
        (Some((scope, _)), Setting::Enabled) if scope.user_id().is_none() => {
            inner.data.notice = Some(Notice::SignInNeeded);
        }
        (Some((scope, _)), _) => {
            inner.data.notice = None;
            let change = Turn {
                scope,
                book: shared.book.clone(),
                setting,
            };
            inner.turning.iter().for_each(JoinHandle::abort);
            let task = turned(Arc::clone(shared), change);
            inner.turning = Some(shared.runtime.spawn(task));
        }
    }
    drop(inner);
    shared.changed.notify_one();
}

/// Writes the value. The changes before it were told to stop, and the one that was being made is
/// waited for, so the last one asked for is the one that stays: turning it on goes on to ask the
/// server what exists, which can take long.
async fn turned(shared: Arc<Shared>, change: Turn) {
    let _turn = shared.turn.lock().await;
    if shared.ports.desk.set_automatic(change).await.is_err() {
        tell(&shared, Notice::Failed(ErrorCode::Transient));
    }
}

/// Starts the selection mode, with `first` picked too (`DOWN-C4`).
pub(super) fn start_selection(shared: &Shared, first: Option<ChapterId>) {
    shared.select(|_, held| {
        let mut picked = held.take().unwrap_or_default();
        picked.extend(first);
        *held = Some(picked);
    });
}

/// Picks `chapters` again, for the user of the screen alone.
pub(super) fn restore_selection(shared: &Shared, owner: Option<&UserId>, chapters: Vec<ChapterId>) {
    let scope = locked(&shared.inner).scope.clone();
    if scope.is_none_or(|each| each.user_id() != owner) {
        return;
    }
    shared.select(|_, held| {
        let mut picked = held.take().unwrap_or_default();
        picked.extend(chapters);
        *held = Some(picked);
    });
}

pub(super) fn toggle(shared: &Shared, chapter: &ChapterId) {
    shared.select(|_, held| held.iter_mut().for_each(|picked| flip(picked, chapter)));
}

fn flip(picked: &mut HashSet<ChapterId>, chapter: &ChapterId) {
    if !picked.remove(chapter) {
        picked.insert(chapter.clone());
    }
}

/// Picks every chapter loaded, whether a selection was started or not.
pub(super) fn toggle_group(shared: &Shared, chapter: &ChapterId) {
    let chapters = group_of(&shared.state.borrow(), chapter);
    shared.select(|_, held| {
        let _done = held.as_mut().map(|picked| flip_group(picked, &chapters));
    });
}

/// Picks all of `chapters`, or none of them when all are picked.
fn flip_group(picked: &mut HashSet<ChapterId>, chapters: &[ChapterId]) {
    let all = chapters.iter().all(|each| picked.contains(each));
    picked.retain(|each| !chapters.contains(each));
    picked.extend(chapters.iter().filter(|_| !all).cloned());
}

/// The chapters of the number of `chapter` that can be picked, as they are shown.
fn group_of(state: &State, chapter: &ChapterId) -> Vec<ChapterId> {
    let State::Loaded(details) = state else {
        return Vec::new();
    };
    let mut rows = details.chapters.iter();
    let Some(asked) = rows.find(|row| row.chapter_id == *chapter) else {
        return Vec::new();
    };
    let numbered = details
        .chapters
        .iter()
        .filter(|row| same_number(row.index, asked.index) && row.pick != Pick::Unavailable);
    numbered.map(|row| row.chapter_id.clone()).collect()
}

pub(super) fn select_all(shared: &Shared) {
    shared.select(|loaded, held| {
        let mut picked = held.take().unwrap_or_default();
        picked.extend(loaded.iter().map(|each| each.chapter_id.clone()));
        *held = Some(picked);
    });
}
