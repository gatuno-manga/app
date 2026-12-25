//! The reachability of the server, over `http`.

use std::sync::Arc;

use gatuno_http::{Http, Reachability, Watch};

use crate::domain::{PortFuture, Reach, ServerReach, Watcher, Watching};

/// The port over the reachability of the client.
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
    fn watch(&self) -> Watcher<Reach> {
        Box::new(ReachWatch {
            inner: self.http.reachability(),
        })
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
    fn current(&self) -> Reach {
        reach_of(self.inner.current())
    }

    fn changed(&mut self) -> PortFuture<'_, Option<Reach>> {
        Box::pin(self.next())
    }
}
