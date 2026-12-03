//! Pure value objects and common ports shared by every Gatuno crate.
//!
//! This crate has no I/O dependencies. Domain layers may import only this
//! crate and the standard library.

mod feature;

pub use crate::feature::{
    Feature, FeatureName, FeatureNameError, StubFeature, WipeError, wipe_all,
};
