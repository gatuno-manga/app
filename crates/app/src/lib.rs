//! The app crate: everything that spans the features (destinations, lock state,
//! bootstrap, sign-out, server change, recovery, wiring).
//!
//! One module per flow, each filled by its own task. A stub: no behaviour yet.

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

/// The app object, built once by `gatuno-ffi` after the domain tier.
#[derive(Debug)]
pub struct App {}

impl App {
    /// Builds the object. It takes no input until the app-crate tasks give it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::App;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", App::build()), "App");
    }
}
