//! What the page shows, and that it follows its sources.

use gatuno_app_lock::Page;
use gatuno_app_lock::domain::{
    Change, DeviceCredential, Grace, LockChoices, PromptOpen, ScreenLock, State,
};
use gatuno_device::{CanAuthenticate, PromptOutcome};
use gatuno_testkit::PendingPrompt;

use super::rig::{BIOMETRIC_ONLY, LOCK_OFF, LOCK_ON, OPEN, Rig, run};

/// The state once the stream of `page` tells one that is `wanted`.
async fn until(page: &Page, wanted: impl Fn(&State) -> bool) -> State {
    let mut states = page.watch();
    let found = states.wait_for(wanted).await.expect("the page is alive");
    *found
}

#[test]
fn the_state_is_whole_at_the_first_read() {
    run(async {
        let rig = Rig::with(BIOMETRIC_ONLY);
        let wanted = State {
            lock: LOCK_ON,
            credential: DeviceCredential::Denied,
            grace: Some(Grace::OneMinute),
            screen_lock: ScreenLock::Present,
            prompt: PromptOpen::NotShowing,
            choices: LockChoices::Kept,
        };
        assert_eq!(rig.lock.open_page().state(), wanted);
    });
}

/// `LOCK-C10`: the shell reads the value again on each resume.
#[test]
fn an_open_page_follows_the_screen_lock_of_the_device() {
    run(async {
        let rig = Rig::with(OPEN);
        let page = rig.lock.open_page();
        rig.device.set_can_authenticate(CanAuthenticate::Nothing);
        until(&page, |state| state.screen_lock == ScreenLock::Absent).await;
        let only_pin = CanAuthenticate::DeviceCredentialOnly;
        rig.device.set_can_authenticate(only_pin);
        until(&page, |state| state.screen_lock == ScreenLock::Present).await;
    });
}

/// The other page shows the prompt and still the stored value, and then the prompt passes.
async fn seen_by(other: &Page, open: PendingPrompt) {
    let state = until(other, |state| state.prompt == PromptOpen::Showing).await;
    assert_eq!(state.lock, LOCK_OFF);
    open.release(PromptOutcome::Success);
}

/// Two tabs can each hold a page.
#[test]
fn a_change_shows_on_every_open_page_once_it_is_stored() {
    run(async {
        let rig = Rig::with(OPEN);
        let (page, other) = (rig.lock.open_page(), rig.lock.open_page());
        let open = rig.port.pending();
        let showing = seen_by(&other, open);
        let (changed, ()) = tokio::join!(page.change(Change::Lock(LOCK_ON)), showing);
        changed.expect("on");
        until(&other, |state| state.lock == LOCK_ON).await;
        until(&other, |state| state.prompt == PromptOpen::NotShowing).await;
    });
}

#[test]
fn a_closed_page_leaves_the_other_one_working() {
    run(async {
        let rig = Rig::with(BIOMETRIC_ONLY);
        let (page, other) = (rig.lock.open_page(), rig.lock.open_page());
        page.close();
        rig.port.answer(PromptOutcome::Success);
        let allow = Change::Credential(DeviceCredential::Allowed);
        other.change(allow).await.expect("allowed");
        let allowed = |state: &State| state.credential == DeviceCredential::Allowed;
        until(&other, allowed).await;
    });
}
