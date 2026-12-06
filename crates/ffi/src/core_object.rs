//! The `Core` object exposed to Kotlin.

/// Entry point of the Rust core. One instance lives for the whole process.
#[derive(Debug, Default, uniffi::Object)]
pub struct Core {}

#[uniffi::export]
impl Core {
    /// Creates the core.
    #[uniffi::constructor]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The version of the Rust core, the `gatuno-ffi` crate version.
    #[must_use]
    pub fn version(&self) -> String {
        env!("CARGO_PKG_VERSION").to_owned()
    }
}

// The panic probe lives in its own block because the feature gate applies to the whole
// `#[uniffi::export]` impl. It exists so an instrumented test can check that a Rust
// panic reaches Kotlin as an exception instead of aborting the process.
#[cfg(feature = "test-probes")]
#[uniffi::export]
impl Core {
    /// Unwinds with a known payload. `resume_unwind` rather than `panic!`: the
    /// workspace forbids `clippy::panic`, and unwinding is exactly what the probe checks.
    pub fn probe_panic(&self) {
        std::panic::resume_unwind(Box::new("gatuno-probe"));
    }
}

#[cfg(test)]
mod tests {
    use super::Core;

    #[test]
    fn version_is_the_crate_version() {
        assert_eq!(Core::new().version(), env!("CARGO_PKG_VERSION"));
    }

    #[cfg(feature = "test-probes")]
    #[test]
    fn probe_unwinds_with_its_payload() {
        let caught = std::panic::catch_unwind(|| Core::new().probe_panic());
        let payload = caught.err().and_then(|boxed| boxed.downcast::<&str>().ok());
        assert_eq!(payload.as_deref(), Some(&"gatuno-probe"));
    }
}
