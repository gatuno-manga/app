//! `open(destination)` and the navigation contract (#551).
//!
//! [`Navigation`] answers the three commands of the contract and holds the watchable
//! [`NavigationState`]. It owns no back stack: the shell keeps the stack and applies each answer
//! (cases (a) to (e) of #551 are listed in `docs/architecture/README.md`).
//!
//! - [`Navigation::open`] is case (a): the destination to push, which is the asked one unless it
//!   cannot be shown (the error destination), is welcome after first set-up (home) or is
//!   signed-in-only for a guest (sign-in with the asked destination as return target).
//! - [`Navigation::signed_in`] is case (b).
//! - [`Navigation::sign_in_closed`] and the start value of the state are case (d).
//! - [`NavigationState::standing`] is case (c): the signed-out value names the settings hub as the
//!   landing, whatever ended the session. Nothing answers sign-in.
//!
//! The commands are not async and read only values already in memory: the auth state, the table
//! and the inputs held here. The state is a function of those inputs and of the auth state
//! of `gatuno-session`; a late subscriber sees the current value.
//!
//! The locked cover is derived once, at start, from the lock value of `gatuno-preferences`
//! (#429 builds the live lock state and drives it through [`Navigation::set_cover`]). The
//! changing-server redirect is an input [`Navigation::set_server_change`] that #554 sets; until
//! then it is [`ServerChange::Idle`].
//!
//! The browse launch intent of a destination carries no nonce here: "applied once" is keyed on
//! the command by #577, not on the value.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::ServerAddress;
use gatuno_device::Lifecycle;
use gatuno_preferences::LockState;
use gatuno_session::{AuthState, Watch as AuthWatch};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::bootstrap::Landing;
use crate::destinations::{AuthStatus, Destination, ReturnTarget, guard};

/// Where the app starts (case (d)).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StartDestination {
    /// First set-up: no server address is saved.
    Welcome,
    /// Home.
    Home,
    /// Home with the sign-in screen above it: the landing after a server change says sign-in and
    /// the user is still signed out.
    HomeWithSignIn,
}

/// Whether the lock covers every destination.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Cover {
    /// Nothing covers the destinations.
    Clear,
    /// The lock is on, or its value cannot be read: the locked cover shows.
    Locked,
}

/// Which lifecycle change the cover takes into account. A shell that comes back to the foreground
/// shows nothing of the app before the cover is as of that return.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CoverBasis {
    /// The lock is off: no lifecycle change brings the cover.
    LockOff,
    /// The lock is on and no lifecycle change was handled yet.
    Unsettled,
    /// The lock is on, and this change and all before it were handled.
    AsOf {
        /// The change.
        lifecycle: Lifecycle,
    },
}

/// The auth state as navigation reads it (case (c)).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Standing {
    /// A user is signed in.
    SignedIn,
    /// No user is signed in. The landing replaces a signed-in-only destination that was shown
    /// when this was reached.
    SignedOut {
        /// The destination to land on: the settings hub.
        landing: Destination,
    },
}

/// The changing-server redirect: while it is set, the app is on its way to a restart.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ServerChange {
    /// No server change is running.
    Idle,
    /// A confirmed server change is running.
    Changing,
}

/// What the shell reads to know where the app must be.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NavigationState {
    /// The start destination (case (d)).
    pub start: StartDestination,
    /// The cover over every destination.
    pub cover: Cover,
    /// What [`Self::cover`] takes into account; the two change together.
    pub cover_basis: CoverBasis,
    /// The auth state, with the landing of a signed-out user (case (c)).
    pub standing: Standing,
    /// The changing-server redirect.
    pub server_change: ServerChange,
}

/// What the "signed in" command answers (case (b)).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum SignedInAnswer {
    /// Remove every authentication screen above the stack and push `destination` in their place.
    ReplaceAuthenticationWith {
        /// The destination, as the guard allows it.
        destination: Destination,
    },
    /// Remove the authentication screens and show what was under them.
    CloseAuthentication,
}

/// A watchable value: the current one at any time and the next one when it changes. A late
/// subscriber sees the current value.
#[derive(Clone, Debug)]
pub struct Watch<T> {
    receiver: watch::Receiver<T>,
}

impl<T> Watch<T> {
    /// A watch over `receiver`, for the other watchable states of this crate.
    pub(crate) const fn new(receiver: watch::Receiver<T>) -> Self {
        Self { receiver }
    }
}

impl<T: Clone + Send + Sync> Watch<T> {
    /// The current value.
    #[must_use]
    pub fn current(&self) -> T {
        self.receiver.borrow().clone()
    }

    /// Waits for the next change and returns the value then. `None` when the navigation is gone.
    pub async fn changed(&mut self) -> Option<T> {
        self.receiver.changed().await.ok()?;
        Some(self.receiver.borrow_and_update().clone())
    }
}

/// Whether a server address is saved.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Server {
    NotSet,
    Saved,
}

/// Whether the sign-in above home can still show in this process. Once done it stays done.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SignInAbove {
    Possible,
    Done,
}

/// The inputs held in memory for the process.
#[derive(Debug)]
struct Inputs {
    server: Server,
    landing: Landing,
    sign_in_above: SignInAbove,
    cover: Cover,
    cover_basis: CoverBasis,
    server_change: ServerChange,
}

/// What a command changes in the inputs.
#[derive(Debug)]
enum Change {
    Nothing,
    SignInClosed,
    SignedIn,
    ServerSaved,
    ServerChange(ServerChange),
    Cover(Cover, CoverBasis),
}

/// What the start reads to build [`Navigation`].
#[derive(Debug)]
pub struct StartInputs {
    /// The server address of the bootstrap file, `None` before first set-up.
    pub server: Option<ServerAddress>,
    /// The landing input of the bootstrap entry, held for the process.
    pub landing: Landing,
    /// The lock value of `gatuno-preferences` at start.
    pub lock: LockState,
}

/// What a task and the commands share.
#[derive(Debug, Clone)]
struct Shared {
    inputs: Arc<Mutex<Inputs>>,
    auth: AuthWatch<AuthState>,
    state: Arc<watch::Sender<NavigationState>>,
}

/// Stops the task that follows the auth state when the last handle is dropped.
#[derive(Debug)]
struct Follower(JoinHandle<()>);

impl Drop for Follower {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// The navigation object: the three commands and the state.
#[derive(Debug, Clone)]
pub struct Navigation {
    shared: Shared,
    _follower: Arc<Follower>,
}

const fn status_of(auth: &AuthState) -> AuthStatus {
    match auth {
        AuthState::SignedOut => AuthStatus::SignedOut,
        AuthState::SignedIn(_) => AuthStatus::SignedIn,
    }
}

const fn start_of(inputs: &Inputs, auth: AuthStatus) -> StartDestination {
    match (inputs.server, inputs.landing, inputs.sign_in_above, auth) {
        (Server::NotSet, ..) => StartDestination::Welcome,
        (Server::Saved, Landing::SignIn, SignInAbove::Possible, AuthStatus::SignedOut) => {
            StartDestination::HomeWithSignIn
        }
        (Server::Saved, ..) => StartDestination::Home,
    }
}

const fn standing_of(auth: AuthStatus) -> Standing {
    match auth {
        AuthStatus::SignedIn => Standing::SignedIn,
        AuthStatus::SignedOut => Standing::SignedOut {
            landing: Destination::SettingsHub,
        },
    }
}

const fn state_of(inputs: &Inputs, auth: AuthStatus) -> NavigationState {
    NavigationState {
        start: start_of(inputs, auth),
        cover: inputs.cover,
        cover_basis: inputs.cover_basis,
        standing: standing_of(auth),
        server_change: inputs.server_change,
    }
}

/// The input with a first sign-in latched: the sign-in above home never shows again.
const fn latch(inputs: &mut Inputs, auth: AuthStatus) {
    inputs.sign_in_above = match auth {
        AuthStatus::SignedIn => SignInAbove::Done,
        AuthStatus::SignedOut => inputs.sign_in_above,
    };
}

/// "Sign-in closed" latches only while the start value is the sign-in above home.
const fn close_sign_in(inputs: &mut Inputs, auth: AuthStatus) {
    inputs.sign_in_above = match start_of(inputs, auth) {
        StartDestination::HomeWithSignIn => SignInAbove::Done,
        StartDestination::Welcome | StartDestination::Home => inputs.sign_in_above,
    };
}

const fn apply(inputs: &mut Inputs, auth: AuthStatus, change: &Change) {
    latch(inputs, auth);
    match change {
        Change::Nothing => {}
        Change::SignInClosed => close_sign_in(inputs, auth),
        Change::SignedIn => inputs.sign_in_above = SignInAbove::Done,
        Change::ServerSaved => inputs.server = Server::Saved,
        Change::ServerChange(value) => inputs.server_change = *value,
        Change::Cover(value, basis) => (inputs.cover, inputs.cover_basis) = (*value, *basis),
    }
}

/// Publishes `next` when it differs; never waits.
fn publish(state: &watch::Sender<NavigationState>, next: &NavigationState) {
    state.send_if_modified(|current| {
        let differs = current != next;
        current.clone_from(next);
        differs
    });
}

impl Shared {
    fn inputs(&self) -> MutexGuard<'_, Inputs> {
        self.inputs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Applies `change`, latches the sign-in above home when the user is signed in, and
    /// publishes the state when it differs.
    fn update(&self, change: &Change) {
        // The auth state is read and the state published under the lock, so two threads cannot
        // publish in the opposite order of their reads. Nothing here awaits or calls out.
        let mut inputs = self.inputs();
        let auth = status_of(&self.auth.current());
        apply(&mut inputs, auth, change);
        publish(&self.state, &state_of(&inputs, auth));
    }

    fn server(&self) -> Server {
        self.inputs().server
    }
}

const fn cover_of(lock: LockState) -> Cover {
    match lock {
        LockState::Disabled => Cover::Clear,
        LockState::Enabled | LockState::StillLocked(_) => Cover::Locked,
    }
}

const fn basis_of(lock: LockState) -> CoverBasis {
    match lock {
        LockState::Disabled => CoverBasis::LockOff,
        LockState::Enabled | LockState::StillLocked(_) => CoverBasis::Unsettled,
    }
}

const fn server_of(address: Option<&ServerAddress>) -> Server {
    match address {
        Some(_) => Server::Saved,
        None => Server::NotSet,
    }
}

/// Publishes the state at each change of the auth state, until the session is gone.
async fn follow(shared: Shared) {
    let mut auth = shared.auth.clone();
    while auth.changed().await.is_some() {
        shared.update(&Change::Nothing);
    }
}

impl Navigation {
    /// Builds the object over the auth state, on `runtime`. The state is current at once, and a
    /// task of `runtime` follows the auth state.
    #[must_use]
    pub fn start(runtime: &Handle, auth: AuthWatch<AuthState>, start: &StartInputs) -> Self {
        let mut inputs = Inputs {
            server: server_of(start.server.as_ref()),
            landing: start.landing,
            sign_in_above: SignInAbove::Possible,
            cover: cover_of(start.lock),
            cover_basis: basis_of(start.lock),
            server_change: ServerChange::Idle,
        };
        let status = status_of(&auth.current());
        latch(&mut inputs, status);
        let (state, _) = watch::channel(state_of(&inputs, status));
        let shared = Shared {
            inputs: Arc::new(Mutex::new(inputs)),
            auth,
            state: Arc::new(state),
        };
        let task = runtime.spawn(follow(shared.clone()));
        Self {
            shared,
            _follower: Arc::new(Follower(task)),
        }
    }

    /// The state, watchable. It is up to date with the auth state when this returns.
    #[must_use]
    pub fn state(&self) -> Watch<NavigationState> {
        self.shared.update(&Change::Nothing);
        Watch {
            receiver: self.shared.state.subscribe(),
        }
    }

    /// Case (a): the destination to push for `asked`.
    ///
    /// - A destination the table marks as one that cannot be shown: the error destination, and the
    ///   asked destination is logged (`HOME-C18`).
    /// - Welcome once a server address is saved: home (`WELC-R2`).
    /// - A signed-in-only destination for a guest: sign-in with the asked destination as the
    ///   return target.
    ///
    /// Not async, and it reads nothing from the network or the disk. It answers under the locked
    /// cover as without it.
    #[must_use]
    pub fn open(&self, asked: &Destination) -> Destination {
        match (asked.can_be_shown(), asked, self.shared.server()) {
            (false, ..) => unshown(asked),
            (true, Destination::Welcome, Server::Saved) => Destination::Home,
            (true, ..) => guard(asked, status_of(&self.shared.auth.current())),
        }
    }

    /// Case (b): a sign-in, sign-up or MFA challenge screen reported a success. With a return
    /// target the answer replaces the authentication screens with it, as the guard allows it;
    /// with none they close.
    #[must_use]
    pub fn signed_in(&self, return_to: Option<&ReturnTarget>) -> SignedInAnswer {
        // The latch is set by the command itself: a sign-in and a sign-out that coalesce in the
        // watch must not bring the sign-in above home back.
        self.shared.update(&Change::SignedIn);
        answer(self, return_to)
    }

    /// Case (d): the shell removed the sign-in screen that the start value put on the stack. A
    /// call while the start value is not [`StartDestination::HomeWithSignIn`] changes nothing.
    pub fn sign_in_closed(&self) {
        self.shared.update(&Change::SignInClosed);
    }

    /// First set-up saved a server address: the start destination becomes home.
    pub fn server_saved(&self) {
        self.shared.update(&Change::ServerSaved);
    }

    /// Sets the changing-server redirect (#554).
    pub fn set_server_change(&self, change: ServerChange) {
        self.shared.update(&Change::ServerChange(change));
    }

    /// Sets the cover and what it takes into account (#429 drives both from the live lock state).
    pub fn set_cover(&self, cover: Cover, basis: CoverBasis) {
        self.shared.update(&Change::Cover(cover, basis));
    }
}

/// The answer for a destination that cannot be shown; the asked one is logged.
fn unshown(asked: &Destination) -> Destination {
    tracing::warn!(asked = ?asked, "a destination that cannot be shown was asked for");
    Destination::Failure
}

/// The answer of "signed in": the return target as the guard allows it, or close.
fn answer(navigation: &Navigation, return_to: Option<&ReturnTarget>) -> SignedInAnswer {
    return_to.map_or(SignedInAnswer::CloseAuthentication, |target| {
        SignedInAnswer::ReplaceAuthenticationWith {
            destination: navigation.open(&target.destination()),
        }
    })
}
