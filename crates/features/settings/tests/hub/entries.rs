//! Which entries show.

use std::sync::Arc;

use gatuno_device::{AppState, CanAuthenticate};
use gatuno_preferences::LockMode;
use gatuno_session::Owner;
use gatuno_settings::domain::Entry;
use gatuno_testkit::{FakeSecretStore, RefusedPort};
use tempfile::TempDir;

use super::rig::{ANA, Rig, offline, real, until};

#[test]
fn a_user_has_every_entry_in_the_order_of_the_list() {
    let (_port, rig) = real(async { offline(Some(ANA)) });
    let wanted = [
        Entry::Security,
        Entry::BookRequests,
        Entry::Appearance,
        Entry::Reading,
        Entry::AppLock,
        Entry::DownloadRules,
        Entry::Server,
        Entry::About,
    ];
    assert_eq!(rig.settings.open_hub().state().entries, wanted);
}

#[test]
fn a_guest_has_no_entry_of_an_account_until_they_sign_in() {
    real(async {
        let (_port, rig) = offline(None);
        let screen = rig.settings.open_hub();
        let wanted = [
            Entry::Appearance,
            Entry::Reading,
            Entry::AppLock,
            Entry::DownloadRules,
            Entry::Server,
            Entry::About,
        ];
        assert_eq!(screen.state().entries, wanted);
        rig.sign_in(ANA);
        let account = [Entry::Security, Entry::BookRequests];
        until(&screen, |state| state.entries.starts_with(&account)).await;
        rig.sign_out();
        until(&screen, |state| state.entries == wanted).await;
    });
}

/// `LOCK-C11`: whether the entry shows on a device that can authenticate as `device` says, with
/// the lock in `mode`.
fn lock_shows(device: CanAuthenticate, mode: LockMode) -> bool {
    let (_port, rig) = real(async { offline(None) });
    rig.device.set_can_authenticate(device);
    rig.preferences.set_lock_mode(mode).expect("stored");
    let state = rig.settings.open_hub().state();
    state.entries.contains(&Entry::AppLock)
}

#[test]
fn the_app_lock_shows_when_the_device_can_authenticate_or_the_lock_is_on() {
    let credential = CanAuthenticate::DeviceCredentialOnly;
    assert!(lock_shows(credential, LockMode::Enabled));
    assert!(lock_shows(credential, LockMode::Disabled));
    assert!(lock_shows(
        CanAuthenticate::BiometricEnrolled,
        LockMode::Disabled
    ));
    assert!(lock_shows(CanAuthenticate::Nothing, LockMode::Enabled));
    assert!(!lock_shows(CanAuthenticate::Nothing, LockMode::Disabled));
}

#[test]
fn the_app_lock_shows_while_its_switch_cannot_be_read() {
    let secrets = Arc::new(FakeSecretStore::new());
    let port = RefusedPort::bind().expect("port");
    let directory = TempDir::new().expect("directory");
    let rig = real(async { Rig::over(&port.uri(), None, (secrets.clone(), directory)) });
    rig.device.set_can_authenticate(CanAuthenticate::Nothing);
    rig.preferences
        .set_lock_mode(LockMode::Disabled)
        .expect("stored");
    secrets.invalidate(Owner::Preferences);
    rig.preferences.refresh_lock();
    let state = rig.settings.open_hub().state();
    assert!(state.entries.contains(&Entry::AppLock));
}

/// `LOCK-C10`: the shell reports the foreground and the new value, in either order.
#[test]
fn the_app_lock_follows_the_device_after_a_return_to_the_app() {
    real(async {
        let (_port, rig) = offline(None);
        let screen = rig.settings.open_hub();
        assert!(screen.state().entries.contains(&Entry::AppLock));
        rig.moves_to(AppState::Background, 1);
        rig.moves_to(AppState::Foreground, 2);
        rig.device.set_can_authenticate(CanAuthenticate::Nothing);
        until(&screen, |state| !state.entries.contains(&Entry::AppLock)).await;
        rig.moves_to(AppState::Background, 3);
        rig.device
            .set_can_authenticate(CanAuthenticate::DeviceCredentialOnly);
        rig.moves_to(AppState::Foreground, 4);
        until(&screen, |state| state.entries.contains(&Entry::AppLock)).await;
    });
}

/// The lock turned off on a device with no screen lock: its own entry goes.
#[test]
fn the_app_lock_follows_its_switch_while_the_hub_is_open() {
    real(async {
        let (_port, rig) = offline(None);
        rig.device.set_can_authenticate(CanAuthenticate::Nothing);
        let screen = rig.settings.open_hub();
        assert!(!screen.state().entries.contains(&Entry::AppLock));
        rig.preferences
            .set_lock_mode(LockMode::Enabled)
            .expect("stored");
        until(&screen, |state| state.entries.contains(&Entry::AppLock)).await;
        rig.preferences
            .set_lock_mode(LockMode::Disabled)
            .expect("stored");
        until(&screen, |state| !state.entries.contains(&Entry::AppLock)).await;
    });
}
