//! What the page shows of `device`.

use std::fmt::Debug;
use std::sync::Arc;

use gatuno_device::{CanAuthenticate, Device, PromptShowing, Watch};

use crate::domain::{Changes, DevicePort, PortFuture, PromptOpen, ScreenLock};

/// The port over [`Device`].
#[derive(Debug, Clone)]
pub struct DeviceValues {
    device: Arc<Device>,
}

impl DeviceValues {
    /// The port over `device`.
    #[must_use]
    pub const fn new(device: Arc<Device>) -> Self {
        Self { device }
    }
}

impl DevicePort for DeviceValues {
    fn screen_lock(&self) -> ScreenLock {
        use CanAuthenticate as Can;
        match self.device.can_authenticate().current() {
            Can::Nothing => ScreenLock::Absent,
            Can::DeviceCredentialOnly | Can::BiometricEnrolled => ScreenLock::Present,
        }
    }

    fn prompt(&self) -> PromptOpen {
        match self.device.prompt_showing().current() {
            PromptShowing::Showing => PromptOpen::Showing,
            PromptShowing::NotShowing => PromptOpen::NotShowing,
        }
    }

    fn changes(&self) -> [Box<dyn Changes>; 2] {
        [
            Box::new(Watched(self.device.can_authenticate())),
            Box::new(Watched(self.device.prompt_showing())),
        ]
    }
}

#[derive(Debug)]
struct Watched<T>(Watch<T>);

impl<T: Clone + Send + Sync + Debug> Changes for Watched<T> {
    fn next(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(moved(&mut self.0))
    }
}

async fn moved<T: Clone + Send + Sync>(watch: &mut Watch<T>) -> Option<()> {
    watch.changed().await.map(drop)
}
