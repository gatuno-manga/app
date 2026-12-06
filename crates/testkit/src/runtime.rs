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

/// Runs `future` to completion on a current-thread tokio runtime whose clock is
/// paused from the start.
///
/// Whenever the runtime is idle the clock jumps to the next timer, so a sleep of
/// an hour completes at once; [`crate::time::advance`] moves it by an exact
/// duration. Do not combine it with [`crate::HttpMock`] or [`crate::MqttBroker`]:
/// real sockets look idle to the runtime and a timeout can fire early. Use an
/// injected clock or a fake transport instead.
///
/// # Errors
///
/// Returns [`TestkitError::IoFailure`] when the runtime cannot be built.
pub fn block_on_paused<F: Future>(future: F) -> Result<F::Output, TestkitError> {
    let runtime = Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()?;
    Ok(runtime.block_on(future))
}
