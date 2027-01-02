//! What changes the page: every write of a record, the user, and the server coming or going.

use std::sync::Arc;

use gatuno_downloads::Downloads;
use gatuno_http::{Http, Reachability};
use gatuno_session::{AuthState, Session};

use crate::domain::{Cause, Changes, PortFuture, Wake, Watcher};

/// The sources of change.
#[derive(Debug, Clone)]
pub struct ShelfChanges {
    /// The records.
    pub downloads: Arc<Downloads>,
    /// The session.
    pub session: Arc<Session>,
    /// The client, which says whether the server answers.
    pub http: Arc<Http>,
}

impl Changes for ShelfChanges {
    fn watch(&self) -> Watcher {
        Box::new(Sources {
            downloads: self.downloads.changes(),
            session: self.session.auth_state(),
            reach: self.http.reachability(),
        })
    }
}

#[derive(Debug)]
struct Sources {
    downloads: gatuno_downloads::Changes,
    session: gatuno_session::Watch<AuthState>,
    reach: gatuno_http::Watch<Reachability>,
}

impl Sources {
    async fn next(&mut self) -> Option<Cause> {
        // A source that is gone is skipped; none left ends the watch.
        tokio::select! {
            Some(()) = self.downloads.changed() => Some(Cause::Records),
            Some(_) = self.session.changed() => Some(Cause::Surroundings),
            Some(_) = self.reach.changed() => Some(Cause::Surroundings),
            else => None,
        }
    }
}

impl Wake for Sources {
    fn changed(&mut self) -> PortFuture<'_, Option<Cause>> {
        Box::pin(self.next())
    }
}
