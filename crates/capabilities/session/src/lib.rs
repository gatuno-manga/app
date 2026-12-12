//! The session capability crate: tokens, the cookie jar and the auth state.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

mod secret_store;

pub use secret_store::{
    InvalidSecretName, Owner, Secret, SecretId, SecretName, SecretStore, SecretStoreError,
};

/// The session capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Session {}

impl Session {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Session;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Session::build()), "Session");
    }
}
