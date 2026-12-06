//! The progress domain crate: reading progress and sync.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The progress domain object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Progress {}

impl Progress {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Progress;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Progress::build()), "Progress");
    }
}
