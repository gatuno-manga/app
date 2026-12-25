//! What wakes the join: a progress save, a download change, a change of the session.

use std::sync::Arc;

use gatuno_core::{BookId, ChapterId};
use gatuno_downloads::{Downloads, State, Watch};
use gatuno_progress::Progress;
use gatuno_session::{AuthState, Session};

use crate::domain::{Changes, PortFuture, Wake, Watcher};

/// The sources of change of the join.
#[derive(Debug, Clone)]
pub struct JoinChanges {
    progress: Arc<Progress>,
    downloads: Arc<Downloads>,
    session: Arc<Session>,
}

impl JoinChanges {
    /// The sources over the three objects.
    #[must_use]
    pub const fn new(
        progress: Arc<Progress>,
        downloads: Arc<Downloads>,
        session: Arc<Session>,
    ) -> Self {
        Self {
            progress,
            downloads,
            session,
        }
    }
}

impl Changes for JoinChanges {
    fn watch(&self, book: &BookId) -> Watcher {
        Box::new(Joined {
            progress: self.progress.changes(),
            downloads: self.downloads.watch_chapter_states(book),
            session: self.session.auth_state(),
        })
    }
}

#[derive(Debug)]
struct Joined {
    progress: gatuno_progress::Changes,
    downloads: Watch<Vec<(ChapterId, State)>>,
    session: gatuno_session::Watch<AuthState>,
}

impl Joined {
    async fn next(&mut self) -> Option<()> {
        // A source that is gone is skipped; none left ends the watch.
        tokio::select! {
            Some(()) = self.progress.changed() => Some(()),
            Some(_) = self.downloads.changed() => Some(()),
            Some(_) = self.session.changed() => Some(()),
            else => None,
        }
    }
}

impl Wake for Joined {
    fn changed(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(self.next())
    }
}
