//! The protected lock values over the fake secret store (#420, `LOCK-C9`).

use std::sync::Arc;

use gatuno_preferences::{
    DeviceCredential, LockMode, LockState, LockValues, PreferencesError, ProtectedRead, Settings,
    Theme, Unreadable, open,
};
use gatuno_session::{Owner, Secret, SecretId, SecretName, SecretStore};
use gatuno_testkit::FakeSecretStore;
use tempfile::TempDir;

type Outcome = Result<(), Box<dyn std::error::Error>>;

fn fresh() -> Result<(TempDir, Arc<FakeSecretStore>, Settings), Box<dyn std::error::Error>> {
    let dir = TempDir::new()?;
    let store = Arc::new(FakeSecretStore::new());
    let settings = open(dir.path().join("settings.json"), store.clone());
    Ok((dir, store, settings))
}

fn put(store: &FakeSecretStore, name: &str, bytes: &[u8]) -> Outcome {
    let entry = SecretId::new(Owner::Preferences, SecretName::new(name)?);
    store.write(&entry, &Secret::new(bytes.to_vec()))?;
    Ok(())
}

#[test]
fn nothing_stored_gives_off_sixty_seconds_and_allowed() {
    let (_dir, _store, settings) = fresh().expect("ok");
    let lock = settings.lock().get();
    assert_eq!(lock.mode, ProtectedRead::Missing(LockMode::Disabled));
    assert_eq!(lock.grace_seconds, ProtectedRead::Missing(60));
    assert_eq!(
        lock.credential,
        ProtectedRead::Missing(DeviceCredential::Allowed)
    );
    assert_eq!(lock.state(), LockState::Disabled);
}

#[test]
fn a_missing_value_does_not_discard_the_others() {
    let (_dir, _store, settings) = fresh().expect("ok");
    settings.set_grace_seconds(300).expect("ok");
    let lock = settings.lock().get();
    assert_eq!(lock.grace_seconds, ProtectedRead::Value(300));
    assert_eq!(lock.mode, ProtectedRead::Missing(LockMode::Disabled));
}

#[test]
fn the_values_persist_and_a_late_subscriber_sees_them() {
    let (dir, store, settings) = fresh().expect("ok");
    settings.set_lock_mode(LockMode::Enabled).expect("ok");
    settings.set_grace_seconds(0).expect("ok");
    settings
        .set_device_credential(DeviceCredential::Denied)
        .expect("ok");
    let reopened = open(dir.path().join("settings.json"), store);
    let mut late = reopened.watch_lock();
    let lock = *late.borrow_and_update();
    assert_eq!(lock.mode, ProtectedRead::Value(LockMode::Enabled));
    assert_eq!(lock.grace_seconds, ProtectedRead::Value(0));
    assert_eq!(
        lock.credential,
        ProtectedRead::Value(DeviceCredential::Denied)
    );
}

#[test]
fn the_values_do_not_live_in_the_file_and_the_file_does_not_touch_them() {
    let (dir, _store, settings) = fresh().expect("ok");
    settings.set_lock_mode(LockMode::Enabled).expect("ok");
    settings.set_theme(Theme::Dark).expect("ok");
    let text = std::fs::read_to_string(dir.path().join("settings.json")).expect("ok");
    assert!(!text.contains("lock"));
    assert_eq!(
        settings.lock().get().mode,
        ProtectedRead::Value(LockMode::Enabled)
    );
}

#[test]
fn a_failed_read_that_passes_on_the_next_try_rewrites_nothing() {
    let (_dir, store, settings) = fresh().expect("ok");
    settings.set_lock_mode(LockMode::Enabled).expect("ok");
    store.fail_next_calls_transient(Owner::Preferences, 3);
    let failed = settings.refresh_lock();
    assert_eq!(failed.mode, ProtectedRead::UnreadableForNow);
    assert_eq!(failed.state(), LockState::StillLocked(Unreadable::ForNow));
    assert_ne!(failed.state(), LockState::Enabled);
    let again = settings.refresh_lock();
    assert_eq!(again.mode, ProtectedRead::Value(LockMode::Enabled));
    assert_eq!(again.state(), LockState::Enabled);
}

#[test]
fn a_key_that_is_gone_loses_all_three_and_the_app_stays_locked() {
    let (_dir, store, settings) = fresh().expect("ok");
    settings.set_lock_mode(LockMode::Enabled).expect("ok");
    store.invalidate(Owner::Preferences);
    let lock = settings.refresh_lock();
    assert_eq!(lock.mode, ProtectedRead::KeyGone);
    assert_eq!(lock.grace_seconds, ProtectedRead::KeyGone);
    assert_eq!(lock.credential, ProtectedRead::KeyGone);
    assert_eq!(lock.state(), LockState::StillLocked(Unreadable::KeyGone));
    assert_eq!(
        settings.set_lock_mode(LockMode::Disabled),
        Err(PreferencesError::ProtectedKeyGone)
    );
}

#[test]
fn with_one_value_still_readable_each_is_read_by_itself() {
    let (_dir, store, settings) = fresh().expect("ok");
    put(&store, "lock_mode", &[0xff, 0xfe]).expect("ok");
    put(&store, "lock_grace_seconds", b"120").expect("ok");
    put(&store, "lock_device_credential", b"not a choice").expect("ok");
    let lock = settings.refresh_lock();
    assert_eq!(lock.mode, ProtectedRead::KeyGone);
    assert_eq!(lock.grace_seconds, ProtectedRead::Value(120));
    assert_eq!(lock.credential, ProtectedRead::KeyGone);
    assert_eq!(lock.state(), LockState::StillLocked(Unreadable::KeyGone));
}

#[test]
fn recover_with_the_kept_values_turns_the_lock_on_under_a_fresh_key() {
    let (_dir, store, settings) = fresh().expect("ok");
    settings.set_grace_seconds(300).expect("ok");
    store.invalidate(Owner::Preferences);
    assert_eq!(
        settings.refresh_lock().state(),
        LockState::StillLocked(Unreadable::KeyGone)
    );
    settings
        .recover(LockValues {
            mode: LockMode::Enabled,
            grace_seconds: 300,
            credential: DeviceCredential::Allowed,
        })
        .expect("ok");
    let lock = settings.lock().get();
    assert_eq!(lock.mode, ProtectedRead::Value(LockMode::Enabled));
    assert_eq!(lock.grace_seconds, ProtectedRead::Value(300));
    assert_eq!(
        lock.credential,
        ProtectedRead::Value(DeviceCredential::Allowed)
    );
}

#[test]
fn recover_with_the_defaults_turns_the_lock_on_with_sixty_seconds_and_fallback_allowed() {
    let (_dir, store, settings) = fresh().expect("ok");
    store.invalidate(Owner::Preferences);
    settings
        .recover(LockValues {
            mode: LockMode::Enabled,
            grace_seconds: 60,
            credential: DeviceCredential::Allowed,
        })
        .expect("ok");
    let lock = settings.refresh_lock();
    assert_eq!(lock.state(), LockState::Enabled);
    assert_eq!(lock.grace_seconds, ProtectedRead::Value(60));
}

#[test]
fn recover_with_the_lock_off_is_what_the_reset_writes() {
    let (_dir, store, settings) = fresh().expect("ok");
    store.invalidate(Owner::Preferences);
    settings
        .recover(LockValues {
            mode: LockMode::Disabled,
            grace_seconds: 60,
            credential: DeviceCredential::Allowed,
        })
        .expect("ok");
    assert_eq!(settings.refresh_lock().state(), LockState::Disabled);
    assert_eq!(store.entry_count(Owner::Preferences), 3);
}

#[test]
fn a_failed_write_keeps_the_previous_lock_value() {
    let (_dir, store, settings) = fresh().expect("ok");
    settings.set_grace_seconds(120).expect("ok");
    store.fail_next_writes(Owner::Preferences, 1);
    assert_eq!(
        settings.set_grace_seconds(30),
        Err(PreferencesError::ProtectedTransient)
    );
    assert_eq!(
        settings.lock().get().grace_seconds,
        ProtectedRead::Value(120)
    );
}
