//! The task that keeps the page true. It alone reads the stores.

use std::sync::Arc;

use gatuno_core::RequestScope;
use gatuno_downloads::ByteCount;
use tokio::task::spawn_blocking;
use tokio::time::{Instant, sleep_until};

use crate::application::shared::{Inner, PACE, Shared};
use crate::domain::{Cause, Item, Link, Page, Seen, Shelf, State, Unreadable, Viewer, Watcher};

/// What one read brought.
struct Found {
    scope: RequestScope,
    items: Result<Vec<Item>, Unreadable>,
    free: Option<ByteCount>,
    link: Link,
}

/// Reads at once, then again at every change, until the sources are gone or the page is closed.
pub(super) async fn keep(shared: Arc<Shared>, mut wake: Watcher) {
    let mut going = Some(());
    while going.is_some() && shared.is_open() {
        let now = Instant::now();
        read(&shared).await;
        let earliest = now.checked_add(PACE).unwrap_or(now);
        going = due(&shared, &mut wake, earliest).await;
        shared.settle();
    }
}

/// Waits until the page is to be read again: at once for anything but a record, and for a record
/// not before `earliest`. `None` when nothing will change any more.
async fn due(shared: &Shared, wake: &mut Watcher, earliest: Instant) -> Option<()> {
    let first = next_cause(shared, wake).await?;
    match first {
        Cause::Surroundings => Some(()),
        Cause::Records => tokio::select! {
            () = sleep_until(earliest) => Some(()),
            end = other_than_records(shared, wake) => end,
        },
    }
}

async fn next_cause(shared: &Shared, wake: &mut Watcher) -> Option<Cause> {
    tokio::select! {
        next = wake.changed() => next,
        () = shared.changed.notified() => Some(Cause::Surroundings),
    }
}

async fn other_than_records(shared: &Shared, wake: &mut Watcher) -> Option<()> {
    let mut cause = Cause::Records;
    while cause == Cause::Records {
        cause = next_cause(shared, wake).await?;
    }
    Some(())
}

/// The stores and the disk are read on a thread that may block.
async fn read(shared: &Arc<Shared>) {
    let ports = shared.ports.clone();
    let found = spawn_blocking(move || find(&*ports.shelf)).await;
    let found = found.unwrap_or_default();
    found.map(|found| take(shared, found)).unwrap_or_default();
}

/// What was read while the session changed is of neither user, and is dropped: the change wakes
/// another read.
fn find(shelf: &dyn Shelf) -> Option<Found> {
    let scope = shelf.scope();
    let (items, free, link) = (shelf.items(&scope), shelf.free(), shelf.link());
    scope.is_current(&shelf.scope()).then_some(Found {
        scope,
        items,
        free,
        link,
    })
}

fn take(shared: &Shared, found: Found) {
    let Found {
        scope,
        items,
        free,
        link,
    } = found;
    shared.publish(scope, |inner| match items {
        Ok(items) => State::Loaded(Box::new(page(inner, (items, link), free))),
        Err(Unreadable) => kept(&shared.state.borrow()),
    });
}

/// A read that fails keeps the page that is shown.
fn kept(now: &State) -> State {
    match now {
        State::Loaded(page) => State::Loaded(page.clone()),
        State::Loading | State::Failed => State::Failed,
    }
}

fn page(inner: &mut Inner, (items, link): (Vec<Item>, Link), free: Option<ByteCount>) -> Page {
    let seen = items.into_iter().map(|each| each.seen(link)).collect();
    let arranged = inner.arrangement.arrange(seen);
    let user = inner.scope.as_ref().and_then(RequestScope::user_id);
    let seen = Seen {
        viewer: Viewer::of(user),
        free,
        notice: inner.notice,
    };
    Page::of(&arranged, seen)
}
