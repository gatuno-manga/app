//! The failures of a benchmark, counted so that it cannot report the time of a failure.
//!
//! A benchmark under `benches/` is not a test: the lints give it no `unwrap`, and a measured
//! closure cannot return early. Every result of its set-up and of the measured operation goes
//! through [`counted`], and its `main` ends with [`verdict`], which fails the process when one
//! of them was an error. The count is one per process, which is one benchmark file.

use std::fmt::Debug;
use std::sync::{Mutex, PoisonError};

use crate::TestkitError;

/// How many results failed, and the first of them.
static FAILURES: Mutex<(usize, Option<String>)> = Mutex::new((0, None));

/// The value of `result`, or `None` after recording the failure for [`verdict`].
pub fn counted<T, E: Debug>(result: Result<T, E>) -> Option<T> {
    result.map_err(|error| record(&error)).ok()
}

fn record(error: &dyn Debug) {
    let mut failures = FAILURES.lock().unwrap_or_else(PoisonError::into_inner);
    failures.0 = failures.0.saturating_add(1);
    failures.1.get_or_insert_with(|| format!("{error:?}"));
}

/// Whether every result that went through [`counted`] was a success.
///
/// # Errors
///
/// [`TestkitError::BenchFailed`] with the number of failures and the first one.
pub fn verdict() -> Result<(), TestkitError> {
    let failures = FAILURES.lock().unwrap_or_else(PoisonError::into_inner);
    match &*failures {
        (_, None) => Ok(()),
        (count, Some(first)) => Err(TestkitError::BenchFailed {
            failures: *count,
            first: first.clone(),
        }),
    }
}
