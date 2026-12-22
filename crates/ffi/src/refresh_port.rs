//! The ports `gatuno-session` needs from `Core`: the refresh call and the wall clock.
//!
//! The refresh call lives in `gatuno-http`, which is built after the session and needs it. So
//! the session gets a port with an empty slot, and `Core` fills it once `http` implements the
//! trait (#563). Until then a refresh answers "transient": the tokens are kept.

use std::sync::{Arc, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use gatuno_core::ServerOrigin;
use gatuno_session::{Clock, RefreshOutcome, RefreshPort, Token};

/// A refresh port that is filled after the session is built.
#[derive(Debug, Default)]
pub struct LateRefreshPort {
    slot: OnceLock<Arc<dyn RefreshPort>>,
}

impl LateRefreshPort {
    /// Puts the real port in the slot; a second call changes nothing.
    pub fn fill(&self, port: Arc<dyn RefreshPort>) {
        drop(self.slot.set(port));
    }
}

#[async_trait]
impl RefreshPort for LateRefreshPort {
    async fn refresh(&self, origin: &ServerOrigin, refresh_token: &Token) -> RefreshOutcome {
        match self.slot.get() {
            Some(port) => port.refresh(origin, refresh_token).await,
            None => RefreshOutcome::Transient,
        }
    }
}

/// The device's wall clock.
#[derive(Debug)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |since| since.as_secs())
    }
}
