//! The authentication feature crate.
//!
//! [`Authentication`] builds the object of each screen: [`SignIn`] and [`SignUp`] (#406). Each
//! has a state a subscriber sees at once and one submit command, and sends one request at a time.
//!
//! - A form is checked by the rules of the api before anything is sent (`AUTH-C2`, `AUTH-C4`).
//! - A sign-in stores its tokens through `session`, which changes the auth state; it calls no
//!   domain crate and orders nothing else (`AUTH-C1`). A sign-up creates the account and then
//!   signs in with the same values (`AUTH-C3`).
//! - A failure is a [`domain::Failure`], never the text of the server (`AUTH-G3`).
//! - An answer is dropped when its screen was closed, when a sign-out or a sign-in as another
//!   user came since its request started, or when a newer attempt has won.
//!
//! **The pending MFA challenge** (`AUTH-C8`) is held here, in memory only, one at most. A later
//! challenge replaces it; a sign-in, a failed sign-in and a sign-out clear it, all through
//! [`Authentication::clear_challenge`], and it is not handed out once its time is over or to
//! another session than the one it was asked under. A server change restarts the process, which
//! ends it too. It is in no state and no outcome.
//!
//! No command, constructor or state read waits for a lock that is held during I/O: the shell
//! calls them on the main thread.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_http::Http;
use gatuno_session::Session;
use tokio::runtime::Handle;
use tokio::task::AbortHandle;

pub use crate::adapters::Challenge;
use crate::adapters::{Desk, ServerEntrance};
pub use crate::application::{SignIn, SignUp};
use crate::domain::Entrance;

/// What the authentication object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The session, which keeps the tokens and the auth state.
    pub session: Arc<Session>,
    /// The client.
    pub http: Arc<Http>,
    /// The runtime the submits run on.
    pub runtime: Handle,
}

/// The authentication feature object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Authentication {
    desk: Arc<Desk>,
    entrance: Arc<dyn Entrance>,
    runtime: Handle,
    follower: AbortHandle,
}

impl Authentication {
    /// Builds the object over `session` and `http`. It starts one task, which clears the
    /// pending challenge on a sign-out and ends with this object.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let desk = Arc::new(Desk::new(wiring.session));
        let follower = wiring
            .runtime
            .spawn(Arc::clone(&desk).follow_session())
            .abort_handle();
        Self {
            entrance: Arc::new(ServerEntrance::new(wiring.http, Arc::clone(&desk))),
            desk,
            runtime: wiring.runtime,
            follower,
        }
    }

    /// The object of a sign-in screen. It takes no input and reads nothing.
    #[must_use]
    pub fn open_sign_in(&self) -> SignIn {
        SignIn::open(Arc::clone(&self.entrance), self.runtime.clone())
    }

    /// The object of a sign-up screen. It takes no input and reads nothing.
    #[must_use]
    pub fn open_sign_up(&self) -> SignUp {
        SignUp::open(Arc::clone(&self.entrance), self.runtime.clone())
    }

    /// The pending MFA challenge, for the challenge screen (#411). It can wait for the secret
    /// store, so it is read in a task and never on the main thread.
    #[must_use]
    pub fn challenge(&self) -> Challenge {
        self.desk.challenge()
    }

    /// Clears the pending MFA challenge: the one function that does. It touches memory only.
    pub fn clear_challenge(&self) {
        self.desk.clear_challenge();
    }
}

impl Drop for Authentication {
    fn drop(&mut self) {
        self.follower.abort();
    }
}
