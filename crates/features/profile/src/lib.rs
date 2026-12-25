//! The profile feature crate.
//!
//! [`Profile::open`] builds the [`Screen`] of the profile page (#416): who the page shows, the
//! uploads of the avatar and the banner, and the last upload that failed. The profile, its
//! cache, the display-name rule, the upload rules and the requests are of `account`; this crate
//! keeps a copy of none of them.
//!
//! - The state is always the join of the user of `session` with the profile of `account` for
//!   that same user (`USER-C3`, `USER-O1`): a profile, an upload or a failure of another user
//!   is never in it, whichever crate has seen a change of user first.
//! - Opening the page shows what is cached and refreshes; a failed refresh keeps what is shown,
//!   and is tried again when the server answers again only if it could not be reached: a timeout
//!   or an error of the server waits for the page to be opened again. With nothing cached the state is
//!   [`domain::Identity::Loading`] until that refresh ends, then
//!   [`domain::Identity::Unnamed`]: the session names the user by id only, so there is no name
//!   to derive.
//! - One upload per kind runs at a time (`USER-C12`), and the uploads of the two kinds are sent
//!   one after the other, both shown as uploading, because the api writes the whole user back.
//!   It ends with the profile the server
//!   answered, with a typed reason, or silently when the user signed out. A failure stays until
//!   the next upload of either image starts (`USER-C11`).
//! - An upload is stopped when its user leaves the session and when the screen closes; its file
//!   was read whole before anything was sent, so no handle outlives the read.
//! - The limits of `USER-C8` are values of the state; the screen resizes to them (#574).
//!
//! Signing out is a command of the app crate. Other features never depend on this crate;
//! `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_account::Account;
use gatuno_http::Http;
use gatuno_session::Session;
use tokio::runtime::Handle;

use crate::adapters::{AccountProfiles, HttpReach, SessionUsers};
pub use crate::application::{Ports, Screen};

/// What the profile object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The profile and the uploads.
    pub account: Arc<Account>,
    /// The session, whose user the screen shows.
    pub session: Arc<Session>,
    /// The client, for whether the server answers.
    pub http: Arc<Http>,
    /// The runtime the tasks of the screens run on.
    pub runtime: Handle,
}

/// The profile feature object, built once by `gatuno-ffi` in tier order. It builds one
/// [`Screen`] per profile destination.
#[derive(Debug)]
pub struct Profile {
    ports: Ports,
    runtime: Handle,
}

impl Profile {
    /// Builds the object over `account`, `session` and `http`.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let ports = Ports {
            profiles: Arc::new(AccountProfiles::new(wiring.account)),
            users: Arc::new(SessionUsers::new(wiring.session)),
            server: Arc::new(HttpReach::new(wiring.http)),
        };
        Self {
            ports,
            runtime: wiring.runtime,
        }
    }

    /// The screen of the profile page. It takes no input, shows what is known and starts the
    /// refresh; it returns before any I/O.
    #[must_use]
    pub fn open(&self) -> Screen {
        Screen::open(&self.ports, &self.runtime)
    }
}
