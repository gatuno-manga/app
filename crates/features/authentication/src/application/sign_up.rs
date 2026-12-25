//! The object of the sign-up screen.

use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::watch;
use zeroize::Zeroize as _;

use crate::application::form::{Form, Shows};
use crate::application::sealed::Sealed;
use crate::domain::{
    Account, Attempt, Entered, Entrance, Failure, SignUpInput, SignUpOutcome, SignUpState,
};

impl Shows for SignUpState {}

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
    pub fn submit(&self, mut input: SignUpInput) {
        let checked = input.check().map(Sealed::new);
        input.password.zeroize();
        input.confirmation.zeroize();
        match checked {
            Ok(account) => self.send(account),
            Err(errors) => self.form.refuse(SignUpState::invalid(errors)),
        }
    }

    fn send(&self, account: Sealed<Account>) {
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

async fn run(form: Arc<Form<SignUpState>>, attempt: Arc<dyn Attempt>, sealed: Sealed<Account>) {
    if let Err(failure) = attempt.create(sealed.get()).await {
        form.settle(SignUpState::ended(not_created(failure)));
        return;
    }
    let answer = attempt.enter(sealed.get()).await;
    if let Some(result) = form.land(|| answer.land()).await {
        form.settle(SignUpState::ended(outcome_of(result)));
    }
}

/// How a sign-up ends whose creation is not known to have worked.
const fn not_created(failure: Failure) -> SignUpOutcome {
    match failure {
        Failure::NoAnswer => SignUpOutcome::Unconfirmed,
        refused => SignUpOutcome::Failed(refused),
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
