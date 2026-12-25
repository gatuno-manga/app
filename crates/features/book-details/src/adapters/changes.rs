//! What wakes the join: a progress save, a download change, a change of the session, and the
//! server answering again.

use std::sync::Arc;

use gatuno_core::BookId;
use gatuno_downloads::{AutoDownload, Downloads};
use gatuno_http::{Http, Reachability};
use gatuno_progress::Progress;
use gatuno_session::{AuthState, Session};

use crate::domain::{Cause, Changes, PortFuture, Wake, Watcher};

/// The sources of change of the join.
#[derive(Debug, Clone)]
pub struct JoinChanges {
    /// The progress saves.
    pub progress: Arc<Progress>,
    /// The download changes.
    pub downloads: Arc<Downloads>,
    /// The changes of the automatic download of the book.
    pub automatic: Arc<AutoDownload>,
    /// The changes of the session.
    pub session: Arc<Session>,
    /// The client, which says whether the server answers.
    pub http: Arc<Http>,
}

impl Changes for JoinChanges {
    fn watch(&self, _book: &BookId) -> Watcher {
        // The join reads the stores by itself, so it is woken by every write and not by a value
        // that differs from the last one told: a download that is queued and deleted at once
        // would leave the row as queued.
        Box::new(Joined {
            progress: self.progress.changes(),
            downloads: self.downloads.changes(),
            automatic: self.automatic.changes(),
            session: self.session.auth_state(),
            reach: self.http.reachability(),
        })
    }
}

#[derive(Debug)]
struct Joined {
    progress: gatuno_progress::Changes,
    downloads: gatuno_downloads::Changes,
    automatic: gatuno_downloads::Changes,
    session: gatuno_session::Watch<AuthState>,
    reach: gatuno_http::Watch<Reachability>,
}

impl Joined {
    async fn next(&mut self) -> Option<Cause> {
        // A source that is gone is skipped; none left ends the watch.
        tokio::select! {
            Some(()) = self.progress.changed() => Some(Cause::Changed),
            Some(()) = self.downloads.changed() => Some(Cause::Changed),
            Some(()) = self.automatic.changed() => Some(Cause::Changed),
            Some(_) = self.session.changed() => Some(Cause::Changed),
            Some(reach) = self.reach.changed() => Some(cause_of(reach)),
            else => None,
        }
    }
}

const fn cause_of(reach: Reachability) -> Cause {
    match reach {
        Reachability::Reachable => Cause::Reconnected,
        Reachability::Unreachable => Cause::Changed,
    }
}

impl Wake for Joined {
    fn changed(&mut self) -> PortFuture<'_, Option<Cause>> {
        Box::pin(self.next())
    }
}
