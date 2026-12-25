//! The images whose last download got no answer, and when each may be asked for again (#865).

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use gatuno_core::RequestScope;
use gatuno_http::{Reachability, Watch};

use crate::flight::Route;

/// One download, noted before its request is sent.
#[derive(Debug, Clone)]
pub struct Attempt {
    /// The reachability from then on, so a reconnection that comes while the request still runs
    /// is not missed.
    pub reach: Watch<Reachability>,
    /// The session it ran in.
    pub scope: RequestScope,
}

/// Waits until the server answers again; `false` when the client is gone.
pub async fn reconnected(reach: &mut Watch<Reachability>) -> bool {
    let mut next = reach.changed().await;
    while next == Some(Reachability::Unreachable) {
        next = reach.changed().await;
    }
    next.is_some()
}

/// The attempts that got no answer, by image. An image leaves when it is answered, also with a
/// refusal, and those of another session leave with the next one noted.
#[derive(Debug, Default)]
pub struct Unanswered {
    attempts: Mutex<HashMap<Route, Attempt>>,
}

impl Unanswered {
    fn attempts(&self) -> MutexGuard<'_, HashMap<Route, Attempt>> {
        self.attempts.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The last attempt for `route`, when it got no answer.
    #[must_use]
    pub fn last(&self, route: &Route) -> Option<Attempt> {
        self.attempts().get(route).cloned()
    }

    /// Notes that `attempt` got no answer.
    pub fn missed(&self, route: Route, attempt: Attempt) {
        let mut attempts = self.attempts();
        attempts.retain(|_, other| other.scope.is_current(&attempt.scope));
        attempts.insert(route, attempt);
    }

    /// Notes that `route` was answered.
    pub fn answered(&self, route: &Route) {
        self.attempts().remove(route);
    }
}
