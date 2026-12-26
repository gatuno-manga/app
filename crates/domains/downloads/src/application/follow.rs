//! What goes on while no run of the queue is live (#852): the files are checked at every start, and
//! the chapters that are held are let go when their cause passes.
//!
//! Nothing here runs the queue. A chapter that is let go makes the queue ask for a run, as one the
//! user queues does ([`crate::Downloads::watch_work`]), and the shell starts it. A run that is live
//! does the same work under the same rules, so it does not matter which of the two is first.
//!
//! It waits for the causes and never asks: the server is probed by `gatuno-http`, and with the
//! process gone the shell has a work that the system starts. Nothing probes another host, so a
//! chapter whose files are on one that is away is let go when its pause has passed (`pauses.rs`).

use std::sync::Arc;

use tokio::sync::watch;
use tokio::task::spawn_blocking;
use tokio::time::Instant;

use crate::application::auto::Following;
use crate::application::engine::{Engine, Gear, Shared};
use crate::application::pauses::passed;
use crate::domain::{PolicyWatch, ReachWatch, ScopeWatch};

impl Engine {
    /// Follows, on the runtime the caller is in, until the returned handle is dropped.
    #[must_use]
    pub fn follow(&self) -> Following {
        let shared = Arc::clone(&self.shared);
        // Made here, so that a change right after this call is seen.
        let causes = Causes::of(&shared);
        Following(tokio::spawn(follow(shared, causes)).abort_handle())
    }
}

/// What a held chapter waits for: the server, the rules and the network, its user, and its pause.
struct Causes {
    reach: Box<dyn ReachWatch>,
    policy: Box<dyn PolicyWatch>,
    session: Box<dyn ScopeWatch>,
    paused: watch::Receiver<()>,
}

/// What woke the follower.
enum Woke {
    Server,
    Other,
}

impl Causes {
    fn of(shared: &Shared) -> Self {
        let gear: &Gear = &shared.gear;
        Self {
            reach: gear.reach.watch(),
            policy: gear.policy.watch(),
            session: gear.scopes.watch(),
            paused: shared.downloads.pauses.subscribe(),
        }
    }

    /// Waits for the next change since the chapters were `gated`; `None` when the source of the
    /// server is gone.
    async fn changed(&mut self, (shared, gated): (&Shared, Instant)) -> Option<Woke> {
        tokio::select! {
            link = self.reach.changed() => link.map(|_| Woke::Server),
            _ = self.policy.changed() => Some(Woke::Other),
            () = self.session.changed() => Some(Woke::Other),
            () = passed(&shared.downloads.pauses, gated, &mut self.paused) => Some(Woke::Other),
        }
    }
}

async fn follow(shared: Arc<Shared>, causes: Causes) {
    tokio::join!(check(&shared), let_go(&shared, causes));
}

/// The disk and the store are read on a thread that may block.
async fn check(shared: &Shared) {
    let downloads = Arc::clone(&shared.downloads);
    let checked = spawn_blocking(move || downloads.check_files()).await;
    if !matches!(checked, Ok(Ok(_))) {
        not_checked();
    }
}

fn not_checked() {
    tracing::warn!("the files of the downloads were not checked");
}

/// Lets go what may, now and at each change. The server is asked about only once that is certain, so
/// that the start of the process or a change of network does not start a chapter that cannot go on.
/// What it answers then is read by the gate itself, which may run much later on its thread.
async fn let_go(shared: &Arc<Shared>, mut causes: Causes) {
    let mut woke = Some(Woke::Other);
    while let Some(cause) = woke {
        lift(shared, &cause);
        shared.gear.reach.settled().await;
        let gated_at = Instant::now();
        let held = Arc::clone(shared);
        let gated = spawn_blocking(move || held.gate_held(gated_at)).await;
        gated.unwrap_or_else(|cause| tracing::error!(%cause, "the held chapters were not gated"));
        woke = causes.changed((shared, gated_at)).await;
    }
}

/// A server that went away or came back lifts the pauses: a chapter that failed as it went may have
/// been paused for it.
fn lift(shared: &Shared, cause: &Woke) {
    match cause {
        Woke::Server => shared.downloads.pauses.lift(),
        Woke::Other => (),
    }
}
