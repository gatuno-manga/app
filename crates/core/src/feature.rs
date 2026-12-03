//! The registration contract every feature crate implements.
//!
//! The `ffi` crate holds the one fixed list of features and builds it from
//! each crate's `feature()` function, so filling in a feature edits only that
//! feature's crate (#331 decision 2).

use std::fmt;

use thiserror::Error;

/// Why a [`FeatureName`] was refused.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum FeatureNameError {
    /// The name is empty.
    #[error("a feature name must not be empty")]
    Empty,
    /// The name is not lowercase kebab-case (`a-z`, `0-9`, single hyphens inside).
    #[error("feature name `{0}` is not lowercase kebab-case")]
    NotKebabCase(String),
}

/// The identity of a feature: lowercase kebab-case, equal to its directory name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FeatureName(String);

impl FeatureName {
    /// Validates and wraps a feature name.
    ///
    /// # Errors
    ///
    /// Returns [`FeatureNameError`] when the name is empty or not kebab-case.
    pub fn new(name: &str) -> Result<Self, FeatureNameError> {
        match name {
            "" => Err(FeatureNameError::Empty),
            _ if !is_kebab_case(name) => Err(FeatureNameError::NotKebabCase(name.to_owned())),
            _ => Ok(Self(name.to_owned())),
        }
    }

    /// The name as text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for FeatureName {
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        out.write_str(&self.0)
    }
}

fn is_kebab_case(name: &str) -> bool {
    let valid_chars = name
        .chars()
        .all(|chr| chr.is_ascii_lowercase() || chr.is_ascii_digit() || chr == '-');
    valid_chars && !name.starts_with('-') && !name.ends_with('-') && !name.contains("--")
}

/// A wipe that did not complete.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[error("feature `{feature}` failed to wipe: {reason}")]
pub struct WipeError {
    feature: FeatureName,
    reason: String,
}

impl WipeError {
    /// Records that `feature` could not wipe its data, with a human-readable reason.
    #[must_use]
    pub const fn new(feature: FeatureName, reason: String) -> Self {
        Self { feature, reason }
    }

    /// The feature whose wipe failed.
    #[must_use]
    pub const fn feature(&self) -> &FeatureName {
        &self.feature
    }
}

/// What the `ffi` registrar needs from a feature crate.
///
/// `Send + Sync + Debug` because the registrar lives inside the `UniFFI` `Core`
/// object, which is shared across threads.
pub trait Feature: Send + Sync + fmt::Debug {
    /// The feature's identity.
    fn name(&self) -> &FeatureName;

    /// Deletes everything this feature stored for the signed-in account.
    ///
    /// # Errors
    ///
    /// Returns [`WipeError`] when some data could not be deleted.
    fn wipe(&self) -> Result<(), WipeError>;
}

/// Placeholder every feature crate returns until it has real behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StubFeature {
    name: FeatureName,
}

impl StubFeature {
    /// A stub that owns nothing, so its wipe always succeeds.
    #[must_use]
    pub const fn new(name: FeatureName) -> Self {
        Self { name }
    }
}

impl Feature for StubFeature {
    fn name(&self) -> &FeatureName {
        &self.name
    }

    fn wipe(&self) -> Result<(), WipeError> {
        Ok(())
    }
}

/// Wipes every feature, continuing past failures, and reports the first error.
///
/// # Errors
///
/// Returns the first [`WipeError`] once every feature has been tried.
pub fn wipe_all(features: &[Box<dyn Feature>]) -> Result<(), WipeError> {
    // `reduce` drains the iterator, so every feature is wiped even after a failure.
    features
        .iter()
        .filter_map(|feature| feature.wipe().err())
        .reduce(|first, _later| first)
        .map_or(Ok(()), Err)
}

/// Test double: counts wipes and optionally fails them.
#[cfg(test)]
#[derive(Debug)]
struct Counting {
    name: FeatureName,
    fail: Option<&'static str>,
    calls: &'static std::sync::atomic::AtomicUsize,
}

#[cfg(test)]
impl Feature for Counting {
    fn name(&self) -> &FeatureName {
        &self.name
    }

    fn wipe(&self) -> Result<(), WipeError> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let failure = self
            .fail
            .map(|reason| WipeError::new(self.name.clone(), reason.to_owned()));
        failure.map_or(Ok(()), Err)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use crate::feature::{Counting, Feature, FeatureName, FeatureNameError, StubFeature, wipe_all};

    static CALLS: AtomicUsize = AtomicUsize::new(0);

    fn name(text: &str) -> FeatureName {
        FeatureName::new(text).unwrap()
    }

    fn counting(text: &str, fail: Option<&'static str>) -> Box<dyn Feature> {
        Box::new(Counting {
            name: name(text),
            fail,
            calls: &CALLS,
        })
    }

    fn assert_rejected(bad: &str) {
        assert_eq!(
            FeatureName::new(bad),
            Err(FeatureNameError::NotKebabCase(bad.to_owned())),
            "{bad}"
        );
    }

    #[test]
    fn accepts_kebab_case() {
        assert_eq!(name("app-lock").as_str(), "app-lock");
        assert_eq!(name("books2").to_string(), "books2");
    }

    #[test]
    fn rejects_empty_names() {
        assert_eq!(FeatureName::new(""), Err(FeatureNameError::Empty));
    }

    #[test]
    fn rejects_malformed_names() {
        ["Books", "-books", "books-", "a--b", "a_b", "a b"]
            .into_iter()
            .for_each(assert_rejected);
    }

    #[test]
    fn a_stub_wipes_cleanly() {
        let stub = StubFeature::new(name("home"));
        assert_eq!(stub.name().as_str(), "home");
        assert_eq!(stub.wipe(), Ok(()));
    }

    #[test]
    fn wipe_all_runs_every_feature_and_reports_the_first_error() {
        let features = vec![
            counting("one", None),
            counting("two", Some("first")),
            counting("three", Some("second")),
            counting("four", None),
        ];
        let error = wipe_all(&features).unwrap_err();
        assert_eq!(CALLS.load(Ordering::SeqCst), 4);
        assert_eq!(error.feature().as_str(), "two");
        assert!(error.to_string().contains("first"));
    }

    #[test]
    fn wipe_all_of_nothing_is_ok() {
        assert_eq!(wipe_all(&[]), Ok(()));
    }
}
