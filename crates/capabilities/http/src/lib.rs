//! The http capability crate: the HTTP client and the base URL.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The http capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Http {}

impl Http {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Http;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Http::build()), "Http");
    }
}
