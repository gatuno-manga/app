//! The readings of the cards over `progress` and the user of `session`.

use std::collections::HashMap;
use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_progress::{Changes, Progress, Reading, UserKey};
use gatuno_session::Session;

use crate::domain::{PortFuture, Positions, Watcher, Watching};

/// The port over [`Progress`].
#[derive(Debug, Clone)]
pub struct StoredPositions {
    progress: Arc<Progress>,
    session: Arc<Session>,
}

impl StoredPositions {
    /// The port over `progress`, for the user of `session`.
    #[must_use]
    pub const fn new(progress: Arc<Progress>, session: Arc<Session>) -> Self {
        Self { progress, session }
    }
}

impl Positions for StoredPositions {
    fn user(&self) -> UserKey {
        UserKey::of(self.session.auth_state().current().user_id())
    }

    fn readings<'port>(
        &'port self,
        user: &'port UserKey,
        books: Vec<BookId>,
    ) -> PortFuture<'port, Option<HashMap<BookId, Reading>>> {
        Box::pin(read(Arc::clone(&self.progress), user.clone(), books))
    }

    fn watch(&self) -> Watcher<()> {
        Box::new(SaveWatch(self.progress.changes()))
    }
}

/// Reads the store off the async threads.
async fn read(
    progress: Arc<Progress>,
    user: UserKey,
    books: Vec<BookId>,
) -> Option<HashMap<BookId, Reading>> {
    let read = tokio::task::spawn_blocking(move || progress.positions(&user, &books)).await;
    let positions = read.ok()?.ok()?;
    let reading = positions
        .into_iter()
        .filter_map(|(book, position)| Some((book, position.reading()?)));
    Some(reading.collect())
}

#[derive(Debug)]
struct SaveWatch(Changes);

impl Watching<()> for SaveWatch {
    fn changed(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(self.0.changed())
    }
}
