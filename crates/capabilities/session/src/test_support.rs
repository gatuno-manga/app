//! The test constructor (#591). Compiled only with the `test-support` feature.

use std::sync::Arc;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use gatuno_core::{ServerOrigin, UserId};
use tokio::runtime::Handle;

use crate::refresh::{Clock, RefreshOutcome, RefreshPort};
use crate::secret_store::SecretStore;
use crate::session::{Session, SessionError, SessionWiring};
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

/// The origin, the refresh port and the clock a test gives the session.
#[derive(Debug)]
pub struct TestWiring {
    origin: ServerOrigin,
    port: Arc<dyn RefreshPort>,
    clock: Arc<dyn Clock>,
    schedule: Option<Handle>,
}

impl TestWiring {
    /// Groups the three.
    #[must_use]
    pub fn new(origin: ServerOrigin, port: Arc<dyn RefreshPort>, clock: Arc<dyn Clock>) -> Self {
        Self {
            origin,
            port,
            clock,
            schedule: None,
        }
    }

    /// Runs the scheduled refresh on `runtime`, as `Session::build` does. Without this call
    /// nothing is scheduled.
    #[must_use]
    pub fn scheduled_on(mut self, runtime: &Handle) -> Self {
        self.schedule = Some(runtime.clone());
        self
    }
}

/// A port that never renews: every refresh is transient.
#[derive(Debug)]
struct IdlePort;

#[async_trait::async_trait]
impl RefreshPort for IdlePort {
    async fn refresh(&self, _origin: &ServerOrigin, _refresh_token: &Token) -> RefreshOutcome {
        RefreshOutcome::Transient
    }
}

/// A clock stuck at zero.
#[derive(Debug)]
struct StoppedClock;

impl Clock for StoppedClock {
    fn now_secs(&self) -> u64 {
        0
    }
}

impl Session {
    /// Builds a session over `store` in the chosen auth state, with a port whose refresh is
    /// always transient and a clock at zero. A signed-in session has its tokens written through
    /// the store, as after a sign-in that was saved earlier.
    ///
    /// # Errors
    /// [`SessionError`] when the store refuses the build or the write.
    pub fn with_auth_state(
        store: Arc<dyn SecretStore>,
        origin: ServerOrigin,
        auth: &TestAuth,
    ) -> Result<Self, SessionError> {
        let wiring = TestWiring::new(origin, Arc::new(IdlePort), Arc::new(StoppedClock));
        Self::with_refresh(store, auth, wiring)
    }

    /// As [`Session::with_auth_state`], with the refresh port and the clock the test scripts.
    ///
    /// # Errors
    /// [`SessionError`] when the store refuses the build or the write.
    pub fn with_refresh(
        store: Arc<dyn SecretStore>,
        auth: &TestAuth,
        wiring: TestWiring,
    ) -> Result<Self, SessionError> {
        let ports = SessionWiring {
            port: wiring.port,
            clock: wiring.clock,
        };
        let session = Self::restored(store, ports)?;
        credentials(wiring.origin, auth).map_or(Ok(()), |held| session.store_rotated(held))?;
        wiring
            .schedule
            .iter()
            .for_each(|runtime| session.start_schedule(runtime));
        Ok(session)
    }
}
