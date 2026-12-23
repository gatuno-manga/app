//! The account domain crate: everything that comes from the profile endpoint.
//!
//! [`Account`] holds the profile of the signed-in user as a watchable value: the guest until a
//! user signs in, then the cached profile of that user, then each refresh or upload. It
//! watches the auth state of `gatuno-session` itself and fetches the profile once for each
//! change to signed in; a result that arrives for an older session is dropped. The last
//! profile is cached in the crate's own table of the store and reused only for the user it
//! belongs to. It follows the auth state, so the row of a user who signs out, or is replaced
//! by another, is deleted at that change; [`Account::clear`] removes it for the sign-out
//! sequence of the app crate.
//!
//! `gatuno-session` gives the identity (the user id and the roles); this crate owns what the
//! profile endpoint returns. Only the summary of the profile crosses to Kotlin, through
//! `crates/ffi/src/account.rs`.

pub mod adapters;
pub mod application;
pub mod domain;

pub use adapters::{UPLOAD_RECEIVE_TIMEOUT, UPLOAD_SEND_TIMEOUT};
pub use application::{Account, Watch};
pub use domain::{
    BanState, BanStatus, CacheError, ImageFormat, ImageKind, Loaded, Origin, Profile, ProfileState,
    ProfileSummary, RefreshError, SignedIn, Timestamp, UploadError,
};

use std::sync::Arc;

use gatuno_http::Http;
use gatuno_session::Session;
use gatuno_store::{Database, MigrationSet, Migrations, Tier};
use tokio::runtime::Handle;

use crate::adapters::{DiskImages, MIGRATIONS, ServerProfiles, SessionIdentity};
use crate::application::Ports;

/// The capability objects the account object is built over.
#[derive(Debug, Clone)]
pub struct Wiring {
    /// The open store, migrated with [`Account::set`].
    pub database: Arc<Database>,
    /// The session whose auth state the crate watches.
    pub session: Arc<Session>,
    /// The client of the server.
    pub http: Arc<Http>,
}

impl Account {
    /// Builds the object over the store, the session and the client, and starts following the
    /// auth state on `runtime`.
    #[must_use]
    pub fn build(wiring: Wiring, runtime: &Handle) -> Self {
        let session = Arc::clone(&wiring.session);
        let profiles = ServerProfiles::new(wiring.http, wiring.database, wiring.session);
        let ports = Ports {
            identity: Arc::new(SessionIdentity::new(session)),
            profiles: Arc::new(profiles),
            files: Arc::new(DiskImages),
        };
        Self::start(ports, runtime)
    }
}

impl Migrations for Account {
    fn set() -> MigrationSet {
        MigrationSet::new("gatuno-account", Tier::Domain, MIGRATIONS)
    }
}
