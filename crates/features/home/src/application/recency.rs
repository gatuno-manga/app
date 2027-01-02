//! Loads continue reading again when a save changes which books were read last, so the row follows
//! the reading without a reload of the home. A save that changes no book of it asks nothing.
//!
//! A load in flight takes a request to load as answered by it, also when it had read the books
//! before the save. So the books are compared once more after each publication.

use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::{Ask, BookId};
use tokio::sync::Notify;

use crate::application::feed::{Feed, Trigger};
use crate::application::screen::{Ports, never_ends};
use crate::domain::{Accounts, Recents, Watcher};

/// What the load of the row says to this task.
#[derive(Debug, Default)]
pub(super) struct Seen {
    /// The books the row was last read for.
    books: Mutex<Vec<BookId>>,
    /// Told when a load was published.
    published: Notify,
}

impl Seen {
    pub(super) fn reads(&self, books: &[BookId]) {
        *self.books.lock().unwrap_or_else(PoisonError::into_inner) = books.to_vec();
    }

    pub(super) fn published(&self) {
        self.published.notify_one();
    }
}

pub(super) struct Recency {
    row: Row,
    /// Made before the first load, so no save is missed.
    saved: Watcher<()>,
}

/// What the row is read from, and who is told to load it.
struct Row {
    recents: Arc<dyn Recents>,
    accounts: Arc<dyn Accounts>,
    seen: Arc<Seen>,
    continuing: Feed,
}

impl Recency {
    pub(super) fn new(ports: &Ports, (continuing, seen): (&Feed, &Arc<Seen>)) -> Self {
        let row = Row {
            recents: Arc::clone(&ports.recents),
            accounts: Arc::clone(&ports.accounts),
            seen: Arc::clone(seen),
            continuing: continuing.clone(),
        };
        Self {
            row,
            saved: ports.positions.watch(),
        }
    }

    /// Follows until the task is aborted.
    pub(super) async fn follow(self) {
        follow(self.row, self.saved).await;
    }
}

/// What woke the task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Woke {
    Saved,
    Published,
}

async fn follow(row: Row, mut saved: Watcher<()>) {
    let mut last = Woke::Published;
    loop {
        let woke = wake(&row.seen.published, &mut saved).await;
        compare(&row, (woke, &mut last)).await;
    }
}

/// A save is compared at once, and once more after the next publication.
async fn compare(row: &Row, (woke, last): (Woke, &mut Woke)) {
    let due = woke == Woke::Saved || *last == Woke::Saved;
    *last = woke;
    if due {
        tell(row, books(row).await);
    }
}

/// Waits for a save or a publication; the task is ended by the screen.
async fn wake(published: &Notify, saved: &mut Watcher<()>) -> Woke {
    tokio::select! {
        () = published.notified() => Woke::Published,
        () = never_ends(saved) => Woke::Saved,
    }
}

/// The books continue reading would hold now; `None` when the store could not be read.
async fn books(row: &Row) -> Option<Vec<BookId>> {
    let user = row.accounts.current();
    row.recents.recent(&user).await.ok()
}

/// Asks for a load when the books are others than the ones the row was read for.
fn tell(row: &Row, now: Option<Vec<BookId>>) {
    let read = row
        .seen
        .books
        .lock()
        .unwrap_or_else(PoisonError::into_inner);
    let moved = now.is_some_and(|now| *read != now);
    drop(read);
    moved.then(|| row.continuing.send(Trigger::Refresh(Ask::Saved)));
}
