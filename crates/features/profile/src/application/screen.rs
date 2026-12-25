//! The object of the profile page.

use std::path::PathBuf;
use std::sync::Arc;

use gatuno_account::ImageKind;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::AbortHandle;

use crate::application::follow::{Watches, follow};
use crate::application::shared::{Ports, Shared, upload};
use crate::application::work::Work;
use crate::domain::{Admission, State};

/// One profile page. Dropping it closes it. Every call returns at once and touches memory only.
#[derive(Debug)]
pub struct Screen {
    shared: Arc<Shared>,
    runtime: Handle,
    follower: AbortHandle,
}

impl Screen {
    /// A screen that shows what is known and refreshes it on `runtime`.
    #[must_use]
    pub fn open(ports: &Ports, runtime: &Handle) -> Self {
        let shared = Arc::new(Shared::new(ports.clone()));
        let watches = Watches::of(&shared);
        let follower = runtime.spawn(follow(Arc::clone(&shared), watches));
        Self {
            shared,
            runtime: runtime.clone(),
            follower: follower.abort_handle(),
        }
    }

    /// The state now, joined at this call: right after a change of user it holds nothing of the
    /// one before.
    #[must_use]
    pub fn state(&self) -> State {
        self.shared.state()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<State> {
        self.shared.watch()
    }

    /// The upload command: sends the file at `path` as the new image `kind` (`USER-C7`,
    /// `USER-C12`). The state says how it goes.
    #[must_use]
    pub fn upload(&self, kind: ImageKind, path: PathBuf) -> Admission {
        upload(&self.shared, (kind, path), &self.runtime)
    }

    /// Closes the object: ends the refresh, the watches and the uploads, and makes every later
    /// upload be ignored. An upload that was already on its way may still reach the server; the
    /// next refresh of the profile shows it.
    pub fn close(&self) {
        self.follower.abort();
        self.shared.update(Work::close);
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.close();
    }
}
