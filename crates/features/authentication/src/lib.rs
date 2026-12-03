//! The authentication feature slice.
//!
//! Other slices never depend on this crate; the `ffi` crate wires it.

pub mod adapters;
pub mod application;
pub mod domain;

use gatuno_core::{FeatureName, FeatureNameError, StubFeature};

/// Registers this feature with the `ffi` crate. A placeholder until the feature has behaviour.
///
/// # Errors
///
/// Returns [`FeatureNameError`] only if the crate name stops being kebab-case.
pub fn feature() -> Result<StubFeature, FeatureNameError> {
    FeatureName::new("authentication").map(StubFeature::new)
}

#[cfg(test)]
mod tests {
    use gatuno_core::Feature;

    #[test]
    fn registers_under_its_directory_name() {
        let feature = super::feature().unwrap();
        assert_eq!(feature.name().as_str(), "authentication");
        assert_eq!(feature.wipe(), Ok(()));
    }
}
