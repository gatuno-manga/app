//! The session object: tokens and cookies in memory and in the secret store, the auth state, the
//! generation and the saved-sign-in count.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::{Generation, RequestScope, ServerOrigin};
use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::refresh::{Clock, Flights, RefreshError, RefreshOutcome, RefreshPort};
use crate::schedule::Events;
use crate::secret_store::{Owner, Secret, SecretId, SecretName, SecretStore, SecretStoreError};
use crate::stored::{Cookies, Credentials};
use crate::token::{AuthState, Token};
use crate::watch::Watch;

/// Why a session call failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SessionError {
    /// The secret store refused or could not answer. `Transient` may pass; `Invalidated` ended
    /// the session (signed out, persisted copy cleared).
    #[error("secret store failed: {0}")]
    Store(#[from] SecretStoreError),
    /// A value could not be turned into bytes for the store. Nothing was written.
    #[error("session value could not be encoded")]
    Encoding,
}

/// Why [`Session::store_sign_in_for`] did not store the tokens of a sign-in for good.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SignInError {
    /// A sign-out or a sign-in as another user came since the scope was read. Nothing changed.
    #[error("the sign-in belongs to an older session")]
    Superseded,
    /// The access token names no user. Nothing changed.
    #[error("the access token names no user")]
    NoIdentity,
    /// The store failed, as in [`Session::store_sign_in`].
    #[error(transparent)]
    Session(#[from] SessionError),
}

/// The generation and the tokens a refresh starts from.
#[derive(Debug)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and this type is not exported"
)]
pub(crate) struct RefreshStart {
    generation: Generation,
    held: Credentials,
}

impl RefreshStart {
    pub(crate) const fn held(&self) -> &Credentials {
        &self.held
    }
}

/// What [`Session::detach`] took out.
#[derive(Debug)]
pub struct Detached {
    credentials: Option<Credentials>,
    cleared: Result<(), SessionError>,
}

impl Detached {
    /// The tokens the session held, for the logout call. `None` when it held none.
    #[must_use]
    pub const fn credentials(&self) -> Option<&Credentials> {
        self.credentials.as_ref()
    }

    /// Whether the persisted copy is gone. On an error the caller tries once more.
    ///
    /// # Errors
    /// [`SessionError::Store`] when an entry may remain.
    pub const fn cleared(&self) -> Result<(), SessionError> {
        self.cleared
    }
}

/// Whether the value in a slot is written to the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pending {
    Written,
    Unwritten,
}

/// One persisted entry: the value in memory, and whether the store holds it.
#[derive(Debug)]
struct Slot<T> {
    value: Option<T>,
    pending: Pending,
    address: SecretId,
    encode: fn(&T) -> Option<Secret>,
}

impl<T> Slot<T> {
    const fn new(address: SecretId, value: Option<T>, encode: fn(&T) -> Option<Secret>) -> Self {
        Self {
            value,
            pending: Pending::Written,
            address,
            encode,
        }
    }

    fn set(&mut self, value: T) {
        self.value = Some(value);
        self.pending = Pending::Unwritten;
    }

    const fn take(&mut self) -> Option<T> {
        self.pending = Pending::Written;
        self.value.take()
    }

    /// Writes the value when the store does not hold it yet.
    fn flush(&mut self, store: &dyn SecretStore) -> Result<(), SecretStoreError> {
        match (self.pending, self.value.as_ref().and_then(self.encode)) {
            (Pending::Written, _) => Ok(()),
            (Pending::Unwritten, None) => Err(SecretStoreError::Transient),
            (Pending::Unwritten, Some(bytes)) => self.write(store, &bytes),
        }
    }

    fn write(&mut self, store: &dyn SecretStore, bytes: &Secret) -> Result<(), SecretStoreError> {
        store.write(&self.address, bytes)?;
        self.pending = Pending::Written;
        Ok(())
    }
}

/// Whether the held tokens may still be refreshed by the session on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Usable,
    Refused,
}

#[derive(Debug)]
struct Inner {
    tokens: Slot<Credentials>,
    cookies: Slot<Cookies>,
    generation: Generation,
    standing: Standing,
}

fn entry_id(name: &str) -> Result<SecretId, SessionError> {
    let name = SecretName::new(name).map_err(|_| SessionError::Encoding)?;
    Ok(SecretId::new(Owner::Session, name))
}

/// The refresh port and the clock `build` takes.
#[derive(Debug)]
pub struct SessionWiring {
    /// The refresh request.
    pub port: Arc<dyn RefreshPort>,
    /// The wall clock the expiry of a token is compared with.
    pub clock: Arc<dyn Clock>,
}

/// What the session and its schedule task share.
#[derive(Debug)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and this type is not exported"
)]
pub(crate) struct State {
    store: Arc<dyn SecretStore>,
    pub(super) port: Arc<dyn RefreshPort>,
    pub(super) clock: Arc<dyn Clock>,
    pub(super) flights: Flights,
    inner: Mutex<Inner>,
    auth: watch::Sender<AuthState>,
    saved: watch::Sender<u64>,
    ended: watch::Sender<u64>,
    pub(super) events: watch::Sender<Events>,
}

/// The session capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Session {
    state: Arc<State>,
}

impl Session {
    /// Restores the session from the secret store and starts the scheduled refresh on
    /// `runtime`, which must have its time driver enabled. The task ends when the session is
    /// dropped.
    ///
    /// An invalidated key ends the session cleanly: the owner is cleared and the state is signed
    /// out. Stored bytes that cannot be read count as no session.
    ///
    /// # Errors
    /// [`SessionError::Store`] with `Transient` when the store could not answer. Nothing is
    /// cleared and the user is not signed out; the caller reports an init error with Retry.
    pub fn build(
        store: Arc<dyn SecretStore>,
        wiring: SessionWiring,
        runtime: &Handle,
    ) -> Result<Self, SessionError> {
        let session = Self::restored(store, wiring)?;
        session.start_schedule(runtime);
        Ok(session)
    }

    /// The session without its schedule.
    pub(super) fn restored(
        store: Arc<dyn SecretStore>,
        wiring: SessionWiring,
    ) -> Result<Self, SessionError> {
        let (tokens_id, cookies_id) = (entry_id("tokens")?, entry_id("cookies")?);
        let (tokens, cookies) = restore(store.as_ref(), &tokens_id, &cookies_id)?;
        let auth = state_of(tokens.as_ref());
        let inner = Inner {
            tokens: Slot::new(tokens_id, tokens, Credentials::encode),
            cookies: Slot::new(cookies_id, cookies, Cookies::encode),
            generation: Generation::new(0),
            standing: Standing::Usable,
        };
        Ok(Self::over(Arc::new(State {
            store,
            port: wiring.port,
            clock: wiring.clock,
            flights: Flights::default(),
            ended: watch::Sender::new(0),
            auth: watch::Sender::new(auth),
            saved: watch::Sender::new(0),
            events: watch::Sender::new(Events::default()),
            inner: Mutex::new(inner),
        })))
    }

    pub(super) const fn over(state: Arc<State>) -> Self {
        Self { state }
    }

    pub(super) const fn state(&self) -> &Arc<State> {
        &self.state
    }

    /// Seconds until the access token expires, zero once it has. `None` when there is no token
    /// to refresh: signed out, refused, or no expiry claim.
    pub(super) fn seconds_left(&self) -> Option<u64> {
        let usable = self.lock().standing == Standing::Usable;
        let expires_at = self.access_expires_at().filter(|_| usable)?;
        Some(expires_at.saturating_sub(self.state.clock.now_secs()))
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.state
            .inner
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// The auth state. A late subscriber sees the current value.
    #[must_use]
    pub fn auth_state(&self) -> Watch<AuthState> {
        Watch::new(self.state.auth.subscribe())
    }

    /// How many sign-ins have had their tokens saved. It rises only after the secret store
    /// accepted the write.
    #[must_use]
    pub fn saved_sign_ins(&self) -> Watch<u64> {
        Watch::new(self.state.saved.subscribe())
    }

    /// How many times a refresh was refused. The app tier watches it and runs the sign-out flow;
    /// this crate does not.
    #[must_use]
    pub fn session_ended(&self) -> Watch<u64> {
        Watch::new(self.state.ended.subscribe())
    }

    /// The generation and the user id, read when a request starts.
    #[must_use]
    pub fn scope(&self) -> RequestScope {
        self.scope_of(&self.lock())
    }

    fn scope_of(&self, inner: &Inner) -> RequestScope {
        RequestScope::new(
            inner.generation,
            self.state.auth.borrow().user_id().cloned(),
        )
    }

    /// The tokens, only for the origin that issued them.
    #[must_use]
    pub fn credentials_for(&self, origin: &ServerOrigin) -> Option<Credentials> {
        let inner = self.lock();
        let held = inner.tokens.value.clone();
        drop(inner);
        held.filter(|held| held.origin() == origin)
    }

    /// The access token, only for the origin that issued it.
    #[must_use]
    pub fn access_token_for(&self, origin: &ServerOrigin) -> Option<Token> {
        self.credentials_for(origin)
            .map(|held| held.access().clone())
    }

    /// The refresh token, only for the origin that issued it.
    #[must_use]
    pub fn refresh_token_for(&self, origin: &ServerOrigin) -> Option<Token> {
        self.credentials_for(origin)
            .map(|held| held.refresh().clone())
    }

    /// When the access token expires, in seconds since the Unix epoch, if it says.
    #[must_use]
    pub fn access_expires_at(&self) -> Option<u64> {
        let inner = self.lock();
        let held = inner.tokens.value.clone();
        drop(inner);
        held?.access().claims()?.1
    }

    /// The cookie jar, only for the origin that set it.
    #[must_use]
    pub fn cookies_for(&self, origin: &ServerOrigin) -> Option<Secret> {
        let inner = self.lock();
        let held = inner.cookies.value.clone();
        drop(inner);
        held.filter(|held| held.origin() == origin)
            .map(|held| held.jar().clone())
    }

    /// Stores the tokens of a sign-in. The saved count rises only when the store accepted the
    /// write.
    ///
    /// # Errors
    /// [`SessionError`] when the write was refused. The tokens stay in memory and the next
    /// store call writes them again. An invalidation ends the session instead.
    pub fn store_sign_in(&self, credentials: Credentials) -> Result<(), SessionError> {
        let mut inner = self.lock();
        self.sign_in(&mut inner, credentials)
            .map_err(SessionError::from)
    }

    /// Stores and counts under the caller's lock, so the count never lags the tokens.
    fn sign_in(&self, inner: &mut Inner, credentials: Credentials) -> Result<(), SecretStoreError> {
        self.rotate(inner, credentials)?;
        self.count_saved();
        Ok(())
    }

    /// [`Session::store_sign_in`] for tokens that were asked for under `scope`: they are stored
    /// only when no sign-out came since and the user, or the lack of one, is still the same. The
    /// check and the write happen under one lock. It can wait for the secret store, so it is not
    /// for the main thread.
    ///
    /// Another sign-in of the same user does not change the scope: the later call replaces its
    /// tokens. A caller that must order two of those does it itself.
    ///
    /// # Errors
    /// [`SignInError`]. With `Superseded` and `NoIdentity` nothing changed; `Session` is as in
    /// [`Session::store_sign_in`].
    pub fn store_sign_in_for(
        &self,
        scope: &RequestScope,
        credentials: Credentials,
    ) -> Result<(), SignInError> {
        credentials
            .access()
            .claims()
            .ok_or(SignInError::NoIdentity)?;
        let mut inner = self.lock();
        let current = self.ensure_current(&inner, scope);
        let stored = current.map(|()| self.sign_in(&mut inner, credentials));
        drop(inner);
        Ok(stored?.map_err(SessionError::from)?)
    }

    fn ensure_current(&self, inner: &Inner, scope: &RequestScope) -> Result<(), SignInError> {
        scope
            .is_current(&self.scope_of(inner))
            .then_some(())
            .ok_or(SignInError::Superseded)
    }

    fn count_saved(&self) {
        self.state
            .saved
            .send_modify(|count| *count = count.saturating_add(1));
    }

    /// Stores rotated tokens. It does not count as a sign-in.
    ///
    /// # Errors
    /// As [`Session::store_sign_in`].
    pub fn store_rotated(&self, credentials: Credentials) -> Result<(), SessionError> {
        let mut inner = self.lock();
        self.rotate(&mut inner, credentials)
            .map_err(SessionError::from)
    }

    fn rotate(&self, inner: &mut Inner, credentials: Credentials) -> Result<(), SecretStoreError> {
        inner.tokens.set(credentials);
        inner.standing = Standing::Usable;
        self.publish(inner);
        let tokens = self.flush_tokens(inner);
        // A cookie write that fails stays pending and is logged; it is not this call's result.
        self.flush_cookies(inner).ok();
        tokens
    }

    /// The generation and the tokens a refresh starts from. `None` when there is no session.
    pub(super) fn refresh_start(&self) -> Option<RefreshStart> {
        let inner = self.lock();
        let held = inner.tokens.value.clone();
        let generation = inner.generation;
        drop(inner);
        held.map(|held| RefreshStart { generation, held })
    }

    /// Applies the answer of the port to the tokens it was asked for. The check and the write
    /// happen under one lock.
    ///
    /// After a sign-out the answer is dropped with `SignedOut`. When a sign-in replaced the
    /// tokens meanwhile it is dropped too, a refusal included, and the result is `Ok`: the
    /// tokens the refresh was for are gone and the session holds newer ones.
    pub(super) fn refresh_finish(
        &self,
        start: &RefreshStart,
        outcome: RefreshOutcome,
    ) -> Result<(), RefreshError> {
        let verdict = verdict(start, outcome);
        let mut inner = self.lock();
        let current = (inner.generation == start.generation)
            .then_some(())
            .ok_or(RefreshError::SignedOut);
        let replaced = inner.tokens.value.as_ref() != Some(&start.held);
        let verdict = (!replaced).then_some(verdict);
        let result = current.and_then(|()| self.apply(&mut inner, verdict));
        drop(inner);
        result
    }

    fn apply(
        &self,
        inner: &mut Inner,
        verdict: Option<Result<Credentials, RefreshError>>,
    ) -> Result<(), RefreshError> {
        match verdict {
            None => Ok(()),
            Some(Ok(renewed)) => Ok(self.rotate(inner, renewed)?),
            Some(Err(RefreshError::SessionEnded)) => self.report_ended(inner),
            Some(Err(error)) => Err(error),
        }
    }

    fn report_ended(&self, inner: &mut Inner) -> Result<(), RefreshError> {
        inner.standing = Standing::Refused;
        tracing::warn!("refresh refused; session ended");
        self.state
            .ended
            .send_modify(|count| *count = count.saturating_add(1));
        Err(RefreshError::SessionEnded)
    }

    /// Stores the cookie jar the origin set.
    ///
    /// # Errors
    /// As [`Session::store_sign_in`].
    pub fn store_cookies(&self, cookies: Cookies) -> Result<(), SessionError> {
        let mut inner = self.lock();
        inner.cookies.set(cookies);
        let cookies = self.flush_cookies(&mut inner);
        self.flush_tokens(&mut inner).ok();
        drop(inner);
        cookies.map_err(SessionError::from)
    }

    /// The one step of sign-out: takes the tokens and the cookies out of the session, clears the
    /// persisted copy and bumps the generation. It never waits on the network.
    pub fn detach(&self) -> Detached {
        let mut inner = self.lock();
        let credentials = inner.tokens.take();
        inner.cookies.take();
        self.bump(&mut inner);
        let cleared = clear_persisted(self.state.store.as_ref(), &inner);
        drop(inner);
        Detached {
            credentials,
            cleared: cleared.map_err(SessionError::from),
        }
    }

    fn publish(&self, inner: &Inner) {
        let state = state_of(inner.tokens.value.as_ref());
        self.state
            .auth
            .send_if_modified(|current| replace_if_changed(current, state));
        self.state.events.send_modify(Events::tokens_changed);
    }

    fn bump(&self, inner: &mut Inner) {
        inner.generation = inner.generation.next().unwrap_or(inner.generation);
        inner.standing = Standing::Usable;
        self.publish(inner);
    }

    fn flush_tokens(&self, inner: &mut Inner) -> Result<(), SecretStoreError> {
        let result = inner.tokens.flush(self.state.store.as_ref());
        self.after_write(inner, result)
    }

    fn flush_cookies(&self, inner: &mut Inner) -> Result<(), SecretStoreError> {
        let result = inner.cookies.flush(self.state.store.as_ref());
        self.after_write(inner, result)
    }

    /// An invalidation ends the session; any other failure keeps the value in memory, pending.
    fn after_write(
        &self,
        inner: &mut Inner,
        result: Result<(), SecretStoreError>,
    ) -> Result<(), SecretStoreError> {
        match result {
            Err(SecretStoreError::Invalidated) => self.end(inner),
            Err(error) => log_refused(error),
            Ok(()) => (),
        }
        result
    }

    /// Ends the session after an invalidation: signed out, memory and owner cleared.
    fn end(&self, inner: &mut Inner) {
        log_ended();
        inner.tokens.take();
        inner.cookies.take();
        self.bump(inner);
        self.state
            .store
            .clear_owner(Owner::Session)
            .unwrap_or_else(log_clear_failed);
    }
}

fn verdict(start: &RefreshStart, outcome: RefreshOutcome) -> Result<Credentials, RefreshError> {
    match outcome {
        RefreshOutcome::Renewed(tokens) => Ok(Credentials::new(
            start.held.origin().clone(),
            tokens.access,
            tokens.refresh,
        )),
        RefreshOutcome::Refused => Err(RefreshError::SessionEnded),
        RefreshOutcome::Untrusted => Err(RefreshError::Untrusted),
        RefreshOutcome::Transient => Err(RefreshError::Transient),
    }
}

fn log_refused(error: SecretStoreError) {
    tracing::warn!(?error, "session write refused; kept in memory");
}

fn log_ended() {
    tracing::warn!("secret store key invalidated; session ended");
}

fn log_clear_failed(error: SecretStoreError) {
    tracing::warn!(?error, "clearing the session owner failed");
}

fn replace_if_changed(current: &mut AuthState, state: AuthState) -> bool {
    let changed = *current != state;
    *current = state;
    changed
}

fn state_of(credentials: Option<&Credentials>) -> AuthState {
    credentials
        .and_then(|held| held.access().claims())
        .map_or(AuthState::SignedOut, |(identity, _)| {
            AuthState::SignedIn(identity)
        })
}

type Restored = (Option<Credentials>, Option<Cookies>);

fn read_entry<T>(
    store: &dyn SecretStore,
    address: &SecretId,
    parse: fn(&Secret) -> Option<T>,
) -> Result<Option<T>, SecretStoreError> {
    // Bytes that cannot be parsed count as no entry.
    Ok(store.read(address)?.as_ref().and_then(parse))
}

fn read_both(
    store: &dyn SecretStore,
    tokens: &SecretId,
    cookies: &SecretId,
) -> Result<Restored, SecretStoreError> {
    let tokens = read_entry(store, tokens, Credentials::decode)?;
    Ok((tokens, read_entry(store, cookies, Cookies::decode)?))
}

fn restore(
    store: &dyn SecretStore,
    tokens: &SecretId,
    cookies: &SecretId,
) -> Result<Restored, SessionError> {
    match read_both(store, tokens, cookies) {
        Ok(restored) => Ok(restored),
        Err(SecretStoreError::Invalidated) => {
            log_ended();
            store.clear_owner(Owner::Session)?;
            Ok((None, None))
        }
        Err(error) => Err(error.into()),
    }
}

fn clear_persisted(store: &dyn SecretStore, inner: &Inner) -> Result<(), SecretStoreError> {
    let result = store
        .delete(&inner.tokens.address)
        .and_then(|()| store.delete(&inner.cookies.address));
    match result {
        Err(SecretStoreError::Invalidated) => store.clear_owner(Owner::Session),
        other => other,
    }
}
