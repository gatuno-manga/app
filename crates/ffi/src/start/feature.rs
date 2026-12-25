//! The one shape of a feature's wiring (#844). Each feature implements [`Feature`] in its own
//! file under `crates/ffi/src/`, so two features that gain a use case change no common line.

use std::path::Path;

use gatuno_store::MigrationSet;

use super::{Capabilities, Domains};
use crate::gate::Gate;

/// What a feature may be built over: everything built before the features.
#[derive(Debug)]
pub struct Over<'start> {
    /// Core and capabilities.
    pub capabilities: &'start Capabilities,
    /// Domains.
    pub domains: &'start Domains,
    /// Where the reader keeps the documents it opens.
    pub documents_dir: &'start Path,
}

/// The object of a feature crate, as the start builds it.
pub trait Feature: Sized {
    /// The migration set of the feature; `None` when it owns no table.
    #[must_use]
    fn migrations() -> Option<MigrationSet> {
        None
    }

    /// Builds the object over the crate's own. It runs inside the runtime of `Core`, so
    /// `Handle::current()` is that runtime.
    fn build(gate: Gate, over: &Over<'_>) -> Self;
}
