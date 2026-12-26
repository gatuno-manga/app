//! The reachability port over `http`.

use std::sync::Arc;

use gatuno_core::ServerPresence;
use gatuno_http::{Http, Reachability, Watch};

use crate::domain::{PortFuture, Reach, ServerReach, Watcher, Watching};

/// The reachability of the server of an [`Http`].
#[derive(Debug, Clone)]
pub struct HttpReach {
    http: Arc<Http>,
}

impl HttpReach {
    /// The port over `http`.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self { http }
    }
}

impl ServerReach for HttpReach {
    fn current(&self) -> Reach {
        reach_of(self.http.reachability().current())
    }

    fn watch(&self) -> Watcher<Reach> {
        Box::new(ReachWatch {
            inner: self.http.reachability(),
        })
    }

    fn settled(&self) -> PortFuture<'_, Reach> {
        Box::pin(checked(&self.http))
    }
}

async fn checked(http: &Http) -> Reach {
    if http.confirm_away().await {
        Reach::Unreachable
    } else {
        Reach::Reachable
    }
}

const fn reach_of(reachability: Reachability) -> Reach {
    match reachability {
        Reachability::Reachable => Reach::Reachable,
        Reachability::Unreachable => Reach::Unreachable,
    }
}

#[derive(Debug)]
struct ReachWatch {
    inner: Watch<Reachability>,
}

impl ReachWatch {
    async fn next(&mut self) -> Option<Reach> {
        self.inner.changed().await.map(reach_of)
    }
}

impl Watching<Reach> for ReachWatch {
    fn changed(&mut self) -> PortFuture<'_, Option<Reach>> {
        Box::pin(self.next())
    }
}
