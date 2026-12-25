//! The object of the sign-in screen.

use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::watch;
use zeroize::Zeroize as _;

use crate::application::form::{Form, Shows};
use crate::application::sealed::Sealed;
use crate::domain::{
    Account, Attempt, Entered, Entrance, Failure, Notice, SignInInput, SignInOutcome, SignInState,
};

impl Shows for SignInState {}

/// One sign-in screen. Dropping it closes it.
#[derive(Debug)]
pub struct SignIn {
    form: Arc<Form<SignInState>>,
    entrance: Arc<dyn Entrance>,
    runtime: Handle,
}

impl SignIn {
    /// A screen that signs in through `entrance`. It reads nothing.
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
    pub fn state(&self) -> SignInState {
        self.form.state()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<SignInState> {
        self.form.watch()
    }

    /// Checks the form and signs in (`AUTH-C1`, `AUTH-C2`). A form that breaks a rule shows its
    /// field errors and sends nothing. While a submit runs, and after the close, it does nothing.
    pub fn submit(&self, mut input: SignInInput) {
        let checked = input.check().map(Sealed::new);
        input.password.zeroize();
        match checked {
            Ok(account) => self.send(account),
            Err(errors) => self.form.refuse(SignInState::invalid(errors)),
        }
    }

    fn send(&self, account: Sealed<Account>) {
        let submit = run(Arc::clone(&self.form), self.entrance.begin(), account);
        self.form
            .start(&self.runtime, (SignInState::busy(), submit));
    }

    /// Takes what the screen tells once (`AUTH-C10`): the next call, on any sign-in screen,
    /// answers `None`. It touches memory only.
    #[must_use]
    pub fn take_notice(&self) -> Option<Notice> {
        self.entrance.take_notice()
    }

    /// Closes the object: a request still running is ended and its answer is dropped. An answer
    /// already being stored when the close comes stays stored.
    pub fn close(&self) {
        self.form.close();
    }
}

impl Drop for SignIn {
    fn drop(&mut self) {
        self.close();
    }
}

async fn run(form: Arc<Form<SignInState>>, attempt: Arc<dyn Attempt>, sealed: Sealed<Account>) {
    let answer = attempt.enter(sealed.get()).await;
    if let Some(result) = form.land(|| answer.land()).await {
        form.settle(SignInState::ended(outcome_of(result)));
    }
}

const fn outcome_of(result: Result<Entered, Failure>) -> SignInOutcome {
    match result {
        Ok(Entered::SignedIn) => SignInOutcome::SignedIn,
        Ok(Entered::MfaRequired) => SignInOutcome::MfaRequired,
        Err(failure) => SignInOutcome::Failed(failure),
    }
}
