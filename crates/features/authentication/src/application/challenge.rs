//! The object of the challenge screen.

use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::watch;
use zeroize::Zeroizing;

use crate::application::form::{Form, Shows};
use crate::application::sealed::Sealed;
use crate::domain::{
    ChallengeFailure, ChallengeOutcome, ChallengeState, Challenges, Code, PendingChallenge,
};

impl Shows for ChallengeState {
    fn is_over(&self) -> bool {
        self.is_over()
    }
}

/// One challenge screen, for the challenge that was pending when it was opened. Dropping it
/// closes it.
#[derive(Debug)]
pub struct MfaChallenge {
    form: Arc<Form<ChallengeState>>,
    pending: Option<Arc<dyn PendingChallenge>>,
    runtime: Handle,
}

impl MfaChallenge {
    /// A screen for the challenge that is pending now. With none, its first state says so.
    #[must_use]
    pub fn open(challenges: &dyn Challenges, runtime: Handle) -> Self {
        let current = challenges.current();
        let first = current.as_ref().err().copied().map(failed);
        Self {
            form: Arc::new(Form::starting_at(first.unwrap_or_default())),
            pending: current.ok(),
            runtime,
        }
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> ChallengeState {
        self.form.state()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<ChallengeState> {
        self.form.watch()
    }

    /// Trims and checks the code and signs in with it (`AUTH-C9`). An empty or malformed code is
    /// a field error and is not sent. It does nothing while a verify runs, after the close, and
    /// once the challenge is over, so the state that says so stays.
    pub fn verify(&self, typed: String) {
        let typed = Zeroizing::new(typed);
        self.pending
            .iter()
            .for_each(|pending| self.send(Arc::clone(pending), &typed));
    }

    fn send(&self, pending: Arc<dyn PendingChallenge>, typed: &str) {
        match Code::check(typed).map(Sealed::new) {
            Ok(code) => self.ask(pending, code),
            Err(error) => self.form.refuse(ChallengeState::invalid(error)),
        }
    }

    fn ask(&self, pending: Arc<dyn PendingChallenge>, code: Sealed<Code>) {
        let verify = run(Arc::clone(&self.form), pending, code);
        self.form
            .start(&self.runtime, (ChallengeState::busy(), verify));
    }

    /// Closes the object and clears its challenge: a verify still running is ended and its
    /// answer is dropped. Tokens already being stored when the close comes stay stored. A
    /// challenge that came after this one is not touched.
    pub fn close(&self) {
        self.form.close();
        self.pending.iter().for_each(|pending| pending.forget());
    }
}

impl Drop for MfaChallenge {
    fn drop(&mut self) {
        self.close();
    }
}

async fn run(
    form: Arc<Form<ChallengeState>>,
    pending: Arc<dyn PendingChallenge>,
    code: Sealed<Code>,
) {
    let verdict = pending.verify(code.get()).await;
    drop(code);
    if let Some(result) = form.land(|| verdict.land()).await {
        form.settle(result.map_or_else(failed, |()| signed_in()));
    }
}

fn signed_in() -> ChallengeState {
    ChallengeState::ended(ChallengeOutcome::SignedIn)
}

fn failed(failure: ChallengeFailure) -> ChallengeState {
    ChallengeState::ended(ChallengeOutcome::Failed(failure))
}
