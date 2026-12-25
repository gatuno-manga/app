//! What makes the check of new chapters due, and whether it may run.

use std::sync::Arc;

use gatuno_device::{AppState, Device, Lifecycle, Watch as DeviceWatch};
use gatuno_http::{Http, Reachability, Watch as HttpWatch};
use gatuno_session::Session;

use crate::domain::{PortFuture, Signal, SignalWatch, Signals, Standing, Standings};

/// Whether a user is signed in and a server is set.
#[derive(Debug, Clone)]
pub struct SessionStanding {
    session: Arc<Session>,
    http: Arc<Http>,
}

impl SessionStanding {
    /// The standing over the session and the client.
    #[must_use]
    pub const fn new(session: Arc<Session>, http: Arc<Http>) -> Self {
        Self { session, http }
    }
}

impl Standings for SessionStanding {
    fn standing(&self) -> Standing {
        match (self.session.scope().user_id(), self.http.base_url()) {
            (None, _) => Standing::SignedOut,
            (Some(_), None) => Standing::NoServer,
            (Some(_), Some(_)) => Standing::Ready,
        }
    }
}

/// The lifecycle of `device` and the reachability of `http`.
#[derive(Debug, Clone)]
pub struct DeviceSignals {
    device: Arc<Device>,
    http: Arc<Http>,
}

impl DeviceSignals {
    /// The signals over the device and the client.
    #[must_use]
    pub const fn new(device: Arc<Device>, http: Arc<Http>) -> Self {
        Self { device, http }
    }
}

impl Signals for DeviceSignals {
    fn watch(&self) -> Box<dyn SignalWatch> {
        Box::new(Watching {
            lifecycle: self.device.lifecycle(),
            reachability: self.http.reachability(),
        })
    }
}

#[derive(Debug)]
struct Watching {
    lifecycle: DeviceWatch<Lifecycle>,
    reachability: HttpWatch<Reachability>,
}

/// What one wake-up of the sources means.
enum Woke {
    Lifecycle(Option<Lifecycle>),
    Reachability(Option<Reachability>),
}

impl Watching {
    async fn wake(&mut self) -> Woke {
        tokio::select! {
            state = self.lifecycle.changed() => Woke::Lifecycle(state),
            link = self.reachability.changed() => Woke::Reachability(link),
        }
    }
}

/// One wake-up: `None` when a source is gone, else the signal it makes, if any. Only a change to
/// the foreground and a change to reachable make a check due.
async fn step(watching: &mut Watching) -> Option<Option<Signal>> {
    match watching.wake().await {
        Woke::Lifecycle(state) => Some(foreground(state?)),
        Woke::Reachability(link) => Some(reachable(link?)),
    }
}

/// Waits for the next signal; `None` when a source is gone.
async fn next(watching: &mut Watching) -> Option<Signal> {
    let mut found = None;
    while found.is_none() {
        found = step(watching).await?;
    }
    found
}

fn foreground(lifecycle: Lifecycle) -> Option<Signal> {
    (lifecycle.state == AppState::Foreground).then_some(Signal::Foreground)
}

fn reachable(reachability: Reachability) -> Option<Signal> {
    (reachability == Reachability::Reachable).then_some(Signal::Reachable)
}

impl SignalWatch for Watching {
    fn next(&mut self) -> PortFuture<'_, Option<Signal>> {
        Box::pin(next(self))
    }
}
