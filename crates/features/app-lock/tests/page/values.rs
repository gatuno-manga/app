//! What a change writes, and what is left when a write fails or a value cannot be read.

use std::sync::Arc;

use gatuno_app_lock::domain::{Change, ChangeError, DeviceCredential, Grace, LockChoices, State};
use gatuno_device::{CredentialFallback, PromptOutcome};
use gatuno_preferences::{LockState, LockValues, ProtectedRead, Watch, open};
use gatuno_session::{Owner, Secret, SecretId, SecretName, SecretStore as _};

use super::rig::{BIOMETRIC_ONLY, LOCK_OFF, LOCK_ON, LOCKED, OPEN, Rig, run};

const NO_FALLBACK: Change = Change::Credential(DeviceCredential::Denied);

#[test]
fn each_change_stores_its_own_value_alone() {
    run(async {
        let rig = Rig::with(OPEN);
        let page = rig.lock.open_page();
        rig.port.answer(PromptOutcome::Success);
        page.change(Change::Lock(LOCK_ON)).await.expect("on");
        rig.port.answer(PromptOutcome::Success);
        page.change(Change::Grace(Grace::FiveMinutes))
            .await
            .expect("grace");
        rig.port.answer(PromptOutcome::Success);
        page.change(NO_FALLBACK).await.expect("biometric only");
        let stored = rig.stored();
        assert_eq!(stored.mode, ProtectedRead::Value(LOCK_ON));
        assert_eq!(stored.grace_seconds, ProtectedRead::Value(300));
        let denied = ProtectedRead::Value(DeviceCredential::Denied);
        assert_eq!(stored.credential, denied);
        assert_eq!(rig.values(), stored);
    });
}

/// A lock that is on, with the longest grace period.
const LONG: LockValues = LockValues {
    grace_seconds: 900,
    ..LOCKED
};

/// `LOCK-C3`: quick choices are stored in the order of the taps, whichever answer is asked for
/// first.
#[test]
fn the_last_of_quick_grace_choices_stays() {
    run(async {
        let rig = Rig::with(LONG);
        let page = rig.lock.open_page();
        let first = page.change(Change::Grace(Grace::FiveMinutes));
        let second = page.change(Change::Grace(Grace::OneMinute));
        let last = page.change(Change::Grace(Grace::Immediately));
        assert_eq!(last.await, Ok(()));
        assert_eq!((second.await, first.await), (Ok(()), Ok(())));
        assert_eq!(rig.stored().grace_seconds, ProtectedRead::Value(0));
        assert_eq!(rig.port.calls(), []);
    });
}

/// The second choice is shorter than the value of the tap, and longer than the first one, which is
/// stored by the time of its write.
#[test]
fn a_quick_choice_longer_than_the_one_before_it_needs_a_proof() {
    run(async {
        let rig = Rig::with(LONG);
        rig.port.answer(PromptOutcome::Cancelled);
        let page = rig.lock.open_page();
        let first = page.change(Change::Grace(Grace::Immediately));
        let second = page.change(Change::Grace(Grace::FiveMinutes));
        assert_eq!(first.await, Ok(()));
        assert_eq!(second.await, Err(ChangeError::Dismissed));
        assert_eq!(rig.port.calls().len(), 1);
        assert_eq!(rig.stored().grace_seconds, ProtectedRead::Value(0));
    });
}

/// Nobody can say which is longer than a value that cannot be read, so even the shortest one
/// needs a proof.
#[test]
fn any_grace_period_over_an_unreadable_one_needs_a_proof() {
    run(async {
        let rig = Rig::with(LONG);
        put(&rig, "lock_grace_seconds", "soon");
        let page = rig.lock.open_page();
        let shortest = Change::Grace(Grace::Immediately);
        rig.port.answer(PromptOutcome::Cancelled);
        let refused = page.change(shortest).await;
        assert_eq!(refused, Err(ChangeError::Dismissed));
        rig.port.answer(PromptOutcome::Success);
        page.change(shortest).await.expect("stored");
        assert_eq!(rig.stored().grace_seconds, ProtectedRead::Value(0));
        assert_eq!(rig.port.calls().len(), 2);
    });
}

#[test]
fn a_lock_that_is_off_takes_no_grace_period() {
    run(async {
        let rig = Rig::with(OPEN);
        let page = rig.lock.open_page();
        let grace = page.change(Change::Grace(Grace::FifteenMinutes)).await;
        assert_eq!(grace, Err(ChangeError::Ignored));
        assert_eq!(rig.port.calls(), []);
        assert_eq!(rig.stored().grace_seconds, ProtectedRead::Value(60));
    });
}

async fn not_saved(values: LockValues, change: Change) {
    let rig = Rig::with(values);
    let before = rig.values();
    rig.port.answer(PromptOutcome::Success);
    rig.secrets.fail_next_writes(Owner::Preferences, 1);
    let page = rig.lock.open_page();
    assert_eq!(page.change(change).await, Err(ChangeError::NotSaved));
    assert_eq!((rig.values(), rig.stored()), (before, before));
}

/// `LOCK-C12`.
#[test]
fn a_failed_write_leaves_every_value() {
    for (values, change) in [
        (OPEN, Change::Lock(LOCK_ON)),
        (LOCKED, Change::Lock(LOCK_OFF)),
        (LOCKED, NO_FALLBACK),
        (LOCKED, Change::Grace(Grace::Immediately)),
        (LOCKED, Change::Grace(Grace::FiveMinutes)),
    ] {
        run(not_saved(values, change));
    }
}

/// A store that fails right after the write cannot say what it holds: the app locks.
#[test]
fn a_write_that_cannot_be_read_back_still_locks() {
    run(async {
        let rig = Rig::with(OPEN);
        rig.port.answer(PromptOutcome::Success);
        let page = rig.lock.open_page();
        page.change(Change::Lock(LOCK_ON)).await.expect("stored");
        rig.secrets.fail_next_calls_transient(Owner::Preferences, 3);
        rig.settings.refresh_lock();
        assert!(matches!(rig.values().state(), LockState::StillLocked(_)));
        assert_eq!(page.state().lock, LOCK_ON);
    });
}

/// A store that fails for a moment must not make an open app with the lock off look locked.
#[test]
fn a_store_that_fails_does_not_turn_a_refused_change_into_a_lock() {
    run(async {
        let rig = Rig::with(OPEN);
        rig.secrets.fail_next_calls_transient(Owner::Preferences, 9);
        rig.port.answer(PromptOutcome::Cancelled);
        let page = rig.lock.open_page();
        let ended = page.change(Change::Lock(LOCK_ON)).await;
        assert_eq!(ended, Err(ChangeError::Dismissed));
        assert_eq!(rig.values().state(), LockState::Disabled);
    });
}

/// Opens `rig`'s values again, as a new process does, while the store fails.
fn unreadable_for_now(rig: &Rig) {
    rig.secrets.fail_next_calls_transient(Owner::Preferences, 3);
    rig.settings.refresh_lock();
}

#[test]
fn a_value_unreadable_for_a_moment_is_read_again_before_the_prompt() {
    run(async {
        let rig = Rig::with(LOCKED);
        unreadable_for_now(&rig);
        let page = rig.lock.open_page();
        assert_eq!(page.state().credential, DeviceCredential::Denied);
        rig.port.answer(PromptOutcome::Success);
        page.change(Change::Lock(LOCK_OFF)).await.expect("off");
        assert_eq!(rig.port.calls(), [CredentialFallback::Allowed]);
        assert_eq!(rig.stored().state(), LockState::Disabled);
    });
}

#[test]
fn a_fallback_that_stays_unreadable_asks_for_a_biometric() {
    run(async {
        let rig = Rig::with(LOCKED);
        unreadable_for_now(&rig);
        rig.secrets.fail_next_calls_transient(Owner::Preferences, 3);
        rig.port.answer(PromptOutcome::Cancelled);
        let page = rig.lock.open_page();
        page.change(Change::Lock(LOCK_OFF))
            .await
            .expect_err("dismissed");
        assert_eq!(rig.port.calls(), [CredentialFallback::Denied]);
    });
}

#[test]
fn a_lock_whose_key_is_gone_can_be_turned_off_with_a_proof() {
    run(async {
        let rig = Rig::with(BIOMETRIC_ONLY);
        rig.secrets.invalidate(Owner::Preferences);
        rig.settings.refresh_lock();
        let page = rig.lock.open_page();
        assert_eq!(page.state().lock, LOCK_ON);
        rig.port.answer(PromptOutcome::Cancelled);
        page.change(Change::Lock(LOCK_OFF))
            .await
            .expect_err("dismissed");
        assert!(matches!(rig.stored().state(), LockState::StillLocked(_)));
        rig.port.answer(PromptOutcome::Success);
        page.change(Change::Lock(LOCK_OFF)).await.expect("off");
        assert_eq!(rig.stored().mode, ProtectedRead::Value(LOCK_OFF));
        assert_eq!(rig.stored().grace_seconds, ProtectedRead::Value(60));
    });
}

async fn still_locked_after(change: Change) {
    let rig = Rig::with(LOCKED);
    rig.secrets.invalidate(Owner::Preferences);
    rig.settings.refresh_lock();
    let page = rig.lock.open_page();
    rig.port.answer(PromptOutcome::Success);
    let ended = page.change(change).await;
    assert_eq!(ended, Err(ChangeError::NotSaved), "{change:?}");
    assert!(matches!(rig.stored().state(), LockState::StillLocked(_)));
}

/// An unlock that rewrote lost values and was stopped, or failed, in between: the switch reads as
/// lost and the app stays set to lock, and the page still turns it off.
#[test]
fn a_replacement_that_did_not_end_locks_and_can_be_turned_off() {
    run(async {
        let rig = Rig::with(BIOMETRIC_ONLY);
        rig.secrets.fail_next_writes(Owner::Preferences, 1);
        let stopped = rig.settings.recover(BIOMETRIC_ONLY);
        stopped.expect_err("a write failed");
        let page = rig.lock.open_page();
        assert_eq!(page.state().lock, LOCK_ON);
        rig.port.answer(PromptOutcome::Success);
        let allowed = page
            .change(Change::Credential(DeviceCredential::Allowed))
            .await;
        assert_eq!(allowed, Err(ChangeError::NotSaved));
        assert!(matches!(rig.stored().state(), LockState::StillLocked(_)));
        rig.port.answer(PromptOutcome::Success);
        page.change(Change::Lock(LOCK_OFF)).await.expect("off");
        let stored = rig.stored();
        assert_eq!(stored.state(), LockState::Disabled);
        // A value that can be read is kept: the next lock takes a biometric alone again.
        let denied = ProtectedRead::Value(DeviceCredential::Denied);
        assert_eq!(stored.credential, denied);
    });
}

/// Only the change that wants the lock off needs none of the lost values.
#[test]
fn no_other_change_starts_over_when_the_key_is_gone() {
    run(still_locked_after(NO_FALLBACK));
    run(still_locked_after(Change::Credential(
        DeviceCredential::Allowed,
    )));
    run(still_locked_after(Change::Grace(Grace::FiveMinutes)));
}

fn put(rig: &Rig, name: &str, text: &str) {
    let name = SecretName::new(name).expect("name");
    let entry = SecretId::new(Owner::Preferences, name);
    let stored = rig.secrets.write(&entry, &Secret::new(text.into()));
    stored.expect("stored");
    rig.settings.refresh_lock();
}

#[test]
fn a_value_of_another_version_shows_as_what_the_lock_does() {
    run(async {
        let rig = Rig::with(LOCKED);
        let page = rig.lock.open_page();
        put(&rig, "lock_grace_seconds", "90");
        assert_eq!(page.state().grace, None);
        put(&rig, "lock_grace_seconds", "soon");
        assert_eq!(page.state().grace, Some(Grace::OneMinute));
        put(&rig, "lock_mode", "maybe");
        assert_eq!(page.state().lock, LOCK_ON);
        put(&rig, "lock_device_credential", "maybe");
        assert_eq!(page.state().credential, DeviceCredential::Allowed);
        rig.port.answer(PromptOutcome::Success);
        page.change(Change::Lock(LOCK_OFF)).await.expect("off");
        assert_eq!(rig.stored().state(), LockState::Disabled);
    });
}

#[test]
fn a_new_process_reads_the_same_values() {
    run(async {
        let values = LockValues {
            grace_seconds: 900,
            ..BIOMETRIC_ONLY
        };
        let rig = Rig::with(values);
        let path = rig.directory.path().join("settings.json");
        let again = Arc::new(open(path, rig.secrets.clone()));
        assert_eq!(again.lock().get(), rig.values());
    });
}

/// Waits until nothing is to be told.
async fn kept(mut notice: Watch<LockChoices>) {
    while notice.current() == LockChoices::Replaced {
        notice.changed().await.expect("the settings are there");
    }
}

/// The lock of the page turned off with the key gone writes the other values at their defaults.
#[test]
fn a_page_says_that_the_choices_went_back_and_only_until_it_was_seen() {
    run(async {
        let rig = Rig::with(BIOMETRIC_ONLY);
        let (page, other) = (rig.lock.open_page(), rig.lock.open_page());
        let notice = rig.lock.choices();
        assert_eq!(page.state().choices, LockChoices::Kept);
        // With nothing to tell, the page takes nothing for shown.
        page.told_choices();
        assert_eq!(page.state().choices, LockChoices::Kept);
        rig.secrets.invalidate(Owner::Preferences);
        rig.settings.refresh_lock();
        rig.port.answer(PromptOutcome::Success);
        page.change(Change::Lock(LOCK_OFF)).await.expect("off");
        assert_eq!(page.state().choices, LockChoices::Replaced);
        assert_eq!(other.state().choices, LockChoices::Replaced);
        assert_eq!(notice.current(), LockChoices::Replaced);

        page.told_choices();
        kept(notice.clone()).await;
        // The page that showed it goes on showing it; no other page does.
        assert_eq!(page.state().choices, LockChoices::Replaced);
        assert_eq!(other.state().choices, LockChoices::Kept);
        assert_eq!(rig.lock.open_page().state().choices, LockChoices::Kept);
    });
}

#[test]
fn an_open_page_follows_the_choices_that_went_back() {
    run(async {
        let rig = Rig::with(BIOMETRIC_ONLY);
        let page = rig.lock.open_page();
        let mut states = page.watch();
        rig.secrets.invalidate(Owner::Preferences);
        rig.settings.recover(LOCKED).expect("written");
        let replaced = |state: &State| state.choices == LockChoices::Replaced;
        states.wait_for(replaced).await.expect("the page is alive");
        // Another page ends it; no value of the lock changes with that.
        rig.lock.open_page().told_choices();
        let gone = |state: &State| state.choices == LockChoices::Kept;
        states.wait_for(gone).await.expect("the page is alive");
    });
}

#[test]
fn an_answered_notice_ends_and_the_page_still_says_it() {
    run(async {
        let rig = Rig::with(BIOMETRIC_ONLY);
        rig.settings.recover(LOCKED).expect("written");
        let notice = rig.lock.choices();
        assert_eq!(notice.current(), LockChoices::Replaced);
        rig.lock.answer_choices();
        assert_eq!(notice.current(), LockChoices::Kept);
        assert_eq!(rig.lock.open_page().state().choices, LockChoices::Replaced);
    });
}
