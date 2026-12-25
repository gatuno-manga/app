//! The authentication feature crate.
//!
//! [`Authentication`] builds the object of each screen: [`SignIn`] and [`SignUp`] (#406),
//! [`MfaChallenge`] and [`MfaSettings`] (#411). Each has a state a subscriber sees at once and its
//! commands, and does one thing at a time.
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
//! ends it too. It is in no state and no outcome. The challenge screen verifies the one that was
//! pending when it opened, and closing the screen clears that one (`AUTH-C9`). A verified code
//! lands exactly as a sign-in does. An expired one leaves a one-shot notice for the sign-in screen
//! ([`SignIn::take_notice`], `AUTH-C10`), which a later challenge, a sign-in or a sign-out clears.
//!
//! **The MFA settings** (`SET-C11`) are of one user in one session: when that changes, the page
//! stops what runs, wipes what it showed and starts over. The secret, the link and the backup
//! codes are held only while their phase lasts, are in no state and no debug print, and are
//! zeroed when they go. After an answer that leaves in doubt what the server did, the status is
//! read again.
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
use crate::adapters::{Desk, ServerChallenges, ServerEntrance, SessionVisitors};
pub use crate::application::{MfaChallenge, MfaSettings, SignIn, SignUp};
use crate::domain::{Challenges, Entrance, Visitors};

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
    challenges: Arc<dyn Challenges>,
    visitors: Arc<dyn Visitors>,
    runtime: Handle,
    follower: AbortHandle,
}

impl Authentication {
    /// Builds the object over `session` and `http`. It starts one task, which clears the
    /// pending challenge on a sign-out and ends with this object.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let desk = Arc::new(Desk::new(Arc::clone(&wiring.session)));
        let http = wiring.http;
        let follower = wiring
            .runtime
            .spawn(Arc::clone(&desk).follow_session())
            .abort_handle();
        Self {
            visitors: Arc::new(SessionVisitors::new(wiring.session, Arc::clone(&http))),
            challenges: Arc::new(ServerChallenges::new(Arc::clone(&http), Arc::clone(&desk))),
            entrance: Arc::new(ServerEntrance::new(http, Arc::clone(&desk))),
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

    /// The object of a challenge screen, for the challenge that is pending now. It takes no input
    /// and touches memory only.
    #[must_use]
    pub fn open_mfa_challenge(&self) -> MfaChallenge {
        MfaChallenge::open(self.challenges.as_ref(), self.runtime.clone())
    }

    /// The object of an MFA settings page. It takes no input, touches memory only and starts to
    /// read the status.
    #[must_use]
    pub fn open_mfa_settings(&self) -> MfaSettings {
        MfaSettings::open(Arc::clone(&self.visitors), &self.runtime)
    }

    /// The pending MFA challenge. It can wait for the secret
    /// store, so it is read in a task and never on the main thread.
    #[must_use]
    pub fn challenge(&self) -> Challenge {
        self.desk.challenge()
    }

    /// Clears the pending MFA challenge, whichever it is. It touches memory only.
    pub fn clear_challenge(&self) {
        self.desk.clear_challenge();
    }
}

impl Drop for Authentication {
    fn drop(&mut self) {
        self.follower.abort();
    }
}
