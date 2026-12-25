//! One download per image, shared by everyone who asks while it runs.

use std::collections::HashMap;
use std::future::Future;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use futures_util::FutureExt;
use futures_util::future::{BoxFuture, Shared, WeakShared};

use gatuno_core::RequestScope;

use crate::ImageError;

type Answer = Result<PathBuf, ImageError>;
type Flight = Shared<BoxFuture<'static, Answer>>;
/// What one download is for.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Route {
    /// An image of the cover store: its key and the source asked for, because a new source
    /// is a new image.
    Image {
        /// The key of the image.
        key: String,
        /// The source asked for.
        source: String,
    },
    /// A page of the page cache: its key alone, because a page is one file whatever source
    /// it is asked by.
    Page {
        /// The key of the page.
        key: String,
    },
}

/// A download and the session it runs in. Requests with the same one share the download; those of
/// another session start their own, because the first ends with nothing when its session does.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Asked {
    /// What it is for.
    pub route: Route,
    /// The session.
    pub scope: RequestScope,
}

type Weak = WeakShared<BoxFuture<'static, Answer>>;
type Running = HashMap<Asked, Weak>;

/// The downloads in progress. It holds no flight alive: each caller holds one handle, and the
/// download is dropped with the last of them.
#[derive(Debug, Default)]
pub struct Flights {
    running: Mutex<Running>,
}

impl Flights {
    fn running(&self) -> MutexGuard<'_, Running> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for the running flight of `asked`, or starts `download` when there is none.
    pub async fn join<F>(self: &Arc<Self>, asked: Asked, download: F) -> Answer
    where
        F: Future<Output = Answer> + Send + 'static,
    {
        self.handle(asked, download).await
    }

    fn handle<F>(self: &Arc<Self>, asked: Asked, download: F) -> Flight
    where
        F: Future<Output = Answer> + Send + 'static,
    {
        let mut running = self.running();
        running.retain(alive);
        let found = running.get(&asked).and_then(Weak::upgrade);
        let flight = found.unwrap_or_else(|| self.start(asked.clone(), download));
        running.extend(flight.downgrade().map(|weak| (asked, weak)));
        flight
    }

    fn start<F>(self: &Arc<Self>, asked: Asked, download: F) -> Flight
    where
        F: Future<Output = Answer> + Send + 'static,
    {
        landing(Arc::clone(self), asked, download).boxed().shared()
    }
}

fn alive(_: &Asked, flight: &mut Weak) -> bool {
    flight.upgrade().is_some()
}

/// The download, taken off the list when it ends, so a later request starts again.
async fn landing(
    flights: Arc<Flights>,
    asked: Asked,
    download: impl Future<Output = Answer>,
) -> Answer {
    let answer = download.await;
    flights.running().remove(&asked);
    answer
}
