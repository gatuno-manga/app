//! The profile and the uploads, over `account`.

use std::path::Path;
use std::sync::Arc;

use gatuno_account::{Account, ImageKind, Loaded, Origin, ProfileState, UploadError, Watch};

use crate::domain::{PortFuture, Profiles, Refreshed, Watcher, Watching};

/// The port over [`Account`].
#[derive(Debug, Clone)]
pub struct AccountProfiles {
    account: Arc<Account>,
}

impl AccountProfiles {
    /// The port over `account`.
    #[must_use]
    pub const fn new(account: Arc<Account>) -> Self {
        Self { account }
    }

    /// A failure is not told apart: `account` keeps what is shown in every case (`USER-O1`).
    async fn fetch(&self) -> Refreshed {
        let loaded = self.account.refresh().await;
        loaded.map_or(Refreshed::Kept, |loaded| refreshed_of(&loaded))
    }

    async fn send(&self, kind: ImageKind, path: &Path) -> Result<(), UploadError> {
        self.account.upload(kind, path).await.map(drop)
    }
}

const fn refreshed_of(loaded: &Loaded) -> Refreshed {
    match loaded.origin {
        Origin::Server => Refreshed::Current,
        Origin::Cache => Refreshed::Kept,
    }
}

impl Profiles for AccountProfiles {
    fn current(&self) -> ProfileState {
        self.account.profile().current()
    }

    fn watch(&self) -> Watcher<ProfileState> {
        Box::new(ProfileWatch {
            inner: self.account.profile(),
        })
    }

    fn refresh(&self) -> PortFuture<'_, Refreshed> {
        Box::pin(self.fetch())
    }

    fn upload<'port>(
        &'port self,
        kind: ImageKind,
        path: &'port Path,
    ) -> PortFuture<'port, Result<(), UploadError>> {
        Box::pin(self.send(kind, path))
    }
}

#[derive(Debug)]
struct ProfileWatch {
    inner: Watch<ProfileState>,
}

impl Watching<ProfileState> for ProfileWatch {
    fn current(&self) -> ProfileState {
        self.inner.current()
    }

    fn changed(&mut self) -> PortFuture<'_, Option<ProfileState>> {
        Box::pin(self.inner.changed())
    }
}
