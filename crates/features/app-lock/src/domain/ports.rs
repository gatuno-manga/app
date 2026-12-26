//! The ports over the capability crates; `preferences` is used as it is. Every current value
//! touches memory only: the page asks for them on the main thread.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use gatuno_core::UserId;

use crate::domain::{DeviceCredential, PromptOpen, ProofOutcome, ScreenLock};

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// The prompt gate of `device`, the one path from this crate to a prompt.
pub trait Prover: Send + Sync + fmt::Debug {
    /// Asks for a prompt of its own, which accepts the screen lock when `credential` allows it.
    /// While any prompt is open it answers [`ProofOutcome::Busy`] at once: the outcome of a prompt
    /// somebody else asked for proves nothing here.
    fn prove(&self, credential: DeviceCredential) -> PortFuture<'_, ProofOutcome>;
}

/// Tells that a value changed. The value itself is read from its source, so a late reader never
/// gets an old one.
pub trait Changes: Send + fmt::Debug {
    /// Waits for the next change; `None` when the source is gone.
    fn next(&mut self) -> PortFuture<'_, Option<()>>;
}

/// What the page shows of `device`.
pub trait DevicePort: Send + Sync + fmt::Debug {
    /// Whether the device can authenticate, which the shell reads again on each resume
    /// (`LOCK-C10`).
    fn screen_lock(&self) -> ScreenLock;

    /// Whether a prompt shows.
    fn prompt(&self) -> PromptOpen;

    /// The changes of both from now on.
    fn changes(&self) -> [Box<dyn Changes>; 2];
}

/// Where the app is and who uses it. Two equal moments have the same user and no time away in
/// between.
#[derive(Clone, PartialEq, Eq)]
pub struct Moment {
    /// When the app came to the front, on the boot clock; `None` while it is in the background.
    pub in_front_since: Option<Duration>,
    /// Who is signed in; `None` for a guest.
    pub user: Option<UserId>,
}

/// It leaves the user out: the text can end in a log.
impl fmt::Debug for Moment {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut text = formatter.debug_struct("Moment");
        text.field("in_front_since", &self.in_front_since);
        text.finish_non_exhaustive()
    }
}

/// What the app crate would call the scope of a proof: the visit of the app and its user.
pub trait Presence: Send + Sync + fmt::Debug {
    /// The moment now.
    fn now(&self) -> Moment;
}
