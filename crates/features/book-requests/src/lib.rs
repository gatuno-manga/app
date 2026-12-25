//! The book-requests feature crate.
//!
//! The books a signed-in user asked the admins of the server to add (#457). The requests are
//! private data of this feature, so the crate keeps its own table in the store and there is no
//! domain. It exports two screen objects, neither with an input:
//!
//! - [`ListScreen`]: the requests of the user, 20 per page (`REQ-C1`, `REQ-C2`). The first page
//!   reads through the cache: with no server the list holds what this device saved, and says so
//!   in its [`domain::Source`] and [`domain::More`], so it is never taken for a fresh or a whole
//!   list (`REQ-G2`, `REQ-O1`). When the server answers again the list asks it once more (#829).
//! - [`FormScreen`]: the fields of a new request, their validation and the submit (`REQ-C6` to
//!   `REQ-C8`). Creation is online only and has no queue (`REQ-O2`). A created request is put in
//!   the open lists and in the cache with no refresh (`REQ-G1`).
//!
//! The session scope rules everything: an answer of an older scope is neither shown nor stored,
//! the cache checks the scope on each read and each write, and its rows are deleted when the
//! user signs out or changes.
//!
//! Commands, constructors and `state()` touch memory only: Kotlin calls them on the main thread.
//! `Session::scope` can wait for a write of the secret store, so only tasks call it.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use std::sync::Arc;

use gatuno_http::Http;
use gatuno_session::Session;
use gatuno_store::{Database, MigrationSet, Migrations, Tier};
use tokio::runtime::Handle;
use tokio::task::JoinHandle;

use crate::adapters::{HttpServer, MIGRATIONS, ServerRequests, SessionAccounts};
pub use crate::application::{FormScreen, ListScreen};
use crate::application::{Hub, Ports, forget_departed};
use crate::domain::Journal;

/// What the book-requests object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The open store, migrated with [`BookRequests::set`].
    pub database: Arc<Database>,
    /// The session whose user owns the requests.
    pub session: Arc<Session>,
    /// The client of the server.
    pub http: Arc<Http>,
    /// The runtime the tasks of the crate run on.
    pub runtime: Handle,
}

/// The book-requests feature object, built once by `gatuno-ffi` in tier order. It builds the
/// screens and deletes the saved requests of a user who left.
#[derive(Debug)]
pub struct BookRequests {
    ports: Ports,
    runtime: Handle,
    follower: JoinHandle<()>,
}

impl BookRequests {
    /// Builds the object and starts following the session on the runtime. It touches memory only.
    #[must_use]
    pub fn build(wiring: Wiring) -> Self {
        let journal = Arc::new(Journal::default());
        let requests = ServerRequests::new(
            Arc::clone(&wiring.http),
            (wiring.database, Arc::clone(&wiring.session)),
            Arc::clone(&journal),
        );
        let ports = Ports {
            requests: Arc::new(requests),
            accounts: Arc::new(SessionAccounts::new(wiring.session)),
            server: Arc::new(HttpServer::new(wiring.http)),
            hub: Arc::new(Hub::new(journal)),
        };
        // Subscribed before the task first reads the session, so no change is missed.
        let changes = ports.accounts.watch();
        let following = forget_departed(Arc::clone(&ports.requests), changes);
        let follower = wiring.runtime.spawn(following);
        Self {
            ports,
            runtime: wiring.runtime,
            follower,
        }
    }

    /// The screen of the requests list. It starts loading at once and returns before any I/O.
    #[must_use]
    pub fn open_list(&self) -> ListScreen {
        ListScreen::open(&self.ports, &self.runtime)
    }

    /// The screen of the request form, empty.
    #[must_use]
    pub fn open_form(&self) -> FormScreen {
        FormScreen::open(&self.ports, &self.runtime)
    }
}

impl Migrations for BookRequests {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-book-requests", Tier::Feature, MIGRATIONS)
    }
}

impl Drop for BookRequests {
    fn drop(&mut self) {
        self.follower.abort();
    }
}
