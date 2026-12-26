//! The object of the settings hub and of its pages.

use std::future::Future;
use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::AbortHandle;

use crate::application::sources::Sources;
use crate::application::writer::Writer;
use crate::domain::{Change, Changes, State, WriteError};

/// The sources and the state last joined from them.
#[derive(Debug)]
struct Shared {
    sources: Sources,
    state: watch::Sender<State>,
}

impl Shared {
    /// Joins the state again from what is true now. The join runs under the lock of the state,
    /// so an older one never replaces a newer one, and an equal one wakes no watcher.
    fn publish(&self) {
        self.state
            .send_if_modified(|current| replace(current, self.sources.state()));
    }
}

fn replace(current: &mut State, next: State) -> bool {
    let changed = *current != next;
    *current = next;
    changed
}

/// Runs until the source is gone or the screen closes.
async fn follow(shared: Arc<Shared>, mut changes: Box<dyn Changes>) {
    while changes.next().await.is_some() {
        shared.publish();
    }
}

/// One settings page. Dropping it closes it. Every call returns at once and touches memory only.
#[derive(Debug)]
pub struct Screen {
    shared: Arc<Shared>,
    writer: Writer,
    followers: Vec<AbortHandle>,
}

impl Screen {
    /// A screen that follows `sources` on `runtime`.
    #[must_use]
    pub fn open(sources: &Sources, writer: &Writer, runtime: &Handle) -> Self {
        // Made before the first read, so no change between the two is missed.
        let changes = sources.changes();
        let shared = Arc::new(Shared {
            state: watch::Sender::new(sources.state()),
            sources: sources.clone(),
        });
        let start = |source| runtime.spawn(follow(Arc::clone(&shared), source));
        let followers = changes.map(|source| start(source).abort_handle()).into();
        Self {
            shared,
            writer: writer.clone(),
            followers,
        }
    }

    /// The state now, joined at this call: right after a change of user it holds nothing of the
    /// one before.
    #[must_use]
    pub fn state(&self) -> State {
        self.shared.publish();
        self.shared.state.borrow().clone()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<State> {
        self.shared.publish();
        self.shared.state.subscribe()
    }

    /// Puts `change` in the queue of writes, at this call and not when the answer is awaited,
    /// and answers how its write ended. The write happens whether the answer is awaited or not,
    /// also when the screen closes meanwhile: the value is the app's, not the screen's.
    ///
    /// # Errors
    ///
    /// [`WriteError`], from the future. The previous value stays.
    pub fn write(
        &self,
        change: Change,
    ) -> impl Future<Output = Result<(), WriteError>> + Send + use<> {
        self.writer.write(change)
    }

    /// Closes the object: the state follows nothing any more.
    pub fn close(&self) {
        self.followers.iter().for_each(AbortHandle::abort);
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.close();
    }
}
