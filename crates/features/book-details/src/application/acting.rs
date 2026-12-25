//! The download actions (#464). A command, on the main thread, changes memory and hands an order
//! over; the stores and the server are reached by the tasks here.
//!
//! Orders run one after the other, in the order they were given. They are the user's and not the
//! screen's: a delete tapped just before the screen closes is carried out, and the task ends after
//! the last one. Each carries the session the screen was opened in, and stops at the first
//! chapter it reaches after that session ended.

use std::collections::HashSet;
use std::sync::Arc;

use gatuno_content::Chapter;
use gatuno_core::{ChapterId, ErrorCode, RequestScope};
use gatuno_downloads::{DownloadError, Request, Setting};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use tokio::task::JoinHandle;

use crate::application::shared::{Inner, Listing, Shared, locked};
use crate::domain::{Link, Notice, Openable, Order, Target, Turn};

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

/// Hands an order over. A chapter that is deleted is not queued again by a list that was asked
/// for before.
fn give(inner: &mut Inner, asked: Request, target: Target) {
    let Some((scope, orders)) = hold(inner) else {
        return;
    };
    inner.data.notice = None;
    if let (Request::Delete, Target::Chapters(chapters)) = (asked, &target) {
        inner.spare(chapters);
    }
    let order = Order {
        scope,
        asked,
        target,
    };
    // The receiver lives as long as a sender does.
    let _sent = orders.send(order);
}

pub(super) fn on_chapter(shared: &Shared, chapter: ChapterId, asked: Request) {
    let mut inner = locked(&shared.inner);
    give(&mut inner, asked, Target::Chapters(vec![chapter]));
    drop(inner);
    shared.changed.notify_one();
}

/// Acts on the chapters that are picked and loaded, and leaves the selection mode. With none it
/// does nothing and the mode stays.
pub(super) fn on_selection(shared: &Shared, asked: Request) {
    let mut inner = locked(&shared.inner);
    let chapters = picked(&inner, asked);
    if !chapters.is_empty() {
        inner.data.picked = None;
        give(&mut inner, asked, Target::Chapters(chapters));
    }
    drop(inner);
    shared.changed.notify_one();
}

/// The chapters of the list that are picked, but those the server has not ready for a download,
/// which would fail as not found (`DOWN-C9`).
fn picked(inner: &Inner, asked: Request) -> Vec<ChapterId> {
    let Some(held) = inner.data.picked.as_ref() else {
        return Vec::new();
    };
    let fits = |each: &&Chapter| {
        asked != Request::Download || Openable::of(each.status) == Openable::Ready
    };
    let chapters = inner.data.list.chapters.iter().filter(fits);
    chapters
        .map(|each| &each.chapter_id)
        .filter(|chapter| held.contains(*chapter))
        .cloned()
        .collect()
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
fn for_all(shared: &Shared, inner: &mut Inner, asked: Request) {
    if matches!(asked, Request::Pause | Request::Delete) {
        inner.stop_listing();
    }
    give(inner, asked, Target::Recorded(shared.book.clone()));
}

/// Reads the whole chapter list and then queues it; nothing while one is being read.
fn list(shared: &Arc<Shared>, inner: &mut Inner) {
    let (Some((scope, orders)), None) = (hold(inner), &inner.listing) else {
        return;
    };
    inner.data.notice = None;
    let number = inner.next_listing();
    let task = shared
        .runtime
        .spawn(queue_all(Arc::clone(shared), (number, scope), orders));
    inner.listing = Some(Listing {
        number,
        spared: HashSet::new(),
        task,
    });
}

/// The list is read here and not by the task of the orders, so that a pause does not wait for the
/// pages of a long book.
async fn queue_all(
    shared: Arc<Shared>,
    (number, scope): (u64, RequestScope),
    orders: UnboundedSender<Order>,
) {
    let found = match shared.ports.desk.link() {
        Link::Online => shared.ports.desk.listed(&shared.book).await,
        Link::Offline => Err(DownloadError::NeedsConnection),
    };
    let mut inner = locked(&shared.inner);
    // One that was stopped meanwhile is not there any more.
    let Some(listing) = inner.listing.take_if(|each| each.number == number) else {
        return;
    };
    match found {
        Ok(mut chapters) => {
            chapters.retain(|chapter| !listing.spared.contains(chapter));
            let _sent = orders.send(Order {
                scope,
                asked: Request::Download,
                target: Target::Chapters(chapters),
            });
        }
        Err(error) => inner.data.notice = Some(notice_of(error)),
    }
    drop(inner);
    shared.changed.notify_one();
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
            let before = inner.turning.take();
            let task = turned(Arc::clone(shared), before, change);
            inner.turning = Some(shared.runtime.spawn(task));
        }
    }
    drop(inner);
    shared.changed.notify_one();
}

/// Writes the value. The change before it is stopped and waited for, so the last one asked for is
/// the one that stays: turning it on goes on to ask the server what exists, which can take long.
async fn turned(shared: Arc<Shared>, before: Option<JoinHandle<()>>, change: Turn) {
    if let Some(task) = before {
        task.abort();
        let _ended = task.await;
    }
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

pub(super) fn toggle(shared: &Shared, chapter: &ChapterId) {
    shared.select(|_, held| held.iter_mut().for_each(|picked| flip(picked, chapter)));
}

fn flip(picked: &mut HashSet<ChapterId>, chapter: &ChapterId) {
    if !picked.remove(chapter) {
        picked.insert(chapter.clone());
    }
}

/// Picks every chapter loaded, whether a selection was started or not.
pub(super) fn select_all(shared: &Shared) {
    shared.select(|loaded, held| {
        let mut picked = held.take().unwrap_or_default();
        picked.extend(loaded.iter().map(|each| each.chapter_id.clone()));
        *held = Some(picked);
    });
}
