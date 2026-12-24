//! `UniFFI` bindings of the `gatuno-app` crate.
//!
//! Empty until the crate's own task fills it: records, objects and error mapping go here and
//! in no other file.

use gatuno_app::bootstrap::{FirstSetup, Landing};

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
}

impl App {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate, landing: Landing, setup: FirstSetup) -> Self {
        Self {
            inner: gatuno_app::App::build(landing),
            gate,
            setup,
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

    /// The landing input the crate holds.
    #[cfg(test)]
    pub(crate) const fn landing(&self) -> Landing {
        self.inner.landing()
    }
}
