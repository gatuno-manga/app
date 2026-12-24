//! `UniFFI` bindings of the `gatuno-account` crate: the profile summary Kotlin watches.
//!
//! Records, objects and error mapping go here and in no other file. Only the summary crosses:
//! the fetch, the uploads and the clear are for Rust crates and are not exported.

use std::sync::Arc;

use gatuno_core::ErrorCode;
use tokio::runtime::Handle;

use crate::gate::Gate;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// The `account` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Account {
    inner: Arc<gatuno_account::Account>,
    gate: Gate,
}

impl Account {
    /// Builds the object over the store, the session and the client. It runs inside the
    /// runtime of `Core`, where the task that follows the auth state is spawned.
    pub(crate) fn open(gate: Gate, wiring: gatuno_account::Wiring) -> Self {
        let inner = gatuno_account::Account::build(wiring, &Handle::current());
        Self {
            inner: Arc::new(inner),
            gate,
        }
    }

    /// The crate's object, for the sign-out sequence of the app crate.
    pub(crate) fn inner(&self) -> Arc<gatuno_account::Account> {
        Arc::clone(&self.inner)
    }
}

#[uniffi::export]
impl Account {
    /// Tells `listener` the profile summary now and then each change, until the subscription
    /// is cancelled (`stream.rs`): the guest, the signed-in user from the cache, each refresh
    /// or new avatar, and the guest again after a sign-out.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_profile_summary(
        &self,
        listener: Arc<dyn ProfileSummaryListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.inner.summary();
        self.gate.subscribe(watched, ProfileSummarySink(listener))
    }
}

/// What the profile action of a top bar shows. It holds no email, role, ban status or date.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum ProfileSummary {
    /// Nobody is signed in: the guest user.
    Guest,
    /// A user is signed in.
    SignedIn {
        /// The name to show (`USER-C2`); none until a profile of the user is known, as right
        /// after a first sign-in.
        display_name: Option<String>,
        /// The absolute URL of the avatar, or none.
        avatar_url: Option<String>,
    },
}

impl From<gatuno_account::ProfileSummary> for ProfileSummary {
    fn from(summary: gatuno_account::ProfileSummary) -> Self {
        match summary {
            gatuno_account::ProfileSummary::Guest => Self::Guest,
            gatuno_account::ProfileSummary::SignedIn {
                display_name,
                avatar_url,
            } => Self::SignedIn {
                display_name,
                avatar_url,
            },
        }
    }
}

/// Who is told the profile summary. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait ProfileSummaryListener: Send + Sync + std::fmt::Debug {
    /// The summary: the current one first, then each change.
    fn value(&self, summary: ProfileSummary) -> Result<(), ListenerFailure>;
    /// The account object is gone: no summary follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct ProfileSummarySink(Arc<dyn ProfileSummaryListener>);

impl Listener for ProfileSummarySink {
    type Value = gatuno_account::ProfileSummary;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value.into())
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

impl<T: Clone + Send + Sync + 'static> Watched for gatuno_account::Watch<T> {
    type Value = T;

    fn current(&self) -> T {
        Self::current(self)
    }

    async fn changed(&mut self) -> Option<T> {
        Self::changed(self).await
    }
}

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;
