//! The session capability crate: tokens, the cookie jar, the auth state and the generation.
//!
//! The tokens and the cookies live behind the secret-store port ([`SecretStore`]) and in memory.
//! Both record the origin that issued them and are handed out only for that origin. The auth
//! state is a [`Watch`] decoded from the access token (the user id and the roles, nothing else).
//! The generation counter and the user id make the [`RequestScope`] a caller reads when a
//! request starts. [`Session::detach`] is the one step of the sign-out order that takes the
//! tokens out, clears the persisted copy and bumps the generation.
//!
//! [`Session::refresh`] is the single-flight refresh entry over the [`RefreshPort`]; only a
//! refused refresh ends the session, and it is reported through [`Session::session_ended`].
//!
//! The session refreshes the token on its own before it expires, on the runtime given to
//! [`Session::build`]. [`Session::pause_refresh`], [`Session::resume_refresh`] and
//! [`Session::server_reachable_again`] are the entries the app tier calls.
//!
//! No token or cookie value is part of a type that crosses the FFI: the crate exports none.

mod refresh;
mod schedule;
mod secret_store;
mod session;
mod stored;
mod token;
mod watch;

#[cfg(feature = "test-support")]
mod test_support;

pub use refresh::{Clock, RefreshError, RefreshOutcome, RefreshPort, RefreshedTokens};
pub use secret_store::{
    InvalidSecretName, Owner, Secret, SecretId, SecretName, SecretStore, SecretStoreError,
};
pub use session::{Detached, Session, SessionError, SessionWiring, SignInError};
pub use stored::{Cookies, Credentials};
#[cfg(feature = "test-support")]
pub use test_support::{TestAuth, TestWiring};
pub use token::{AuthState, Identity, Token};
pub use watch::Watch;
