use std::future::Future;

use tokio::runtime::Builder;

use crate::TestkitError;

/// Runs `future` to completion on a fresh multi-thread tokio runtime.
///
/// Tests use this instead of `#[tokio::test]`: that macro expands to
/// `#[allow(clippy::expect_used)]`, which the workspace lints forbid. The
/// fixtures that need a runtime ([`crate::HttpMock`]) must be created inside
/// the future.
///
/// # Errors
///
/// Returns [`TestkitError::IoFailure`] when the runtime cannot be built.
pub fn block_on<F: Future>(future: F) -> Result<F::Output, TestkitError> {
    let runtime = Builder::new_multi_thread().enable_all().build()?;
    Ok(runtime.block_on(future))
}
