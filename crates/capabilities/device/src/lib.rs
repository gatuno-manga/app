//! The device capability crate: the biometric prompt port and the gate.
//!
//! A stub: it holds no behaviour yet. The task that owns this crate fills it.

/// The device capability object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Device {}

impl Device {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Device;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Device::build()), "Device");
    }
}
