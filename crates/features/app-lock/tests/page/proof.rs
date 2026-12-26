//! Which prompt a change needs, and whose proof counts.

use gatuno_app_lock::Page;
use gatuno_app_lock::domain::{Change, ChangeError, DeviceCredential, Grace};
use gatuno_device::{AppState, CredentialFallback, PromptOutcome, PromptShowing};
use gatuno_preferences::{LockValues, ProtectedRead};
use gatuno_testkit::PendingPrompt;

use super::rig::{ANA, BIOMETRIC_ONLY, LOCK_OFF, LOCK_ON, LOCKED, OPEN, Rig, run};

const OTHER: &str = "223e4567-e89b-12d3-a456-426614174000";
const NO_FALLBACK: Change = Change::Credential(DeviceCredential::Denied);
const AT_ONCE: Change = Change::Grace(Grace::Immediately);
const LONGER: Change = Change::Grace(Grace::FifteenMinutes);
const FALLBACK: Change = Change::Credential(DeviceCredential::Allowed);

const REFUSALS: [(PromptOutcome, ChangeError); 8] = [
    (PromptOutcome::Cancelled, ChangeError::Dismissed),
    (PromptOutcome::LockedOut, ChangeError::LockedOut),
    (PromptOutcome::NoScreenLock, ChangeError::NoScreenLock),
    (
        PromptOutcome::NoBiometricsEnrolled,
        ChangeError::NoBiometricsEnrolled,
    ),
    (PromptOutcome::NoSensor, ChangeError::NoSensor),
    (PromptOutcome::Unavailable, ChangeError::Unavailable),
    (PromptOutcome::Failed, ChangeError::Failed),
    (PromptOutcome::NoUi, ChangeError::Interrupted),
];

/// Asks for `change` over `values` with a prompt that passes, and answers what it accepted.
async fn prompts_for(values: LockValues, change: Change) -> Vec<CredentialFallback> {
    let rig = Rig::with(values);
    rig.port.answer(PromptOutcome::Success);
    let page = rig.lock.open_page();
    page.change(change).await.expect("changed");
    rig.port.calls()
}

#[test]
fn the_switch_asks_for_what_unlocks_the_app() {
    let off_and_biometric = LockValues {
        mode: LOCK_OFF,
        ..BIOMETRIC_ONLY
    };
    let table = [
        (OPEN, LOCK_ON, CredentialFallback::Allowed),
        (LOCKED, LOCK_OFF, CredentialFallback::Allowed),
        (off_and_biometric, LOCK_ON, CredentialFallback::Denied),
        (BIOMETRIC_ONLY, LOCK_OFF, CredentialFallback::Denied),
    ];
    for (values, mode, accepted) in table {
        let asked = run(prompts_for(values, Change::Lock(mode)));
        assert_eq!(asked, [accepted]);
    }
}

#[test]
fn turning_the_fallback_off_asks_for_a_biometric_and_turning_it_on_takes_the_screen_lock_too() {
    for values in [LOCKED, OPEN] {
        let asked = run(prompts_for(values, NO_FALLBACK));
        assert_eq!(asked, [CredentialFallback::Denied]);
    }
    let asked = run(prompts_for(BIOMETRIC_ONLY, FALLBACK));
    assert_eq!(asked, [CredentialFallback::Allowed]);
}

fn with_grace(seconds: u32, values: LockValues) -> LockValues {
    LockValues {
        grace_seconds: seconds,
        ..values
    }
}

/// A longer time away before the lock makes it weaker, a shorter one does not.
#[test]
fn only_a_longer_grace_period_asks_and_for_what_unlocks_the_app() {
    let five = Change::Grace(Grace::FiveMinutes);
    let longer = [
        (60, LOCKED, CredentialFallback::Allowed),
        (0, BIOMETRIC_ONLY, CredentialFallback::Denied),
        (90, LOCKED, CredentialFallback::Allowed),
    ];
    for (seconds, values, accepted) in longer {
        let asked = run(prompts_for(with_grace(seconds, values), five));
        assert_eq!(asked, [accepted], "from {seconds}");
    }
    for seconds in [300, 301, 900] {
        let asked = run(prompts_for(with_grace(seconds, LOCKED), five));
        assert_eq!(asked, [], "from {seconds}");
    }
}

/// With a biometric that is gone, the screen lock turns the fallback on, and the rest follows.
#[test]
fn a_biometric_only_lock_whose_biometric_is_gone_has_a_way_out() {
    run(async {
        let rig = Rig::with(BIOMETRIC_ONLY);
        let page = rig.lock.open_page();
        rig.port.answer(PromptOutcome::NoBiometricsEnrolled);
        let off = page.change(Change::Lock(LOCK_OFF)).await;
        assert_eq!(off, Err(ChangeError::NoBiometricsEnrolled));
        rig.port.answer(PromptOutcome::Success);
        page.change(FALLBACK).await.expect("by the screen lock");
        rig.port.answer(PromptOutcome::Success);
        page.change(Change::Lock(LOCK_OFF)).await.expect("off");
        let asked = [
            CredentialFallback::Denied,
            CredentialFallback::Allowed,
            CredentialFallback::Allowed,
        ];
        assert_eq!(rig.port.calls(), asked);
        assert_eq!(rig.stored().mode, ProtectedRead::Value(LOCK_OFF));
    });
}

/// Two taps with no proof used to weaken the lock: the fallback on, then the longest grace period.
#[test]
fn taps_without_a_proof_leave_the_lock_as_strong_as_it_was() {
    run(async {
        let rig = Rig::with(BIOMETRIC_ONLY);
        let before = rig.values();
        let page = rig.lock.open_page();
        rig.port.answer(PromptOutcome::Cancelled);
        page.change(FALLBACK).await.expect_err("dismissed");
        rig.port.answer(PromptOutcome::Cancelled);
        page.change(LONGER).await.expect_err("dismissed");
        rig.port.answer(PromptOutcome::Cancelled);
        let off = page.change(Change::Lock(LOCK_OFF)).await;
        off.expect_err("dismissed");
        let last = rig.port.calls().pop();
        assert_eq!(last, Some(CredentialFallback::Denied), "still a biometric");
        assert_eq!((rig.values(), rig.stored()), (before, before));
    });
}

async fn refused(
    (values, change): (LockValues, Change),
    outcome: PromptOutcome,
    error: ChangeError,
) {
    let rig = Rig::with(values);
    let before = rig.values();
    rig.port.answer(outcome);
    let page = rig.lock.open_page();
    assert_eq!(page.change(change).await, Err(error));
    assert_eq!((rig.values(), rig.stored()), (before, before));
}

#[test]
fn only_a_success_writes() {
    for (outcome, error) in REFUSALS {
        run(refused((OPEN, Change::Lock(LOCK_ON)), outcome, error));
        run(refused((LOCKED, Change::Lock(LOCK_OFF)), outcome, error));
        run(refused((LOCKED, NO_FALLBACK), outcome, error));
        run(refused((BIOMETRIC_ONLY, FALLBACK), outcome, error));
        run(refused((LOCKED, LONGER), outcome, error));
    }
}

#[test]
fn a_change_that_already_holds_asks_for_nothing() {
    for change in [Change::Lock(LOCK_ON), NO_FALLBACK] {
        assert_eq!(run(prompts_for(BIOMETRIC_ONLY, change)), []);
    }
}

/// Every change is ignored on `page`, though none needs more than what the cover's prompt accepts.
async fn all_ignored(page: &Page) {
    for change in [Change::Lock(LOCK_OFF), NO_FALLBACK, FALLBACK, AT_ONCE] {
        assert_eq!(page.change(change).await, Err(ChangeError::Ignored));
    }
}

async fn tap_meanwhile(rig: &Rig, page: &Page, open: PendingPrompt) {
    rig.until(PromptShowing::Showing).await;
    all_ignored(page).await;
    open.release(PromptOutcome::Success);
}

/// `LOCK-C15`: no change goes on while a prompt shows, not even one that needs none.
#[test]
fn every_change_is_ignored_while_the_prompt_of_the_cover_shows() {
    run(async {
        let rig = Rig::with(LOCKED);
        let before = rig.values();
        let open = rig.port.pending();
        let page = rig.lock.open_page();
        let asking = rig.device.request_prompt(CredentialFallback::Allowed);
        let tapping = tap_meanwhile(&rig, &page, open);
        assert_eq!(tokio::join!(asking, tapping).0, PromptOutcome::Success);
        assert_eq!(rig.values(), before);
        assert_eq!(rig.port.calls().len(), 1);
    });
}

#[test]
fn a_second_tap_is_ignored_on_this_page_and_on_another() {
    run(async {
        let rig = Rig::with(LOCKED);
        let open = rig.port.pending();
        let (page, other) = (rig.lock.open_page(), rig.lock.open_page());
        // Neither waits for the first prompt to show: the first tap has the turn at once.
        let first = page.change(Change::Lock(LOCK_OFF));
        let second = page.change(NO_FALLBACK);
        let third = other.change(Change::Grace(Grace::FifteenMinutes));
        let passing = rig.once_showing(|| open.release(PromptOutcome::Success));
        let (first, second, third, ()) = tokio::join!(first, second, third, passing);
        assert_eq!(first, Ok(()));
        assert_eq!([second, third], [Err(ChangeError::Ignored); 2]);
        assert_eq!(rig.port.calls().len(), 1);
        let now = rig.values();
        assert_eq!(now.mode, ProtectedRead::Value(LOCK_OFF));
        assert_eq!(now.grace_seconds, ProtectedRead::Value(60));
    });
}

/// The turn comes back after a change that failed, was dropped, or passed.
#[test]
fn a_change_can_be_tried_again() {
    run(async {
        let rig = Rig::with(OPEN);
        let page = rig.lock.open_page();
        drop(page.change(Change::Lock(LOCK_ON)));
        rig.port.answer(PromptOutcome::Cancelled);
        rig.port.answer(PromptOutcome::Success);
        let ended = page.change(Change::Lock(LOCK_ON)).await;
        assert_eq!(ended, Err(ChangeError::Dismissed));
        page.change(Change::Lock(LOCK_ON)).await.expect("on");
        rig.port.answer(PromptOutcome::Success);
        page.change(Change::Lock(LOCK_OFF)).await.expect("off");
    });
}

/// Turns the lock off, with `meanwhile` between the tap and the success of its prompt.
async fn interrupted(meanwhile: impl FnOnce(&Rig, &Page)) {
    let rig = Rig::with(LOCKED);
    rig.sign_in(ANA);
    let before = rig.values();
    let open = rig.port.pending();
    let page = rig.lock.open_page();
    let during = || {
        meanwhile(&rig, &page);
        open.release(PromptOutcome::Success);
    };
    let ended = rig
        .change_while((&page, Change::Lock(LOCK_OFF)), during)
        .await;
    assert_eq!(ended, Some(ChangeError::Interrupted));
    assert_eq!((rig.values(), rig.stored()), (before, before));
    // Nothing of it is kept: the next change needs a proof of its own.
    let next = rig.lock.open_page().change(Change::Lock(LOCK_OFF)).await;
    assert!(next.is_err(), "{next:?}");
}

#[test]
fn a_proof_does_not_count_once_the_page_is_left_or_closed() {
    run(async {
        interrupted(|_, page| page.leave()).await;
        interrupted(|_, page| page.close()).await;
    });
}

fn away_and_back(rig: &Rig, _: &Page) {
    rig.moves_to(AppState::Background, 5);
    rig.moves_to(AppState::Foreground, 6);
}

#[test]
fn a_proof_does_not_count_after_time_in_the_background() {
    run(async {
        interrupted(|rig, _| rig.moves_to(AppState::Background, 5)).await;
        interrupted(away_and_back).await;
    });
}

#[test]
fn a_proof_does_not_count_for_another_user() {
    run(async {
        interrupted(|rig, _| rig.sign_in(OTHER)).await;
        interrupted(|rig, _| drop(rig.session.detach())).await;
    });
}

fn refreshed_then(rig: &Rig, open: PendingPrompt) {
    rig.sign_in(ANA);
    open.release(PromptOutcome::Success);
}

/// New tokens of the same user, as a refresh brings, take nothing from a proof.
#[test]
fn a_proof_counts_after_new_tokens_of_the_same_user() {
    run(async {
        let rig = Rig::with(LOCKED);
        rig.sign_in(ANA);
        let open = rig.port.pending();
        let page = rig.lock.open_page();
        let during = || refreshed_then(&rig, open);
        let ended = rig
            .change_while((&page, Change::Lock(LOCK_OFF)), during)
            .await;
        assert_eq!(ended, None);
    });
}

/// The caller goes away with its page, as a cleared `ViewModel` does, and the prompt outlives both.
#[test]
fn a_prompt_that_outlives_its_page_writes_nothing() {
    run(async {
        let rig = Rig::with(LOCKED);
        let before = rig.values();
        let open = rig.port.pending();
        let page = rig.lock.open_page();
        let change = tokio::spawn(page.change(Change::Lock(LOCK_OFF)));
        rig.until(PromptShowing::Showing).await;
        drop(page);
        let next = rig.lock.open_page();
        let ignored = next.change(Change::Lock(LOCK_OFF)).await;
        assert_eq!(ignored, Err(ChangeError::Ignored));
        open.release(PromptOutcome::Success);
        assert_eq!(change.await.expect("ends"), Err(ChangeError::Interrupted));
        assert_eq!((rig.values(), rig.stored()), (before, before));
    });
}

#[test]
fn nothing_starts_in_the_background_or_on_a_closed_page() {
    run(async {
        let rig = Rig::with(LOCKED);
        let page = rig.lock.open_page();
        rig.moves_to(AppState::Background, 5);
        all_ignored(&page).await;
        rig.moves_to(AppState::Foreground, 6);
        page.close();
        all_ignored(&page).await;
        assert_eq!(rig.port.calls(), []);
        assert_eq!(rig.values().mode, ProtectedRead::Value(LOCK_ON));
    });
}
