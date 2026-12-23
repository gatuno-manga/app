//! The task that follows the auth state: it sets the watched value at each change and fetches
//! the profile once for each change to signed in (`USER-C5`). No screen starts that fetch.

use std::convert::Infallible;
use std::ops::ControlFlow;
use std::sync::Arc;

use gatuno_core::RequestScope;

use super::account::Shared;
use crate::domain::IdentityChanges;

/// Runs until the session is gone. `signed_in` is the scope the watched value was set for
/// when the task started, when a user was signed in then.
pub(super) async fn follow(
    shared: Arc<Shared>,
    mut changes: Box<dyn IdentityChanges>,
    mut signed_in: Option<RequestScope>,
) {
    while let ControlFlow::Continue(next) = turn(&shared, changes.as_mut(), signed_in.take()).await
    {
        signed_in = next;
    }
}

/// Fetches for `signed_in` while it waits for the next change. A change stops a fetch still
/// running, so a sign-out never waits for the server; the answer of an older session would be
/// dropped anyway.
async fn turn(
    shared: &Shared,
    changes: &mut dyn IdentityChanges,
    signed_in: Option<RequestScope>,
) -> ControlFlow<(), Option<RequestScope>> {
    tokio::select! {
        biased;
        more = changes.next() => settled(shared, more),
        never = fetch_then_wait(shared, signed_in) => match never {},
    }
}

fn settled(shared: &Shared, more: Option<()>) -> ControlFlow<(), Option<RequestScope>> {
    match more {
        Some(()) => ControlFlow::Continue(shared.settle()),
        None => ControlFlow::Break(()),
    }
}

/// The one fetch of a sign-in. It never returns: the caller waits for the next change.
async fn fetch_then_wait(shared: &Shared, signed_in: Option<RequestScope>) -> Infallible {
    if let Some(scope) = signed_in {
        shared.fetch_quietly(&scope).await;
    }
    std::future::pending().await
}
