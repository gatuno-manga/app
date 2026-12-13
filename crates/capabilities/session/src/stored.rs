//! The bytes of the two persisted entries, and the in-memory forms they are read into.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use gatuno_core::ServerOrigin;
use serde::{Deserialize, Serialize};

use crate::Secret;
use crate::token::Token;

/// The tokens and the origin that issued them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Credentials {
    origin: ServerOrigin,
    access: Token,
    refresh: Token,
}

impl Credentials {
    /// Groups the tokens of one sign-in with the origin that issued them.
    #[must_use]
    pub const fn new(origin: ServerOrigin, access: Token, refresh: Token) -> Self {
        Self {
            origin,
            access,
            refresh,
        }
    }

    /// The origin that issued the tokens.
    #[must_use]
    pub const fn origin(&self) -> &ServerOrigin {
        &self.origin
    }

    /// The access token.
    #[must_use]
    pub const fn access(&self) -> &Token {
        &self.access
    }

    /// The refresh token.
    #[must_use]
    pub const fn refresh(&self) -> &Token {
        &self.refresh
    }

    pub(super) fn encode(&self) -> Option<Secret> {
        let bytes = serde_json::to_vec(&TokensOut {
            origin: self.origin.as_str(),
            access: self.access.expose(),
            refresh: self.refresh.expose(),
        })
        .ok()?;
        Some(Secret::new(bytes))
    }

    /// `None` when the bytes are not what `encode` wrote.
    pub(super) fn decode(secret: &Secret) -> Option<Self> {
        let stored: TokensIn = serde_json::from_slice(secret.expose()).ok()?;
        Some(Self::new(
            ServerOrigin::new(&stored.origin).ok()?,
            Token::new(stored.access),
            Token::new(stored.refresh),
        ))
    }
}

/// The cookie jar and the origin that set it.
#[derive(Debug, Clone)]
pub struct Cookies {
    origin: ServerOrigin,
    jar: Secret,
}

impl Cookies {
    /// Groups a serialised jar with the origin that set it.
    #[must_use]
    pub const fn new(origin: ServerOrigin, jar: Secret) -> Self {
        Self { origin, jar }
    }

    /// The origin that set the cookies.
    #[must_use]
    pub const fn origin(&self) -> &ServerOrigin {
        &self.origin
    }

    /// The jar, as the HTTP crate serialised it.
    #[must_use]
    pub const fn jar(&self) -> &Secret {
        &self.jar
    }

    pub(super) fn encode(&self) -> Option<Secret> {
        let bytes = serde_json::to_vec(&CookiesOut {
            origin: self.origin.as_str(),
            jar: STANDARD.encode(self.jar.expose()),
        })
        .ok()?;
        Some(Secret::new(bytes))
    }

    pub(super) fn decode(secret: &Secret) -> Option<Self> {
        let stored: CookiesIn = serde_json::from_slice(secret.expose()).ok()?;
        Some(Self::new(
            ServerOrigin::new(&stored.origin).ok()?,
            Secret::new(STANDARD.decode(stored.jar).ok()?),
        ))
    }
}

#[derive(Serialize)]
struct TokensOut<'text> {
    origin: &'text str,
    access: &'text str,
    refresh: &'text str,
}

#[derive(Deserialize)]
struct TokensIn {
    origin: String,
    access: String,
    refresh: String,
}

#[derive(Serialize)]
struct CookiesOut<'text> {
    origin: &'text str,
    jar: String,
}

#[derive(Deserialize)]
struct CookiesIn {
    origin: String,
    jar: String,
}
