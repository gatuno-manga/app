//! The profile feature crate.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

/// The profile feature object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Profile {}

impl Profile {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Profile;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Profile::build()), "Profile");
    }
}
