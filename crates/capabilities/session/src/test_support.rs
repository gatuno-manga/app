//! The test constructor (#591). Compiled only with the `test-support` feature.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_core::{ServerOrigin, UserId};

use crate::secret_store::SecretStore;
use crate::session::{Session, SessionError};
use crate::stored::Credentials;
use crate::token::Token;

/// The auth state a test wants the session to start in.
#[derive(Debug, Clone)]
pub enum TestAuth {
    /// No tokens.
    SignedOut,
    /// Tokens whose access token names this user and expires at the given Unix time.
    SignedIn {
        /// The user the access token names.
        user_id: UserId,
        /// The roles in the access token.
        roles: Vec<String>,
        /// The `exp` claim, in seconds since the Unix epoch.
        expires_at: u64,
    },
}

fn access_token(user_id: &UserId, roles: &[String], expires_at: u64) -> Token {
    let payload = serde_json::json!({ "sub": user_id.as_str(), "roles": roles, "exp": expires_at });
    let part = |value: &serde_json::Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let header = part(&serde_json::json!({ "alg": "none" }));
    Token::new(format!("{header}.{}.sig", part(&payload)))
}

fn credentials(origin: ServerOrigin, auth: &TestAuth) -> Option<Credentials> {
    match auth {
        TestAuth::SignedOut => None,
        TestAuth::SignedIn {
            user_id,
            roles,
            expires_at,
        } => Some(Credentials::new(
            origin,
            access_token(user_id, roles, *expires_at),
            Token::new("refresh"),
        )),
    }
}

impl Session {
    /// Builds a session over `store` in the chosen auth state. A signed-in session has its tokens
    /// written through the store, as after a sign-in that was saved earlier.
    ///
    /// # Errors
    /// [`SessionError`] when the store refuses the build or the write.
    pub fn with_auth_state(
        store: Arc<dyn SecretStore>,
        origin: ServerOrigin,
        auth: &TestAuth,
    ) -> Result<Self, SessionError> {
        let session = Self::build(store)?;
        match credentials(origin, auth) {
            Some(held) => session.store_rotated(held).map(|()| session),
            None => Ok(session),
        }
    }
}
