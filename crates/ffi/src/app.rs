//! `UniFFI` bindings of the `gatuno-app` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use gatuno_app::bootstrap::{FirstSetup, Landing};
use gatuno_app::recovery::Cleanup;

use crate::gate::Gate;

/// The `app` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct App {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "#551 reads the landing through it")
    )]
    inner: gatuno_app::App,
    gate: Gate,
    setup: FirstSetup,
    cleanup: Cleanup,
}

/// What the commands of the object run over.
#[derive(Debug)]
#[expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub rejects pub here: the module is private and the start code reads the item"
)]
pub(crate) struct Held {
    /// First set-up (#402).
    pub(crate) setup: FirstSetup,
    /// The shell clean-up value and its acknowledge (#552).
    pub(crate) cleanup: Cleanup,
}

impl App {
    /// Builds the object over the crate's own.
    pub(crate) fn build(gate: Gate, landing: Landing, held: Held) -> Self {
        Self {
            inner: gatuno_app::App::build(landing),
            gate,
            setup: held.setup,
            cleanup: held.cleanup,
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

    /// What the shell clean-up value and its acknowledge run over, for a command that moves it
    /// into its task.
    pub(crate) fn cleanup_handle(&self) -> Cleanup {
        self.cleanup.clone()
    }

    /// The landing input the crate holds.
    #[cfg(test)]
    pub(crate) const fn landing(&self) -> Landing {
        self.inner.landing()
    }
}
