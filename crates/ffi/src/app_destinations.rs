//! `UniFFI` bindings of the `destinations` module of the app crate, filled by #408.

use gatuno_app::destinations::Destination;

/// Binds the closed destination type of the app crate. #408 adds the variants here and there.
#[uniffi::remote(Enum)]
pub enum Destination {
    /// The home screen.
    Home,
}
