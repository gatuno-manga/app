//! Tests of the probe screen object (#587). They run only with the `test-probes` feature:
//! `cargo test -p gatuno-ffi --features test-probes`.

use std::sync::mpsc::{Sender, channel};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use tokio::runtime::{Builder, Runtime};

use super::{
    Arc, ErrorCode, Gate, ListenerFailure, ProbeScreen, ProbeScreenState, ProbeScreenStateListener,
    watch,
};

/// Only reached when the probe is broken.
const LIMIT: Duration = Duration::from_secs(30);

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(1)
        .enable_time()
        .build()
        .unwrap()
}

/// Notes each state it is told.
#[derive(Debug)]
struct Heard(Mutex<Sender<ProbeScreenState>>);

impl ProbeScreenStateListener for Heard {
    fn value(&self, state: ProbeScreenState) -> Result<(), ListenerFailure> {
        let told = self
            .0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        told.send(state).ok();
        Ok(())
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        Ok(())
    }
}

async fn closed_in_time(live: watch::Sender<u32>) -> bool {
    tokio::time::timeout(LIMIT, ProbeScreen::none_left(live))
        .await
        .is_ok()
}

#[test]
fn a_screen_starts_from_its_input_and_a_command_changes_its_state() {
    let runtime = runtime();
    let live = watch::Sender::new(0);
    let screen = ProbeScreen::open(Gate::new(runtime.handle().clone()), &live, 3);
    assert_eq!(screen.state(), Ok(ProbeScreenState { start: 3, total: 3 }));
    assert_eq!(screen.add(4), Ok(()));
    assert_eq!(screen.state(), Ok(ProbeScreenState { start: 3, total: 7 }));
}

#[test]
fn a_subscriber_is_told_the_current_state_and_then_the_change() {
    let runtime = runtime();
    let live = watch::Sender::new(0);
    let screen = ProbeScreen::open(Gate::new(runtime.handle().clone()), &live, 1);
    let (told, heard) = channel();
    let subscription = screen
        .subscribe_state(Arc::new(Heard(Mutex::new(told))))
        .unwrap();
    let first = heard.recv_timeout(LIMIT).unwrap();
    assert_eq!(first, ProbeScreenState { start: 1, total: 1 });
    screen.add(2).unwrap();
    let second = heard.recv_timeout(LIMIT).unwrap();
    assert_eq!(second, ProbeScreenState { start: 1, total: 3 });
    subscription.cancel();
}

#[test]
fn the_count_is_zero_only_when_the_object_and_its_subscription_are_gone() {
    let runtime = runtime();
    let live = watch::Sender::new(0);
    let screen = ProbeScreen::open(Gate::new(runtime.handle().clone()), &live, 0);
    let (told, _heard) = channel();
    let subscription = screen
        .subscribe_state(Arc::new(Heard(Mutex::new(told))))
        .unwrap();
    assert_eq!(*live.borrow(), 1);
    drop(screen);
    // The subscription still holds the state: a leaked one would keep the count at one.
    assert_eq!(*live.borrow(), 1);
    subscription.cancel();
    assert!(runtime.block_on(closed_in_time(live.clone())));
    assert_eq!(*live.borrow(), 0);
}

#[test]
fn a_refusing_gate_fails_the_state_the_command_and_the_subscription() {
    let runtime = runtime();
    let gate = Gate::new(runtime.handle().clone());
    let screen = ProbeScreen::open(gate.clone(), &watch::Sender::new(0), 0);
    gate.refuse(ErrorCode::ChangingServer);
    let (told, _heard) = channel();
    assert_eq!(screen.state(), Err(ErrorCode::ChangingServer));
    assert_eq!(screen.add(1), Err(ErrorCode::ChangingServer));
    let refused = screen.subscribe_state(Arc::new(Heard(Mutex::new(told))));
    assert_eq!(refused.err(), Some(ErrorCode::ChangingServer));
}
