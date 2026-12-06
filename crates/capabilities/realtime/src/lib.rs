//! The realtime capability crate: the MQTT client and the live-sync status.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The realtime capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Realtime {}

impl Realtime {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Realtime;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Realtime::build()), "Realtime");
    }
}
