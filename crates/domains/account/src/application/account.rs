//! The account object: the watched profile and the three calls that change it.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::RequestScope;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::AbortHandle;

use super::follow::follow;
use super::watch::Watch;
use crate::domain::{
    CacheError, Identity, ImageFiles, ImageKind, Loaded, Profile, ProfileRepository, ProfileState,
    ProfileSummary, RefreshError, Upload, UploadError, checked,
};

/// The ports the account object works through.
#[derive(Debug, Clone)]
pub struct Ports {
    /// Who is signed in.
    pub identity: Arc<dyn Identity>,
    /// The profile on the server and in the cache.
    pub profiles: Arc<dyn ProfileRepository>,
    /// The files handed over for an upload.
    pub files: Arc<dyn ImageFiles>,
}

/// What the account object and its task share.
#[derive(Debug)]
pub(super) struct Shared {
    ports: Ports,
    state: watch::Sender<ProfileState>,
    summary: watch::Sender<ProfileSummary>,
    /// The scope the watched value was last set for. Its lock is held from the moment the
    /// session's scope is read until the value is set, so a result of an older session can
    /// never be set after the value of a newer one.
    settled: Mutex<Option<RequestScope>>,
}

/// The account domain object, built once by `gatuno-ffi` in tier order.
///
/// It watches the auth state itself: the watched profile is the guest until a user signs in,
/// then the cached profile of that user, then each refresh or upload (`USER-C6`).
#[derive(Debug)]
pub struct Account {
    shared: Arc<Shared>,
    follower: AbortHandle,
}

impl Account {
    /// Sets the watched value from the session as it is now and starts following the auth
    /// state on `runtime`. A user who is signed in already gets their one fetch.
    #[must_use]
    pub fn start(ports: Ports, runtime: &Handle) -> Self {
        // Subscribed before the first read, so no change between the two is missed.
        let changes = ports.identity.changes();
        let shared = Arc::new(Shared::new(ports));
        let signed_in = shared.settle();
        let task = follow(Arc::clone(&shared), changes, signed_in);
        Self {
            shared,
            follower: runtime.spawn(task).abort_handle(),
        }
    }

    /// The profile: the guest, or the signed-in user with the last profile known of them. A
    /// late subscriber sees the current value.
    #[must_use]
    pub fn profile(&self) -> Watch<ProfileState> {
        Watch::new(self.shared.state.subscribe())
    }

    /// The summary of [`Account::profile`] that a top bar shows. It changes only when the
    /// summary itself does.
    #[must_use]
    pub fn summary(&self) -> Watch<ProfileSummary> {
        Watch::new(self.shared.summary.subscribe())
    }

    /// Fetches the profile of the signed-in user, caches it and shows it. When the server
    /// cannot be reached, the cached profile of that user is the answer.
    ///
    /// # Errors
    /// [`RefreshError`]. The watched profile and the cache stay as they were.
    pub async fn refresh(&self) -> Result<Loaded, RefreshError> {
        let scope = self.shared.signed_in().ok_or(RefreshError::SignedOut)?;
        self.shared.refresh(&scope).await
    }

    /// Uploads the file at `path` as the avatar or the banner of the signed-in user, then
    /// caches and shows the profile the server answers with (`USER-C9`, `USER-C10`). The type
    /// is read from the first bytes of the file and the size is checked before anything is
    /// sent (`USER-G2`).
    ///
    /// # Errors
    /// [`UploadError`]. The watched profile and the cache stay as they were.
    pub async fn upload(&self, kind: ImageKind, path: &Path) -> Result<Profile, UploadError> {
        let scope = self.shared.signed_in().ok_or(UploadError::SignedOut)?;
        let image = self.shared.image(kind, path).await?;
        let profile = self.shared.ports.profiles.upload(&scope, image).await?;
        self.shared
            .commit(&scope, profile)
            .ok_or(UploadError::SignedOut)
    }

    /// Removes the cached profile, for the sign-out sequence (`USER-C4`). The watched value
    /// then holds no profile: the guest, or the user still signed in with none.
    ///
    /// # Errors
    /// [`CacheError`] when the cached profile may remain. The watched value holds no profile
    /// all the same.
    pub fn clear(&self) -> Result<(), CacheError> {
        self.shared.clear()
    }
}

/// Stops the task, so the watched values end once the object is gone.
impl Drop for Account {
    fn drop(&mut self) {
        self.follower.abort();
    }
}

impl Shared {
    fn new(ports: Ports) -> Self {
        Self {
            ports,
            state: watch::Sender::new(ProfileState::Guest),
            summary: watch::Sender::new(ProfileSummary::Guest),
            settled: Mutex::new(None),
        }
    }

    fn hold(&self) -> MutexGuard<'_, Option<RequestScope>> {
        self.settled.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The scope of the session now, when a user is signed in.
    fn signed_in(&self) -> Option<RequestScope> {
        Some(self.ports.identity.scope()).filter(|scope| scope.user_id().is_some())
    }

    /// Sets the watched value for the session as it is now: the guest, or the user with their
    /// cached profile. A session the value is already set for is left alone, so a profile that
    /// was shown is never replaced by an older cached one. Answers the scope to fetch for,
    /// when a user is signed in.
    pub(super) fn settle(&self) -> Option<RequestScope> {
        settle(self)
    }

    fn cached_state(&self, scope: &RequestScope) -> ProfileState {
        let user = scope.user_id();
        let cached = user.and_then(|user| self.ports.profiles.cached(user).unwrap_or(None));
        ProfileState::of(user.cloned(), cached)
    }

    /// The fetch of a sign-in. A failure keeps what is shown (`USER-C5`).
    pub(super) async fn fetch_quietly(&self, scope: &RequestScope) {
        let fetched = self.refresh(scope).await;
        fetched.map_or_else(note_failed_fetch, drop);
    }

    async fn refresh(&self, scope: &RequestScope) -> Result<Loaded, RefreshError> {
        let loaded = self.ports.profiles.refresh(scope).await?;
        let origin = loaded.origin;
        self.commit(scope, loaded.profile)
            .map(|profile| Loaded { profile, origin })
            .ok_or(RefreshError::SignedOut)
    }

    /// The file at `path`, read and checked.
    async fn image(&self, kind: ImageKind, path: &Path) -> Result<Upload, UploadError> {
        let read = self.ports.files.read(path, kind.max_bytes()).await;
        checked(kind, read.map_err(|_| UploadError::Unknown)?)
    }

    /// Shows a profile that came for `scope`, unless the session has moved on since: a result
    /// that arrives after a sign-out, or for another generation or user, is dropped.
    fn commit(&self, scope: &RequestScope, profile: Profile) -> Option<Profile> {
        commit(self, scope, profile)
    }

    fn clear(&self) -> Result<(), CacheError> {
        let settled = self.hold();
        let cleared = self.ports.profiles.clear();
        let user = self.ports.identity.scope().user_id().cloned();
        self.publish(ProfileState::of(user, None));
        drop(settled);
        cleared
    }

    fn publish(&self, state: ProfileState) {
        let summary = state.summary();
        self.summary
            .send_if_modified(|current| replace(current, summary));
        self.state
            .send_if_modified(|current| replace(current, state));
    }
}

fn settle(shared: &Shared) -> Option<RequestScope> {
    let mut settled = shared.hold();
    let scope = shared.ports.identity.scope();
    if settled.as_ref() != Some(&scope) {
        forget_departed(shared, settled.as_ref(), &scope);
        shared.publish(shared.cached_state(&scope));
        *settled = Some(scope.clone());
    }
    drop(settled);
    Some(scope).filter(|scope| scope.user_id().is_some())
}

/// A user who signed out, or was replaced by another, leaves no profile row behind. The store
/// is locked for the check of every write, so a write of the old session is either before this
/// delete or dropped as stale.
fn forget_departed(shared: &Shared, before: Option<&RequestScope>, now: &RequestScope) {
    let Some(user) = before.and_then(RequestScope::user_id) else {
        return;
    };
    if now.user_id() != Some(user) {
        shared
            .ports
            .profiles
            .forget(user)
            .unwrap_or_else(|error| tracing::warn!(?error, "the profile of a departed user stays"));
    }
}

fn commit(shared: &Shared, scope: &RequestScope, profile: Profile) -> Option<Profile> {
    let mut settled = shared.hold();
    let current = scope.is_current(&shared.ports.identity.scope())
        && scope.user_id() == Some(&profile.user_id);
    if !current {
        return None;
    }
    *settled = Some(scope.clone());
    shared.publish(ProfileState::of(
        Some(profile.user_id.clone()),
        Some(profile.clone()),
    ));
    drop(settled);
    Some(profile)
}

/// Sets `current` and says whether that changed it, so an equal value wakes no watcher.
fn replace<T: PartialEq>(current: &mut T, next: T) -> bool {
    let changed = *current != next;
    *current = next;
    changed
}

/// On its own, because the macro alone reaches the complexity limit of a function.
fn note_failed_fetch(error: RefreshError) {
    tracing::debug!(?error, "the profile was not fetched after the sign-in");
}
