//! The preferences domain crate: the kept settings file and typed watchable values.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The preferences domain object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Preferences {}

impl Preferences {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Preferences;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Preferences::build()), "Preferences");
    }
}
