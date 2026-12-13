//! The token value type, and the identity decoded from an access token (`AUTH-C19`).

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_core::UserId;
use serde::Deserialize;
use zeroize::{Zeroize, ZeroizeOnDrop};

/// A bearer token. It never prints its text and zeroes its memory on drop.
#[derive(Clone, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct Token(String);

impl Token {
    /// Wraps the text.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text. The only way to read it.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Token(<redacted>)")
    }
}

/// Who is signed in: the user id and the roles, and nothing else. The profile fields belong to
/// `account`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Identity {
    user_id: UserId,
    roles: Vec<String>,
}

impl Identity {
    /// Builds an identity.
    #[must_use]
    pub const fn new(user_id: UserId, roles: Vec<String>) -> Self {
        Self { user_id, roles }
    }

    /// The user id.
    #[must_use]
    pub const fn user_id(&self) -> &UserId {
        &self.user_id
    }

    /// The roles, as the server names them.
    #[must_use]
    pub fn roles(&self) -> &[String] {
        &self.roles
    }
}

/// The auth state: signed out, or signed in as a user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AuthState {
    /// No usable access token.
    SignedOut,
    /// The access token names this user.
    SignedIn(Identity),
}

impl AuthState {
    /// The user id, when signed in.
    #[must_use]
    pub const fn user_id(&self) -> Option<&UserId> {
        match self {
            Self::SignedOut => None,
            Self::SignedIn(identity) => Some(identity.user_id()),
        }
    }
}

#[derive(Deserialize)]
struct Payload {
    sub: String,
    roles: Vec<String>,
    exp: Option<u64>,
}

/// The middle part of a three-part token.
fn payload_part(token: &str) -> Option<&str> {
    let mut parts = token.split('.');
    let (_, payload, _) = (parts.next()?, parts.next()?, parts.next()?);
    parts.next().is_none().then_some(payload)
}

impl Token {
    /// Reads the payload of an access token without checking the signature: the server owns
    /// that. The identity and the expiry (seconds since the Unix epoch), or `None` for a token
    /// that is not three parts with a user id and a role list.
    pub(super) fn claims(&self) -> Option<(Identity, Option<u64>)> {
        let bytes = URL_SAFE_NO_PAD.decode(payload_part(&self.0)?).ok()?;
        let payload: Payload = serde_json::from_slice(&bytes).ok()?;
        let user_id = UserId::new(&payload.sub).ok()?;
        Some((Identity::new(user_id, payload.roles), payload.exp))
    }
}
