//! The downloads domain crate: the download queue and files.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The downloads domain object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Downloads {}

impl Downloads {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Downloads;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Downloads::build()), "Downloads");
    }
}
