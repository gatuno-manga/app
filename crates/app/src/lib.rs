//! The app crate: everything that spans the features (destinations, lock state,
//! bootstrap, sign-out, server change, recovery, wiring).
//!
//! One module per flow, each filled by its own task.

pub mod bootstrap;
pub mod config;
pub mod destinations;
pub mod global_state;
pub mod lock_state;
pub mod navigation;
pub mod recovery;
pub mod server_change_commit;
pub mod server_change_prepare;
pub mod sign_out;
pub mod wiring;

use bootstrap::Landing;
use global_state::GlobalStates;
use navigation::Navigation;

/// The app object, built once by `gatuno-ffi` after the domain tier.
#[derive(Debug)]
pub struct App {
    landing: Landing,
    navigation: Navigation,
    global_states: GlobalStates,
}

impl App {
    /// Builds the object. It holds the landing input of the bootstrap entry in memory for the
    /// process (case (d) of #551).
    #[must_use]
    pub const fn build(
        landing: Landing,
        navigation: Navigation,
        global_states: GlobalStates,
    ) -> Self {
        Self {
            landing,
            navigation,
            global_states,
        }
    }

    /// The navigation object: `open`, the sign-in commands and the state (#551).
    #[must_use]
    pub const fn navigation(&self) -> &Navigation {
        &self.navigation
    }

    /// The global states: offline, fatal error and the default settings detail (#571).
    #[must_use]
    pub const fn global_states(&self) -> &GlobalStates {
        &self.global_states
    }

    /// The landing input this process started with.
    #[must_use]
    pub const fn landing(&self) -> Landing {
        self.landing
    }
}
