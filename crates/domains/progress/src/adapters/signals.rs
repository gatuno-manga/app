//! The signals of the triggers over `session`, `http` and `device`.

use std::future::Future;
use std::pin::Pin;

use gatuno_device::{AppState, Device, Lifecycle, Watch as DeviceWatch};
use gatuno_http::{Http, Reachability, Watch as HttpWatch};
use gatuno_session::{AuthState, Session, Watch as SessionWatch};

use crate::domain::{Conditions, Server, Shown, SyncSignals};

/// The three watched values.
#[derive(Debug)]
pub struct AppSignals {
    auth: SessionWatch<AuthState>,
    reachability: HttpWatch<Reachability>,
    lifecycle: DeviceWatch<Lifecycle>,
}

impl AppSignals {
    /// The signals of the three objects. A change made after this call is seen.
    #[must_use]
    pub fn new(session: &Session, http: &Http, device: &Device) -> Self {
        Self {
            auth: session.auth_state(),
            reachability: http.reachability(),
            lifecycle: device.lifecycle(),
        }
    }

    async fn wake(&mut self) -> Option<()> {
        tokio::select! {
            state = self.auth.changed() => state.map(drop),
            link = self.reachability.changed() => link.map(drop),
            state = self.lifecycle.changed() => state.map(drop),
        }
    }
}

impl SyncSignals for AppSignals {
    fn conditions(&self) -> Conditions {
        let server = match self.reachability.current() {
            Reachability::Reachable => Server::Reachable,
            Reachability::Unreachable => Server::Unreachable,
        };
        let app = match self.lifecycle.current().state {
            AppState::Foreground => Shown::Foreground,
            AppState::Background => Shown::Background,
        };
        Conditions { server, app }
    }

    fn changed(&mut self) -> Pin<Box<dyn Future<Output = Option<()>> + Send + '_>> {
        Box::pin(self.wake())
    }
}
