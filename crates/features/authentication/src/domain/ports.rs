//! The port the screens send through. The tokens of an answer never cross it: an answer comes
//! back as a [`Landing`], which stores them when it is told to.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use crate::domain::{Account, Failure, Notice};

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// What a sign-in that did not fail led to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entered {
    /// The tokens are stored.
    SignedIn,
    /// The challenge is held.
    MfaRequired,
}

/// The way into the server.
pub trait Entrance: Send + Sync + fmt::Debug {
    /// Starts an attempt. A later one wins over an earlier one. It reads memory only and waits
    /// for no lock held during I/O, so the main thread may call it.
    fn begin(&self) -> Arc<dyn Attempt>;

    /// Takes the notice: the next call answers `None`. It touches memory only.
    fn take_notice(&self) -> Option<Notice>;
}

/// One submit of a form.
pub trait Attempt: Send + Sync + fmt::Debug {
    /// Creates the account. After [`Failure::NoAnswer`] it may exist or not.
    fn create<'port>(
        &'port self,
        account: &'port Account,
    ) -> PortFuture<'port, Result<(), Failure>>;

    /// Asks the server to sign in. Nothing changes until the answer lands.
    fn enter<'port>(&'port self, account: &'port Account) -> PortFuture<'port, Box<dyn Landing>>;
}

/// The answer to a sign-in, not yet applied. Dropping it drops the answer.
pub trait Landing: Send + fmt::Debug {
    /// Applies it: stores the tokens, holds the challenge, or clears the held one on a failure.
    /// Once called it runs to its end, also when the future is dropped.
    fn land(self: Box<Self>) -> PortFuture<'static, Result<Entered, Failure>>;
}
