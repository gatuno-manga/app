//! The object of the sign-up screen.

use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::watch;

use crate::application::form::Form;
use crate::domain::{
    Account, Attempt, Entered, Entrance, Failure, SignUpInput, SignUpOutcome, SignUpState,
};

/// One sign-up screen. Dropping it closes it.
#[derive(Debug)]
pub struct SignUp {
    form: Arc<Form<SignUpState>>,
    entrance: Arc<dyn Entrance>,
    runtime: Handle,
}

impl SignUp {
    /// A screen that signs up through `entrance`. It reads nothing.
    #[must_use]
    pub fn open(entrance: Arc<dyn Entrance>, runtime: Handle) -> Self {
        Self {
            form: Arc::new(Form::new()),
            entrance,
            runtime,
        }
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> SignUpState {
        self.form.state()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<SignUpState> {
        self.form.watch()
    }

    /// Checks the form, creates the account and signs in with the same values (`AUTH-C3`,
    /// `AUTH-C4`). A form that breaks a rule shows its field errors and sends nothing. While a
    /// submit runs, and after the close, it does nothing.
    pub fn submit(&self, input: SignUpInput) {
        match input.check() {
            Ok(account) => self.send(account),
            Err(errors) => self.form.refuse(SignUpState::invalid(errors)),
        }
    }

    fn send(&self, account: Account) {
        let submit = run(Arc::clone(&self.form), self.entrance.begin(), account);
        self.form
            .start(&self.runtime, (SignUpState::busy(), submit));
    }

    /// Closes the object: a request still running is ended and its answer is dropped. An account
    /// the server already created stays, and an answer already being stored stays stored.
    pub fn close(&self) {
        self.form.close();
    }
}

impl Drop for SignUp {
    fn drop(&mut self) {
        self.close();
    }
}

async fn run(form: Arc<Form<SignUpState>>, attempt: Arc<dyn Attempt>, account: Account) {
    if let Err(failure) = attempt.create(&account).await {
        form.settle(SignUpState::ended(SignUpOutcome::Failed(failure)));
        return;
    }
    let answer = attempt.enter(&account).await;
    if let Some(result) = form.land(answer).await {
        form.settle(SignUpState::ended(outcome_of(result)));
    }
}

/// How the sign-in after the creation ended.
const fn outcome_of(result: Result<Entered, Failure>) -> SignUpOutcome {
    match result {
        Ok(Entered::SignedIn) => SignUpOutcome::SignedIn,
        Ok(Entered::MfaRequired) => SignUpOutcome::MfaRequired,
        Err(failure) => SignUpOutcome::AccountCreated(failure),
    }
}
