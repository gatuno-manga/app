//! What happens while a change waits for a slow store: a proof still belongs to its change.

use std::sync::Arc;
use std::sync::mpsc::Receiver;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use gatuno_app_lock::Page;
use gatuno_app_lock::domain::{Change, ChangeError, Grace};
use gatuno_device::{PromptOutcome, PromptShowing};
use gatuno_preferences::{LockSnapshot, ProtectedRead};
use gatuno_session::{Owner, SecretStore};

use super::rig::{LIMIT, LOCK_OFF, LOCK_ON, LOCKED, Rig, run};
use super::slow_store::SlowStore;

type Ended = tokio::task::JoinHandle<Result<(), ChangeError>>;

fn slow_rig() -> (Arc<SlowStore>, Rig) {
    let slow = Arc::new(SlowStore::default());
    let store: Arc<dyn SecretStore> = slow.clone();
    let rig = Rig::over(LOCKED, Arc::clone(&slow.inner), &store);
    (slow, rig)
}

fn turn_off(page: &Page) -> Ended {
    tokio::spawn(page.change(Change::Lock(LOCK_OFF)))
}

fn is_waiting(calls: &Receiver<()>) {
    calls.recv_timeout(LIMIT).expect("a call waits");
}

#[test]
fn no_prompt_opens_for_a_page_left_while_the_values_are_read_again() {
    run(async {
        let (slow, rig) = slow_rig();
        slow.inner.fail_next_calls_transient(Owner::Preferences, 3);
        rig.settings.refresh_lock();
        rig.port.answer(PromptOutcome::Success);
        let page = rig.lock.open_page();
        let calls = slow.shut();
        let change = turn_off(&page);
        is_waiting(&calls);
        page.leave();
        slow.release();
        assert_eq!(change.await.expect("ends"), Err(ChangeError::Interrupted));
        assert_eq!(rig.port.calls(), []);
    });
}

/// Reads the values again on another thread, as the lock state machine does, and so holds their
/// turn while the store is shut.
fn reads_again(rig: &Rig) -> JoinHandle<LockSnapshot> {
    let settings = Arc::clone(&rig.settings);
    thread::spawn(move || settings.refresh_lock())
}

#[test]
fn a_page_left_while_the_write_waits_for_its_turn_writes_nothing() {
    run(async {
        let (slow, rig) = slow_rig();
        let before = rig.values();
        let open = rig.port.pending();
        let page = rig.lock.open_page();
        let change = turn_off(&page);
        rig.until(PromptShowing::Showing).await;
        let calls = slow.shut();
        let refresh = reads_again(&rig);
        is_waiting(&calls);
        open.release(PromptOutcome::Success);
        rig.until(PromptShowing::NotShowing).await;
        // Time for a check made too early to pass.
        tokio::time::sleep(Duration::from_millis(200)).await;
        page.leave();
        slow.release();
        assert_eq!(change.await.expect("ends"), Err(ChangeError::Interrupted));
        refresh.join().expect("read");
        assert_eq!((rig.values(), rig.stored()), (before, before));
    });
}

#[test]
fn a_second_tap_is_ignored_until_the_proven_value_is_stored() {
    run(async {
        let (slow, rig) = slow_rig();
        rig.port.answer(PromptOutcome::Success);
        let (page, other) = (rig.lock.open_page(), rig.lock.open_page());
        let calls = slow.shut();
        let change = turn_off(&page);
        is_waiting(&calls);
        assert_eq!(rig.port.calls().len(), 1);
        let grace = page.change(Change::Grace(Grace::FiveMinutes));
        let switch = other.change(Change::Lock(LOCK_ON));
        slow.release();
        assert_eq!(change.await.expect("ends"), Ok(()));
        assert_eq!(grace.await, Err(ChangeError::Ignored));
        assert_eq!(switch.await, Err(ChangeError::Ignored));
        assert_eq!(rig.stored().mode, ProtectedRead::Value(LOCK_OFF));
        assert_eq!(rig.port.calls().len(), 1);
    });
}
