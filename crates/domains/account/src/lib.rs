//! The account domain crate: everything fetched from the profile endpoint.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The account domain object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Account {}

impl Account {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Account;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Account::build()), "Account");
    }
}
