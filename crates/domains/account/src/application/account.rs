//! The account object: the watched profile and the three calls that change it.

use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::{ErrorCode, RequestScope};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::AbortHandle;

use super::follow::follow;
use super::order::{Answer, Clock, Moment, Source};
use super::watch::Watch;
use crate::domain::{
    CacheError, Identity, ImageFiles, ImageKind, Loaded, Origin, Profile, ProfileRepository,
    ProfileState, ProfileSummary, RefreshError, Stored, Upload, UploadError, checked,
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
    /// What the watched value was last set for. Its lock is held from the moment the session's
    /// scope is read until the row and the value are set, so a result of an older session or
    /// request can never be set after a newer one, and the row and the value agree.
    settled: Mutex<Settled>,
    clock: Clock,
}

/// What the watched value was last set for.
#[derive(Debug, Default)]
struct Settled {
    /// The scope of the session.
    scope: Option<RequestScope>,
    /// The last answer of the server that was taken. It outlives its scope: every request of a
    /// later scope starts after it.
    newest: Option<Moment>,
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
    /// cannot be reached, the cached profile of that user is the answer. When a newer answer came
    /// while the request ran, such as the one of an upload, that is kept and is the answer.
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
        let source = Source::Upload;
        self.shared
            .commit(&scope, Answer { source, profile })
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
            settled: Mutex::default(),
            clock: Clock::default(),
        }
    }

    fn hold(&self) -> MutexGuard<'_, Settled> {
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
        drop(self.refresh(scope).await);
    }

    /// The one fetch every caller goes through, so the failure of each is noted here, once
    /// (`USER-O1`).
    async fn refresh(&self, scope: &RequestScope) -> Result<Loaded, RefreshError> {
        let refreshed = self.fetch(scope).await;
        failure_of(&refreshed)
            .into_iter()
            .for_each(note_failed_fetch);
        refreshed
    }

    async fn fetch(&self, scope: &RequestScope) -> Result<Loaded, RefreshError> {
        // Before the request is sent: the server can only read the profile later than this.
        let started = self.clock.now();
        let Loaded { profile, origin } = self.ports.profiles.refresh(scope).await?;
        let source = match origin {
            Origin::Server => Source::Fetch(started),
            Origin::Cache | Origin::Limited => Source::Cache,
        };
        self.commit(scope, Answer { source, profile })
            .map(|profile| Loaded { profile, origin })
            .ok_or(RefreshError::SignedOut)
    }

    /// The file at `path`, read and checked.
    async fn image(&self, kind: ImageKind, path: &Path) -> Result<Upload, UploadError> {
        let read = self.ports.files.read(path, kind.max_bytes()).await;
        checked(kind, read.map_err(|_| UploadError::Unknown)?)
    }

    /// Caches and shows a profile that came for `scope`, unless the session has moved on since:
    /// a result that arrives after a sign-out, or for another generation or user, is dropped.
    /// Answers the profile that shows: this one, or the newer one that overtook it.
    fn commit(&self, scope: &RequestScope, answer: Answer) -> Option<Profile> {
        commit(self, scope, answer)
    }

    /// The profile that shows, when it was set for `scope`.
    fn shown(&self, settled: &Settled, scope: &RequestScope) -> Option<Profile> {
        let state = self.state.borrow();
        let shown = state.profile().cloned();
        drop(state);
        shown.filter(|_| settled.scope.as_ref() == Some(scope))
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
    if settled.scope.as_ref() != Some(&scope) {
        forget_departed(shared, settled.scope.as_ref(), &scope);
        shared.publish(shared.cached_state(&scope));
        settled.scope = Some(scope.clone());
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

/// Caches an answer of the server; one from the cache is there already. A row that cannot be
/// written loses nothing but the row: the next fetch fills it.
fn store(shared: &Shared, scope: &RequestScope, answer: &Answer) -> Stored {
    if answer.source == Source::Cache {
        return Stored::Written;
    }
    let stored = shared.ports.profiles.store(scope, &answer.profile);
    stored.unwrap_or(Stored::Written)
}

fn commit(shared: &Shared, scope: &RequestScope, answer: Answer) -> Option<Profile> {
    let mut settled = shared.hold();
    let current = scope.is_current(&shared.ports.identity.scope())
        && scope.user_id() == Some(&answer.profile.user_id);
    if !current {
        return None;
    }
    let shown = shared.shown(&settled, scope);
    let source = answer.source;
    if source.is_overtaken(settled.newest, shown.as_ref()) {
        return shown;
    }
    if store(shared, scope, &answer) == Stored::Stale {
        return None;
    }
    settled.scope = Some(scope.clone());
    settled.newest = source.moment(&shared.clock, settled.newest);
    let profile = answer.profile;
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

/// Why the server did not give the profile. The cached one answers only when it cannot be reached.
const fn failure_of(refreshed: &Result<Loaded, RefreshError>) -> Option<RefreshError> {
    match refreshed {
        Ok(Loaded {
            origin: Origin::Server,
            ..
        }) => None,
        Ok(Loaded {
            origin: Origin::Cache,
            ..
        }) => Some(RefreshError::Failed(ErrorCode::Offline)),
        Ok(Loaded {
            origin: Origin::Limited,
            ..
        }) => Some(RefreshError::Failed(ErrorCode::TooManyRequests)),
        Err(error) => Some(*error),
    }
}

/// On its own, because the macro alone reaches the complexity limit of a function. The typed
/// error is all it says: nothing of the user, the address or the answer of the server.
fn note_failed_fetch(error: RefreshError) {
    tracing::debug!(?error, "the profile was not fetched");
}
