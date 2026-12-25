//! Kotlin sends commands on the main thread: none may wait for a lock that is held while the
//! secret store or `SQLite` works.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::JoinHandle;

use gatuno_book_requests::domain::{Field, Stage};
use gatuno_book_requests::{BookRequests, Wiring};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError};
use tokio::runtime::Handle;

use crate::common::{
    ANA_TOKEN, LIMIT, closed_port, fill, open, parts, run, sign_in, store, wait_for,
};

type Gate = Arc<(Mutex<bool>, Condvar)>;

/// A secret store that takes its time to write, as the Android one can.
#[derive(Debug)]
struct Slow {
    gate: Gate,
    writing: Mutex<Sender<()>>,
}

impl SecretStore for Slow {
    fn read(&self, _: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(None)
    }

    fn write(&self, _: &SecretId, _: &Secret) -> Result<(), SecretStoreError> {
        let writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        writing.send(()).ok();
        drop(writing);
        wait_for(&self.gate);
        Ok(())
    }

    fn delete(&self, _: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }

    fn clear_owner(&self, _: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

fn use_every_member(requests: &BookRequests) -> Stage {
    let (list, form) = (requests.open_list(), requests.open_form());
    list.load_more();
    list.refresh();
    list.retry();
    drop(list.state());
    fill(&form);
    form.set(Field::Reason, "why");
    form.submit();
    let stage = form.state().stage;
    form.close();
    list.close();
    stage
}

/// Uses every member on a thread of its own, as the main thread of the app.
fn main_thread(wiring: Wiring) -> (JoinHandle<()>, Receiver<Stage>) {
    let (told, done) = channel();
    let work = move || {
        let runtime = wiring.runtime.clone();
        let _context = runtime.enter();
        let requests = BookRequests::build(wiring);
        told.send(use_every_member(&requests)).ok();
    };
    (std::thread::spawn(work), done)
}

fn slow() -> (Slow, Gate, Receiver<()>) {
    let gate: Gate = Arc::default();
    let (writing, started) = channel();
    let writing = Mutex::new(writing);
    let held = Arc::clone(&gate);
    (Slow { gate, writing }, held, started)
}

#[test]
fn no_member_waits_for_the_secret_store_or_the_database() {
    run(async {
        let (slow, gate, started) = slow();
        let server = closed_port();
        let (session, http) = parts(&server, Arc::new(slow), None);
        let database = store();
        let wiring = Wiring {
            database: Arc::clone(&database),
            session: Arc::clone(&session),
            http,
            runtime: Handle::current(),
        };
        let signing = std::thread::spawn(move || sign_in(&session, &server, ANA_TOKEN));
        started.recv_timeout(LIMIT).expect("the write started");
        // The session is locked by the write; the store is locked here.
        let busy = database.connection();
        let (main, done) = main_thread(wiring);
        let stage = done.recv_timeout(LIMIT / 3);
        drop(busy);
        open(&gate);
        signing.join().expect("signed in");
        main.join().expect("the commands ran");
        assert_eq!(stage, Ok(Stage::Submitting));
    });
}
