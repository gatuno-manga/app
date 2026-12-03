//! The fixed list of features the core registers.
//!
//! Every feature crate exposes `feature()`; this file refers to each only through
//! that function, so filling a stub edits that crate alone.

use gatuno_core::{Feature, FeatureNameError};

/// Builds every feature, in directory-name order.
///
/// # Errors
///
/// Returns [`FeatureNameError`] when a feature crate registers an invalid name.
pub fn all() -> Result<Vec<Box<dyn Feature>>, FeatureNameError> {
    Ok(vec![
        Box::new(gatuno_app_lock::feature()?),
        Box::new(gatuno_authentication::feature()?),
        Box::new(gatuno_book_requests::feature()?),
        Box::new(gatuno_books::feature()?),
        Box::new(gatuno_certificates::feature()?),
        Box::new(gatuno_downloads::feature()?),
        Box::new(gatuno_home::feature()?),
        Box::new(gatuno_library::feature()?),
        Box::new(gatuno_reading::feature()?),
        Box::new(gatuno_settings::feature()?),
        Box::new(gatuno_sync::feature()?),
        Box::new(gatuno_users::feature()?),
        Box::new(gatuno_welcome::feature()?),
    ])
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::path::Path;

    use super::all;

    /// Directories of `relative` that hold `manifest`, as Gradle and Cargo count modules.
    fn dir_names(relative: &str, manifest: &str) -> BTreeSet<String> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(relative);
        std::fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap())
            .filter(|entry| entry.path().join(manifest).is_file())
            .map(|entry| entry.file_name().into_string().unwrap())
            .collect()
    }

    fn registered() -> BTreeSet<String> {
        all()
            .unwrap()
            .iter()
            .map(|feature| feature.name().to_string())
            .collect()
    }

    #[test]
    fn registers_thirteen_unique_features() {
        let names = all().unwrap();
        assert_eq!(names.len(), 13);
        assert_eq!(registered().len(), 13);
    }

    #[test]
    fn registrar_matches_the_rust_feature_crates() {
        assert_eq!(registered(), dir_names("crates/features", "Cargo.toml"));
    }

    // Kotlin picks up new feature directories on its own; Rust needs the registrar edit.
    // This keeps the two stacks from drifting apart (#348).
    #[test]
    fn rust_and_kotlin_feature_sets_agree() {
        assert_eq!(
            dir_names("crates/features", "Cargo.toml"),
            dir_names("android-native/features", "build.gradle.kts")
        );
    }
}
