//! Whether the device can authenticate, over `device`.

use std::sync::Arc;

use gatuno_device::{CanAuthenticate, Device, Watch};

use crate::domain::{Changes, PortFuture, ScreenLock, ScreenLockPort};

/// The port over [`Device`].
#[derive(Debug, Clone)]
pub struct DeviceScreenLock {
    device: Arc<Device>,
}

impl DeviceScreenLock {
    /// The port over `device`.
    #[must_use]
    pub const fn new(device: Arc<Device>) -> Self {
        Self { device }
    }
}

impl ScreenLockPort for DeviceScreenLock {
    fn current(&self) -> ScreenLock {
        screen_lock_of(self.device.can_authenticate().current())
    }

    fn changes(&self) -> Box<dyn Changes> {
        Box::new(DeviceChanges(self.device.can_authenticate()))
    }
}

const fn screen_lock_of(value: CanAuthenticate) -> ScreenLock {
    use CanAuthenticate as Can;
    match value {
        Can::Nothing => ScreenLock::Absent,
        Can::DeviceCredentialOnly | Can::BiometricEnrolled => ScreenLock::Present,
    }
}

/// Every reading of the shell, also one that repeats the value.
#[derive(Debug)]
struct DeviceChanges(Watch<CanAuthenticate>);

impl Changes for DeviceChanges {
    fn next(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(moved(&mut self.0))
    }
}

async fn moved(watch: &mut Watch<CanAuthenticate>) -> Option<()> {
    watch.changed().await.map(drop)
}
