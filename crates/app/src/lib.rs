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

/// The app object, built once by `gatuno-ffi` after the domain tier.
#[derive(Debug)]
pub struct App {
    landing: Landing,
}

impl App {
    /// Builds the object. It holds the landing input of the bootstrap entry in memory for the
    /// process (case (d) of #551).
    #[must_use]
    pub const fn build(landing: Landing) -> Self {
        Self { landing }
    }

    /// The landing input this process started with.
    #[must_use]
    pub const fn landing(&self) -> Landing {
        self.landing
    }
}

#[cfg(test)]
mod tests {
    use super::App;
    use crate::bootstrap::Landing;

    #[test]
    fn build_keeps_the_landing_input() {
        assert_eq!(App::build(Landing::SignIn).landing(), Landing::SignIn);
    }
}
