//! The server port over the reachability of `http`.

use std::future::pending;
use std::sync::Arc;

use gatuno_http::{Http, Reachability, Watch};

use crate::domain::{PortFuture, Returns, Server};

/// The reachability of the server of an [`Http`].
#[derive(Debug, Clone)]
pub struct HttpServer {
    http: Arc<Http>,
}

impl HttpServer {
    /// The port over `http`.
    #[must_use]
    pub const fn new(http: Arc<Http>) -> Self {
        Self { http }
    }
}

impl Server for HttpServer {
    fn returns(&self) -> Box<dyn Returns> {
        Box::new(Reached(self.http.reachability()))
    }
}

#[derive(Debug)]
struct Reached(Watch<Reachability>);

impl Returns for Reached {
    fn next(&mut self) -> PortFuture<'_, ()> {
        Box::pin(reachable(&mut self.0))
    }
}

async fn reachable(reach: &mut Watch<Reachability>) {
    let mut value = reach.changed().await;
    while value == Some(Reachability::Unreachable) {
        value = reach.changed().await;
    }
    if value.is_none() {
        pending::<()>().await;
    }
}
