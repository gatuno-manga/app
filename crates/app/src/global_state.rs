//! The global states every screen reacts to, and the two fallback values (#571).
//!
//! [`GlobalStates`] holds one watchable [`GlobalState`] next to the [`NavigationState`] of
//! `navigation.rs` (#551), which it does not duplicate: that state owns the start destination,
//! the cover, the signed-out landing and the changing-server redirect; this one owns what is
//! left, the offline state, the fatal error and the default settings detail. A late subscriber
//! sees the current value.
//!
//! - Offline (`HOME-O5`) follows the reachability of `gatuno-http`, except in its "no server"
//!   state, where it is [`Connection::Online`] whatever the reachability value says: welcome
//!   shows no banner. The server address is read at each change of an input.
//! - The fatal error is none, or the one code [`GlobalStates::raise_fatal`] set first. It stays
//!   until the process ends. The callers are named in "The app tier" of the design document.
//! - The default settings detail (`SET-C17`) is the profile when signed in and the download
//!   rules for a guest.
//! - The pop fallback (`READ-R4`) is a value, [`pop_fallback`]: home. The host applies it
//!   (#593); it is not an answer of `open`.
//!
//! [`NavigationState`]: crate::navigation::NavigationState

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::ErrorCode;
use gatuno_http::{Http, Reachability, Watch as HttpWatch};
use gatuno_session::{AuthState, Watch as AuthWatch};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::destinations::Destination;
use crate::navigation::Watch;

/// Whether the banner of "the server does not answer" shows.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Connection {
    /// The server answers, or nothing has disproved it, or no server is set.
    Online,
    /// A server is set and it does not answer.
    Offline,
}

/// What the shell reads besides the navigation state.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GlobalState {
    /// The offline state (`HOME-O5`).
    pub connection: Connection,
    /// The fatal error code, or none. Once set it stays.
    pub fatal: Option<ErrorCode>,
    /// The detail the settings list-detail layout shows first (`SET-C17`): the profile or the
    /// download rules.
    pub settings_detail: Destination,
}

/// The destination the host shows when back has nothing to pop (`READ-R4`): home.
#[must_use]
pub const fn pop_fallback() -> Destination {
    Destination::Home
}

/// The settings detail for an auth state (`SET-C17`).
#[must_use]
pub const fn settings_detail(auth: &AuthState) -> Destination {
    match auth {
        AuthState::SignedIn(_) => Destination::Profile,
        AuthState::SignedOut => Destination::DownloadRules,
    }
}

/// Whether the client has a server address.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Server {
    /// The "no server" state: first set-up has not saved an address.
    NotSet,
    /// An address is set.
    Set,
}

/// The offline state for a reachability value and the server state.
#[must_use]
pub const fn connection_of(reachability: Reachability, server: Server) -> Connection {
    match (server, reachability) {
        (Server::Set, Reachability::Unreachable) => Connection::Offline,
        (Server::NotSet, _) | (Server::Set, Reachability::Reachable) => Connection::Online,
    }
}

fn server_of(http: &Http) -> Server {
    match http.base_url() {
        Some(_) => Server::Set,
        None => Server::NotSet,
    }
}

/// Publishes `next` when it differs; never waits.
fn publish(state: &watch::Sender<GlobalState>, next: GlobalState) {
    state.send_if_modified(|current| {
        let differs = *current != next;
        *current = next;
        differs
    });
}

/// What a task and the command share.
#[derive(Clone)]
struct Shared {
    http: Arc<Http>,
    auth: AuthWatch<AuthState>,
    fatal: Arc<Mutex<Option<ErrorCode>>>,
    state: Arc<watch::Sender<GlobalState>>,
}

impl std::fmt::Debug for Shared {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Shared").finish_non_exhaustive()
    }
}

/// Stops the tasks that follow the inputs when the last handle is dropped.
#[derive(Debug)]
struct Followers(Vec<JoinHandle<()>>);

impl Drop for Followers {
    fn drop(&mut self) {
        self.0.iter().for_each(JoinHandle::abort);
    }
}

impl Shared {
    fn fatal(&self) -> MutexGuard<'_, Option<ErrorCode>> {
        self.fatal.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn value(&self, reachability: Reachability, fatal: Option<ErrorCode>) -> GlobalState {
        GlobalState {
            connection: connection_of(reachability, server_of(&self.http)),
            fatal,
            settings_detail: settings_detail(&self.auth.current()),
        }
    }

    /// Recomputes the value from the inputs and publishes it when it differs. The fatal lock is
    /// held while publishing, so two threads cannot publish in the opposite order of their reads.
    fn update(&self) {
        let fatal = self.fatal();
        let next = self.value(self.http.reachability().current(), *fatal);
        publish(&self.state, next);
        drop(fatal);
    }
}

/// Publishes at each change of the reachability, until the client is gone.
async fn follow_reachability(shared: Shared, mut reachability: HttpWatch<Reachability>) {
    while reachability.changed().await.is_some() {
        shared.update();
    }
}

/// Publishes at each change of the auth state, until the session is gone.
async fn follow_auth(shared: Shared, mut auth: AuthWatch<AuthState>) {
    while auth.changed().await.is_some() {
        shared.update();
    }
}

/// The global states: the watchable value and the one entry that raises the fatal error.
#[derive(Debug, Clone)]
pub struct GlobalStates {
    shared: Shared,
    _followers: Arc<Followers>,
}

impl GlobalStates {
    /// Builds the object over the client and the auth state, on `runtime`. The value is current
    /// at once, and two tasks of `runtime` follow the inputs.
    #[must_use]
    pub fn start(runtime: &Handle, http: Arc<Http>, auth: AuthWatch<AuthState>) -> Self {
        // The follower watches come first, and the first value reads them: a change after
        // that is seen by the followers, so none falls between the first value and the tasks.
        let (reachability, auth_watch) = (http.reachability(), auth.clone());
        let first = GlobalState {
            connection: connection_of(reachability.current(), server_of(&http)),
            fatal: None,
            settings_detail: settings_detail(&auth_watch.current()),
        };
        let (state, _) = watch::channel(first);
        let shared = Shared {
            http,
            auth,
            fatal: Arc::new(Mutex::new(None)),
            state: Arc::new(state),
        };
        let auth = auth_watch;
        let tasks = vec![
            runtime.spawn(follow_reachability(shared.clone(), reachability)),
            runtime.spawn(follow_auth(shared.clone(), auth)),
        ];
        Self {
            shared,
            _followers: Arc::new(Followers(tasks)),
        }
    }

    /// The value, watchable. It is up to date with its inputs when this returns, which also
    /// covers the server address set by first set-up.
    #[must_use]
    pub fn state(&self) -> Watch<GlobalState> {
        self.shared.update();
        Watch::new(self.shared.state.subscribe())
    }

    /// The one entry that sets the fatal error. The first code stays until the process ends; a
    /// later call changes nothing.
    pub fn raise_fatal(&self, code: ErrorCode) {
        self.shared.fatal().get_or_insert(code);
        self.shared.update();
    }
}
