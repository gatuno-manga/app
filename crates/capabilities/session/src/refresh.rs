//! The refresh port, its failure policy and the single-flight refresh entry.

use std::sync::{Mutex, PoisonError};

use gatuno_core::ServerOrigin;
use tokio::sync::watch;

use crate::secret_store::SecretStoreError;
use crate::session::Session;
use crate::token::Token;

/// The tokens a refresh returned.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefreshedTokens {
    /// The new access token.
    pub access: Token,
    /// The new refresh token (the api rotates it).
    pub refresh: Token,
}

/// What the refresh endpoint answered. This crate never sees a status code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshOutcome {
    /// The endpoint issued new tokens.
    Renewed(RefreshedTokens),
    /// The endpoint refused the refresh token: it answered 401, or 403 with the api's JSON
    /// error body. Only this outcome ends the session.
    Refused,
    /// The verifier refused the server's certificate. The tokens are kept, and nothing retries
    /// on its own: the same certificate would be refused again.
    Untrusted,
    /// Anything else: a timeout, a network error, a 429, a 5xx, or a 403 without the api's
    /// error body (a reverse proxy, a firewall or a captive portal). The tokens are kept.
    Transient,
}

/// The refresh request, implemented by the `http` side (#563).
///
/// `Refused` means a 401, or a 403 with the api's error body, from the refresh endpoint. Every
/// other failure is `Transient`, except a refused certificate, which is `Untrusted`.
#[async_trait::async_trait]
pub trait RefreshPort: Send + Sync + std::fmt::Debug {
    /// Exchanges `refresh_token` at the refresh endpoint of `origin`.
    async fn refresh(&self, origin: &ServerOrigin, refresh_token: &Token) -> RefreshOutcome;
}

/// The wall clock, in seconds since the Unix epoch.
pub trait Clock: Send + Sync + std::fmt::Debug {
    /// The current time.
    fn now_secs(&self) -> u64;
}

/// Why a refresh did not renew the tokens. Every caller that shared the flight gets the same one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RefreshError {
    /// The refresh failed for a reason that may pass. The tokens are kept.
    #[error("refresh failed transiently")]
    Transient,
    /// The certificate of the server was refused. The tokens are kept and the scheduled refresh
    /// does not retry on a timer: the waiting requests fail with the TLS error.
    #[error("untrusted certificate")]
    Untrusted,
    /// The refresh was refused. The session reported it ended; the app tier signs out.
    #[error("session ended")]
    SessionEnded,
    /// There was no session, or it was signed out during the refresh; the result was dropped.
    #[error("signed out")]
    SignedOut,
    /// The secret store did not accept the new tokens. The session is not ended.
    #[error("secret store failed: {0}")]
    Store(#[from] SecretStoreError),
}

type Answer = Option<Result<(), RefreshError>>;

/// The refresh in flight, if any. Callers that arrive meanwhile wait on its answer.
#[derive(Debug, Default)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and this type is not exported"
)]
pub(crate) struct Flights {
    current: Mutex<Option<watch::Receiver<Answer>>>,
}

enum Role {
    Leader(watch::Sender<Answer>),
    Follower(watch::Receiver<Answer>),
}

/// Clears the flight when the leader finishes or is dropped, so a cancelled leader never leaves
/// followers waiting on a flight nobody runs.
struct Landing<'flights>(&'flights Flights);

impl Drop for Landing<'_> {
    fn drop(&mut self) {
        self.0.slot().take();
    }
}

/// Joins the flight in the slot, or starts one when there is none.
fn claim(slot: &mut Option<watch::Receiver<Answer>>) -> Role {
    slot.clone().map_or_else(
        || {
            let (sender, receiver) = watch::channel(None);
            *slot = Some(receiver);
            Role::Leader(sender)
        },
        Role::Follower,
    )
}

impl Flights {
    fn slot(&self) -> std::sync::MutexGuard<'_, Option<watch::Receiver<Answer>>> {
        self.current.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn join(&self) -> Role {
        claim(&mut self.slot())
    }

    async fn follow(mut receiver: watch::Receiver<Answer>) -> Result<(), RefreshError> {
        let answer = receiver.wait_for(Option::is_some).await;
        answer
            .ok()
            .and_then(|answer| *answer)
            .unwrap_or(Err(RefreshError::Transient))
    }
}

impl Session {
    /// Refreshes the tokens. Concurrent callers share one refresh; the new tokens are saved
    /// before any caller returns. When a sign-in replaces the tokens during the refresh, its
    /// answer is dropped and the result is `Ok`: the session holds the tokens of the sign-in.
    ///
    /// # Errors
    /// [`RefreshError`]: `Transient` keeps the tokens, `SessionEnded` is reported through
    /// [`Session::session_ended`] and the app tier signs out, `SignedOut` when there was no
    /// session or it ended during the refresh, `Store` when the new tokens were not saved.
    pub async fn refresh(&self) -> Result<(), RefreshError> {
        match self.state().flights.join() {
            Role::Follower(receiver) => Flights::follow(receiver).await,
            Role::Leader(sender) => self.lead(sender).await,
        }
    }

    async fn lead(&self, sender: watch::Sender<Answer>) -> Result<(), RefreshError> {
        let _landing = Landing(&self.state().flights);
        let result = self.run().await;
        sender.send_replace(Some(result));
        result
    }

    async fn run(&self) -> Result<(), RefreshError> {
        let start = self.refresh_start().ok_or(RefreshError::SignedOut)?;
        let held = start.held();
        let outcome = self
            .state()
            .port
            .refresh(held.origin(), held.refresh())
            .await;
        self.refresh_finish(&start, outcome)
    }
}
