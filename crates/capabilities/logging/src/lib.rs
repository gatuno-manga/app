//! The logging capability crate: the log sink.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The logging capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Logging {}

impl Logging {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Logging;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Logging::build()), "Logging");
    }
}
