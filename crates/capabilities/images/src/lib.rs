//! The images capability crate: authenticated image loading and caching.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The images capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Images {}

impl Images {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Images;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Images::build()), "Images");
    }
}
