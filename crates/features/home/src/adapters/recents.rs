//! The recent books of the home over `progress`.

use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_progress::{Progress, ProgressError, UserKey};

use crate::domain::{PortFuture, Recents};

/// The port over [`Progress`].
#[derive(Debug, Clone)]
pub struct StoredRecents {
    progress: Arc<Progress>,
}

impl StoredRecents {
    /// The port over `progress`.
    #[must_use]
    pub const fn new(progress: Arc<Progress>) -> Self {
        Self { progress }
    }
}

impl Recents for StoredRecents {
    fn recent<'port>(
        &'port self,
        user: &'port UserKey,
    ) -> PortFuture<'port, Result<Vec<BookId>, ProgressError>> {
        Box::pin(read(Arc::clone(&self.progress), user.clone()))
    }
}

/// Reads the store off the async threads.
async fn read(progress: Arc<Progress>, user: UserKey) -> Result<Vec<BookId>, ProgressError> {
    let read = tokio::task::spawn_blocking(move || progress.recent_books(&user)).await;
    read.unwrap_or(Err(ProgressError))
}
