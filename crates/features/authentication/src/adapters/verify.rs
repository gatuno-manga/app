//! The port of the challenge screen over `http`: a code goes out with the pending token, and the
//! answer is handed to the [`Desk`].

use std::sync::Arc;

use gatuno_core::ErrorCode;
use gatuno_http::{Http, endpoint};
use gatuno_session::{Credentials, Token};

use crate::adapters::desk::{Desk, Stamp};
use crate::adapters::factor_wire::{login_body, login_in};
use crate::adapters::limits::{bounded, origin_of};
use crate::adapters::wire::failure_of;
use crate::domain::{
    ChallengeFailure, Challenges, Code, Failure, PendingChallenge, PortFuture, Verdict,
};

/// The pending challenge of a [`Desk`], verified by the server of `http`.
#[derive(Debug, Clone)]
pub struct ServerChallenges {
    http: Arc<Http>,
    desk: Arc<Desk>,
}

impl ServerChallenges {
    /// The challenges `desk` holds.
    #[must_use]
    pub const fn new(http: Arc<Http>, desk: Arc<Desk>) -> Self {
        Self { http, desk }
    }
}

impl Challenges for ServerChallenges {
    fn current(&self) -> Result<Arc<dyn PendingChallenge>, ChallengeFailure> {
        Ok(Arc::new(HeldChallenge {
            number: self.desk.challenge_number()?,
            parts: self.clone(),
        }))
    }
}

/// The challenge the attempt `number` got. The token stays on the desk.
#[derive(Debug)]
struct HeldChallenge {
    number: u64,
    parts: ServerChallenges,
}

type Verified = Result<Credentials, ChallengeFailure>;

impl HeldChallenge {
    /// The answer to one verify, and the attempt it belongs to: a new one, under the session the
    /// challenge was asked under. The error is a challenge that is gone, with nothing sent.
    async fn ask(&self, code: &Code) -> Result<(Stamp, Verified), ChallengeFailure> {
        let claim = self.parts.desk.claim(self.number)?;
        let stamp = Stamp {
            number: self.parts.desk.begin(),
            scope: claim.scope,
        };
        Ok((stamp, self.send(&claim.token, code).await))
    }

    async fn send(&self, token: &Token, code: &Code) -> Verified {
        let http = &self.parts.http;
        let origin = origin_of(http).map_err(ChallengeFailure::Other)?;
        let body = login_body(token, code).map_err(ChallengeFailure::Other)?;
        let request = bounded(http.post(endpoint::MFA_VERIFY_LOGIN).body(body));
        let sent = request.send().await.map_err(failure_of);
        login_in(sent.map_err(ChallengeFailure::Other)?, origin)
    }

    async fn verdict(&self, code: &Code) -> Box<dyn Verdict> {
        Box::new(Answered {
            desk: Arc::clone(&self.parts.desk),
            number: self.number,
            asked: self.ask(code).await,
        })
    }
}

impl PendingChallenge for HeldChallenge {
    fn verify<'port>(&'port self, code: &'port Code) -> PortFuture<'port, Box<dyn Verdict>> {
        Box::pin(self.verdict(code))
    }

    fn forget(&self) {
        self.parts.desk.forget(self.number);
    }
}

/// An answer on its way to the desk.
#[derive(Debug)]
struct Answered {
    desk: Arc<Desk>,
    number: u64,
    asked: Result<(Stamp, Verified), ChallengeFailure>,
}

impl Answered {
    fn apply(self) -> Result<(), ChallengeFailure> {
        let (stamp, answer) = self.asked?;
        self.desk.land_verified(&stamp, (self.number, answer))
    }
}

impl Verdict for Answered {
    fn land(self: Box<Self>) -> PortFuture<'static, Result<(), ChallengeFailure>> {
        Box::pin(land(*self))
    }
}

/// The secret store answers synchronously, so the landing runs where it may block.
async fn land(answered: Answered) -> Result<(), ChallengeFailure> {
    let landing = tokio::task::spawn_blocking(move || answered.apply());
    let lost = Failure::Failed(ErrorCode::Transient);
    landing.await.unwrap_or(Err(ChallengeFailure::Other(lost)))
}
