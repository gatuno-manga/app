//! Kotlin opens the page, reads its state and calls its commands on the main thread: none of them
//! waits for the secret store.

use std::sync::{Arc, mpsc};
use std::thread;

use gatuno_app_lock::domain::{Change, Grace};
use gatuno_session::SecretStore;

use super::rig::{LIMIT, LOCK_OFF, LOCKED, Rig, run};
use super::slow_store::SlowStore;

/// Everything the main thread does with a page; `done` is told at the end.
fn main_thread(rig: &Rig, done: &mpsc::Sender<()>) {
    let page = rig.lock.open_page();
    drop(page.change(Change::Grace(Grace::Immediately)));
    drop(page.change(Change::Lock(LOCK_OFF)));
    drop(page.watch());
    assert_eq!(page.state().lock, LOCKED.mode);
    page.leave();
    page.close();
    done.send(()).expect("told");
}

#[test]
fn nothing_waits_for_a_write_to_the_secret_store() {
    run(async {
        let slow = Arc::new(SlowStore::default());
        let store: Arc<dyn SecretStore> = slow.clone();
        let rig = Arc::new(Rig::over(LOCKED, Arc::clone(&slow.inner), &store));
        let waiting = slow.shut();
        drop(
            rig.lock
                .open_page()
                .change(Change::Grace(Grace::ThirtySeconds)),
        );
        waiting.recv_timeout(LIMIT).expect("the write waits");
        let (done, finished) = mpsc::channel();
        let shared = Arc::clone(&rig);
        let commands = thread::spawn(move || main_thread(&shared, &done));
        let returned = finished.recv_timeout(LIMIT);
        slow.release();
        commands.join().expect("commands");
        assert_eq!(returned, Ok(()), "a call waited");
    });
}
