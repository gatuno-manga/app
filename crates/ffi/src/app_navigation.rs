//! `UniFFI` bindings of the `navigation` module of the app crate (#551): the three commands
//! (`open`, "signed in", "sign-in closed"), the answer type of "signed in" and the watchable
//! state.
//!
//! The commands are exports of the `app` object and call the crate's [`Navigation`]; this file
//! holds no logic. The commands are not async and answer from values in memory. No variant or
//! field is named like a Kotlin standard type (`List`, `Map`, `Set`, `Result`, `Error`): the
//! generated code would shadow it.

use std::sync::Arc;

use gatuno_app::destinations::{Destination, ReturnTarget};
use gatuno_app::navigation::{
    Cover, CoverBasis, NavigationState, ServerChange, SignedInAnswer, Standing, StartDestination,
    Watch,
};
use gatuno_core::ErrorCode;
use gatuno_device::Lifecycle;

use crate::app::App;
use crate::stream::{Listener, ListenerFailure, Subscription, Watched};

/// Where the app starts.
#[uniffi::remote(Enum)]
pub enum StartDestination {
    /// First set-up: no server address is saved.
    Welcome,
    /// Home.
    Home,
    /// Home with the sign-in screen above it.
    HomeWithSignIn,
}

/// Which lifecycle change the cover takes into account.
#[uniffi::remote(Enum)]
pub enum CoverBasis {
    /// The lock is off: no lifecycle change brings the cover.
    LockOff,
    /// The lock is on and no lifecycle change was handled yet.
    Unsettled,
    /// The lock is on, and this change and all before it were handled.
    AsOf {
        /// The change.
        lifecycle: Lifecycle,
    },
}

/// Whether the lock covers every destination.
#[uniffi::remote(Enum)]
pub enum Cover {
    /// Nothing covers the destinations.
    Clear,
    /// The locked cover shows.
    Locked,
}

/// The auth state as navigation reads it.
#[uniffi::remote(Enum)]
pub enum Standing {
    /// A user is signed in.
    SignedIn,
    /// No user is signed in.
    SignedOut {
        /// The destination to land on: the settings hub.
        landing: Destination,
    },
}

/// The changing-server redirect.
#[uniffi::remote(Enum)]
pub enum ServerChange {
    /// No server change is running.
    Idle,
    /// A confirmed server change is running.
    Changing,
}

/// What the shell reads to know where the app must be.
#[uniffi::remote(Record)]
pub struct NavigationState {
    /// The start destination.
    pub start: StartDestination,
    /// The cover over every destination.
    pub cover: Cover,
    /// What the cover takes into account; the two change together.
    pub cover_basis: CoverBasis,
    /// The auth state, with the landing of a signed-out user.
    pub standing: Standing,
    /// The changing-server redirect.
    pub server_change: ServerChange,
}

/// What the "signed in" command answers.
#[uniffi::remote(Enum)]
pub enum SignedInAnswer {
    /// Remove every authentication screen above the stack and push the destination in their
    /// place.
    ReplaceAuthenticationWith {
        /// The destination, as the guard allows it.
        destination: Destination,
    },
    /// Remove the authentication screens and show what was under them.
    CloseAuthentication,
}

#[uniffi::export]
impl App {
    /// The destination to push for `asked`: the asked one, the error destination, home for
    /// welcome after first set-up, or sign-in with the asked destination as the return target.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn open(&self, asked: &Destination) -> Result<Destination, ErrorCode> {
        let gate = self.gate();
        gate.enter()?;
        Ok(self.navigation().open(asked))
    }

    /// A sign-in, sign-up or MFA challenge screen reported a success: replace the authentication
    /// screens with the return target, or close them when there is none.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI hands an optional record over as an owned value"
    )]
    pub fn signed_in(&self, return_to: Option<ReturnTarget>) -> Result<SignedInAnswer, ErrorCode> {
        let gate = self.gate();
        gate.enter()?;
        Ok(self.navigation().signed_in(return_to.as_ref()))
    }

    /// The shell removed the sign-in screen that the start value put on the stack.
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn sign_in_closed(&self) -> Result<(), ErrorCode> {
        let gate = self.gate();
        gate.enter()?;
        self.navigation().sign_in_closed();
        Ok(())
    }

    /// Tells `listener` the navigation state now and then each change, until the subscription is
    /// cancelled (`stream.rs`).
    ///
    /// # Errors
    ///
    /// The code of the gate, when the core refuses every command.
    pub fn subscribe_navigation(
        &self,
        listener: Arc<dyn NavigationListener>,
    ) -> Result<Arc<Subscription>, ErrorCode> {
        let watched = self.navigation().state();
        let gate = self.gate();
        gate.subscribe(watched, NavigationSink(listener))
    }
}

/// Who is told the navigation state. A call returns at once and never calls the accessor of
/// `Core`.
#[uniffi::export(with_foreign)]
pub trait NavigationListener: Send + Sync + std::fmt::Debug {
    /// The state: the current one first, then each change.
    fn value(&self, state: NavigationState) -> Result<(), ListenerFailure>;
    /// The navigation is gone: no state follows.
    fn closed(&self) -> Result<(), ListenerFailure>;
}

/// The bridge's listener over the interface Kotlin implements.
struct NavigationSink(Arc<dyn NavigationListener>);

impl Listener for NavigationSink {
    type Value = NavigationState;

    fn value(&self, value: Self::Value) -> Result<(), ListenerFailure> {
        self.0.value(value)
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.0.closed()
    }
}

impl<T: Clone + Send + Sync + 'static> Watched for Watch<T> {
    type Value = T;

    fn current(&self) -> T {
        Self::current(self)
    }

    async fn changed(&mut self) -> Option<T> {
        Self::changed(self).await
    }
}
