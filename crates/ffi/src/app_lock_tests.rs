//! The mapping of the app lock page to what crosses the FFI. The commands are tested over the
//! built core, in `start/tests.rs`, and the rules in the crate.

use gatuno_app_lock::domain::{self as model, ChangeError};
use gatuno_core::ErrorCode;

use super::{
    AppLockChangeError, AppLockGrace, AppLockPageState, DeviceCredential, DeviceScreenLock,
    LockChoices, LockMode, PromptOpen,
};

#[test]
fn every_field_of_the_state_crosses() {
    let state = model::State {
        lock: LockMode::Enabled,
        credential: DeviceCredential::Denied,
        grace: Some(AppLockGrace::FiveMinutes),
        screen_lock: DeviceScreenLock::Absent,
        prompt: PromptOpen::Showing,
        choices: LockChoices::Replaced,
    };
    let wanted = AppLockPageState {
        lock: LockMode::Enabled,
        credential: DeviceCredential::Denied,
        grace: Some(AppLockGrace::FiveMinutes),
        screen_lock: DeviceScreenLock::Absent,
        prompt: PromptOpen::Showing,
        choices: LockChoices::Replaced,
    };
    assert_eq!(AppLockPageState::from(state), wanted);
}

#[test]
fn every_failure_maps() {
    let code = ErrorCode::Transient;
    let table = [
        (ChangeError::Ignored, AppLockChangeError::Ignored),
        (ChangeError::Dismissed, AppLockChangeError::Dismissed),
        (ChangeError::LockedOut, AppLockChangeError::LockedOut),
        (ChangeError::NoScreenLock, AppLockChangeError::NoScreenLock),
        (
            ChangeError::NoBiometricsEnrolled,
            AppLockChangeError::NoBiometricsEnrolled,
        ),
        (ChangeError::NoSensor, AppLockChangeError::NoSensor),
        (ChangeError::Unavailable, AppLockChangeError::Unavailable),
        (ChangeError::Failed, AppLockChangeError::NotProved),
        (ChangeError::Interrupted, AppLockChangeError::NotProved),
        (ChangeError::NotSaved, AppLockChangeError::NotSaved),
        (ChangeError::Stopped, AppLockChangeError::Shared { code }),
    ];
    for (error, wanted) in table {
        assert_eq!(AppLockChangeError::from(error), wanted);
    }
}
