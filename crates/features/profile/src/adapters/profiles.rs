//! The profile and the uploads, over `account`.

use std::path::Path;
use std::sync::Arc;

use gatuno_account::{
    Account, ImageKind, Loaded, Origin, ProfileState, RefreshError, UploadError, Watch,
};
use gatuno_core::ErrorCode;
use tokio::sync::Mutex;

use crate::domain::{PortFuture, Profiles, Refreshed, Watcher, Watching};

/// The port over [`Account`].
#[derive(Debug)]
pub struct AccountProfiles {
    account: Arc<Account>,
    /// Held by the upload that is sent; the others wait. The api loads the whole user, stores
    /// the file and saves the user back, so of two uploads at once the later save can undo the
    /// other, and its answer can name an image that is deleted already.
    turn: Mutex<()>,
}

impl AccountProfiles {
    /// The port over `account`.
    #[must_use]
    pub fn new(account: Arc<Account>) -> Self {
        Self {
            account,
            turn: Mutex::new(()),
        }
    }

    /// `account` keeps what is shown in every case (`USER-O1`).
    async fn fetch(&self) -> Refreshed {
        refreshed_of(&self.account.refresh().await)
    }

    async fn send(&self, kind: ImageKind, path: &Path) -> Result<(), UploadError> {
        let turn = self.turn.lock().await;
        let sent = self.account.upload(kind, path).await;
        drop(turn);
        sent.map(drop)
    }
}

const fn refreshed_of(loaded: &Result<Loaded, RefreshError>) -> Refreshed {
    match loaded {
        Ok(Loaded {
            origin: Origin::Cache,
            ..
        })
        | Err(RefreshError::Failed(ErrorCode::Offline)) => Refreshed::Offline,
        Ok(Loaded {
            origin: Origin::Limited,
            ..
        }) => Refreshed::Limited,
        Ok(_) | Err(_) => Refreshed::Settled,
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
