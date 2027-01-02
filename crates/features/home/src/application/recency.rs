//! Loads continue reading again when a save changes which books were read last, so the row follows
//! the reading without a reload of the home. A save that changes no book of it asks nothing.

use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::{Ask, BookId};

use crate::application::feed::{Feed, Trigger};
use crate::application::screen::{Ports, never_ends};
use crate::domain::{Accounts, Recents, Watcher};

/// The books the row was last read for.
pub(super) type Read = Arc<Mutex<Vec<BookId>>>;

pub(super) fn note(read: &Read, books: &[BookId]) {
    *read.lock().unwrap_or_else(PoisonError::into_inner) = books.to_vec();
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
    read: Read,
    continuing: Feed,
}

impl Recency {
    pub(super) fn new(ports: &Ports, (continuing, read): (&Feed, &Read)) -> Self {
        let row = Row {
            recents: Arc::clone(&ports.recents),
            accounts: Arc::clone(&ports.accounts),
            read: Arc::clone(read),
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

async fn follow(row: Row, mut saved: Watcher<()>) {
    while next_save(&mut saved).await {
        tell(&row, books(&row).await);
    }
}

/// Waits for a save; the task is ended by the screen.
async fn next_save(saved: &mut Watcher<()>) -> bool {
    never_ends(saved).await;
    true
}

/// The books continue reading would hold now; `None` when the store could not be read.
async fn books(row: &Row) -> Option<Vec<BookId>> {
    let user = row.accounts.current();
    row.recents.recent(&user).await.ok()
}

/// Asks for a load when the books are others than the ones the row was read for.
fn tell(row: &Row, now: Option<Vec<BookId>>) {
    let read = row.read.lock().unwrap_or_else(PoisonError::into_inner);
    let moved = now.is_some_and(|now| *read != now);
    drop(read);
    moved.then(|| row.continuing.send(Trigger::Refresh(Ask::Saved)));
}
