//! `UniFFI` bindings of the `gatuno-app` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use std::sync::Arc;

use gatuno_app::bootstrap::{FirstSetup, Landing};
use gatuno_app::global_state::GlobalStates;
use gatuno_app::lock_state::LockMachine;
use gatuno_app::navigation::Navigation;
use gatuno_app::recovery::Cleanup;
use gatuno_app::sign_out::SignOut;

use crate::gate::Gate;

/// The `app` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct App {
    inner: gatuno_app::App,
    gate: Gate,
    setup: FirstSetup,
    cleanup: Cleanup,
    sign_out: Arc<SignOut>,
}

/// What the object is built over, besides the gate.
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub rejects pub here: the module is private and start reads the type"
)]
pub(crate) struct Parts {
    /// The landing input of the bootstrap entry.
    pub(crate) landing: Landing,
    /// What first set-up runs over.
    pub(crate) setup: FirstSetup,
    /// The shell clean-up value and its acknowledge (#552).
    pub(crate) cleanup: Cleanup,
    /// The navigation object.
    pub(crate) navigation: Navigation,
    /// The sign-out sequence (#555).
    pub(crate) sign_out: Arc<SignOut>,
    /// The global states.
    pub(crate) global_states: GlobalStates,
    /// The lock state machine (#429).
    pub(crate) lock: LockMachine,
}

impl App {
    /// Builds the object over the crate's own.
    pub(crate) fn build(gate: Gate, parts: Parts) -> Self {
        Self {
            inner: gatuno_app::App::build(
                parts.landing,
                parts.navigation,
                (parts.global_states, parts.lock),
            ),
            gate,
            setup: parts.setup,
            cleanup: parts.cleanup,
            sign_out: parts.sign_out,
        }
    }

    /// The gate the commands of this object pass.
    pub(crate) const fn gate(&self) -> &Gate {
        &self.gate
    }

    /// What first set-up runs over, for a command that moves it into its task.
    pub(crate) fn first_set_up_handle(&self) -> FirstSetup {
        self.setup.clone()
    }

    /// The sign-out sequence, for a command that moves it into its task.
    pub(crate) fn sign_out_handle(&self) -> Arc<SignOut> {
        Arc::clone(&self.sign_out)
    }

    /// What the shell clean-up value and its acknowledge run over, for a command that moves it
    /// into its task.
    pub(crate) fn cleanup_handle(&self) -> Cleanup {
        self.cleanup.clone()
    }

    /// The navigation object the commands of `app_navigation.rs` call.
    pub(crate) const fn navigation(&self) -> &Navigation {
        self.inner.navigation()
    }

    /// The global states the commands of `app_global_state.rs` call.
    pub(crate) const fn global_states(&self) -> &GlobalStates {
        self.inner.global_states()
    }

    /// The lock state machine the commands of `app_lock_state.rs` call.
    pub(crate) const fn lock(&self) -> &LockMachine {
        self.inner.lock()
    }

    /// The landing input the crate holds.
    #[cfg(test)]
    pub(crate) const fn landing(&self) -> Landing {
        self.inner.landing()
    }
}
