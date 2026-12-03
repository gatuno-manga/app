//! The `Core` object exposed to Kotlin.

use gatuno_core::{Feature, FeatureNameError};

use crate::registry;

/// Why the core could not start.
#[derive(Debug, thiserror::Error, uniffi::Error)]
#[uniffi(flat_error)]
pub enum CoreError {
    /// A feature crate registered a name that is not kebab-case.
    #[error("invalid feature registration: {0}")]
    InvalidFeature(#[from] FeatureNameError),
}

/// Entry point of the Rust core. One instance lives for the whole process.
#[derive(Debug, uniffi::Object)]
pub struct Core {
    features: Vec<Box<dyn Feature>>,
}

#[uniffi::export]
impl Core {
    /// Creates the core and registers every feature.
    ///
    /// # Errors
    ///
    /// Returns [`CoreError`] when a feature registers an invalid name.
    #[uniffi::constructor]
    pub fn new() -> Result<Self, CoreError> {
        Ok(Self {
            features: registry::all()?,
        })
    }

    /// The names of the registered features, in directory-name order.
    #[must_use]
    pub fn features(&self) -> Vec<String> {
        self.features
            .iter()
            .map(|feature| feature.name().to_string())
            .collect()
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
    fn lists_the_registered_features() {
        let names = Core::new().unwrap().features();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
        assert_eq!(names.len(), 13);
    }

    #[test]
    fn version_is_the_crate_version() {
        assert_eq!(Core::new().unwrap().version(), env!("CARGO_PKG_VERSION"));
    }

    #[cfg(feature = "test-probes")]
    #[test]
    fn probe_unwinds_with_its_payload() {
        let caught = std::panic::catch_unwind(|| Core::new().unwrap().probe_panic());
        let payload = caught.err().and_then(|boxed| boxed.downcast::<&str>().ok());
        assert_eq!(payload.as_deref(), Some(&"gatuno-probe"));
    }
}
