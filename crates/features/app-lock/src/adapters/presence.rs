//! Where the app is, over `device`, and who uses it, over `session`.

use std::sync::Arc;

use gatuno_device::{AppState, Device, Lifecycle};
use gatuno_session::Session;

use crate::domain::{Moment, Presence};

/// The port over the lifecycle of [`Device`] and the auth state of [`Session`]. It never reads
/// `Session::scope`, whose lock can be held during a write to the secret store.
#[derive(Debug, Clone)]
pub struct AppPresence {
    device: Arc<Device>,
    session: Arc<Session>,
}

impl AppPresence {
    /// The port over `device` and `session`.
    #[must_use]
    pub const fn new(device: Arc<Device>, session: Arc<Session>) -> Self {
        Self { device, session }
    }
}

impl Presence for AppPresence {
    fn now(&self) -> Moment {
        // Every trip to the background and back gives the foreground a new time.
        let Lifecycle { state, elapsed } = self.device.lifecycle().current();
        Moment {
            in_front_since: match state {
                AppState::Foreground => Some(elapsed.since_boot()),
                AppState::Background => None,
            },
            user: self.session.auth_state().current().user_id().cloned(),
        }
    }
}
