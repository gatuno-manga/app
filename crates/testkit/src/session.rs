//! A signed-in session for tests of the crates that build a client over one.

use std::sync::Arc;

use gatuno_core::{ServerOrigin, UserId};
use gatuno_session::{Cookies, Secret, Session, TestAuth};

use crate::{FakeSecretStore, TestkitError};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";

/// A session signed in on `server`, with an access token and a cookie, so a test sees where
/// the credentials go.
///
/// # Errors
///
/// [`TestkitError::Session`] when the session cannot be set up.
pub fn signed_in_session(server: &ServerOrigin) -> Result<Arc<Session>, TestkitError> {
    let user_id = UserId::new(USER).map_err(|_| TestkitError::Session)?;
    let auth = TestAuth::SignedIn {
        user_id,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let session = Session::with_auth_state(Arc::new(FakeSecretStore::new()), server.clone(), &auth)
        .map_err(|_| TestkitError::Session)?;
    let jar = Cookies::new(server.clone(), Secret::new(b"sid=abc".to_vec()));
    session
        .store_cookies(jar)
        .map_err(|_| TestkitError::Session)?;
    Ok(Arc::new(session))
}
