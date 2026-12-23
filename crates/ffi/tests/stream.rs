//! The bridge of `stream.rs` over a fake watchable value (#381): the first value, the values a
//! slow listener misses, release on cancel, and the end of the value.
//!
//! No test sleeps. A test waits on a channel for what the listener was told; the limit on each
//! wait only turns a bridge that never calls into a failure instead of a hang.

#![cfg(test)]

use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::thread;
use std::time::Duration;

use gatuno_core::ErrorCode;
use gatuno_ffi::gate::Gate;
use gatuno_ffi::stream::{Listener, ListenerFailure, Subscription, Watched};
use tokio::runtime::{Builder, Runtime};
use tokio::sync::watch;

/// Only reached when the bridge is broken.
const LIMIT: Duration = Duration::from_secs(30);

/// A watchable value of a test: the receiving end of a tokio watch, as the crates wrap it.
struct Fake(watch::Receiver<u32>);

impl Watched for Fake {
    type Value = u32;

    fn current(&self) -> u32 {
        *self.0.borrow()
    }

    async fn changed(&mut self) -> Option<u32> {
        self.0.changed().await.ok()?;
        Some(*self.0.borrow_and_update())
    }
}

/// What a listener was told, and `Released` for the moment the bridge dropped a [`Tracked`]
/// value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Told {
    Value(u32),
    Closed,
    Released,
}

/// A fake value that notes, in the channel of the listener, when the bridge drops it.
struct Tracked {
    value: Fake,
    calls: Sender<(Told, thread::ThreadId)>,
}

impl Watched for Tracked {
    type Value = u32;

    fn current(&self) -> u32 {
        self.value.current()
    }

    async fn changed(&mut self) -> Option<u32> {
        self.value.changed().await
    }
}

impl Drop for Tracked {
    fn drop(&mut self) {
        self.calls
            .send((Told::Released, thread::current().id()))
            .ok();
    }
}

/// What the listener of a test does in a call, after it noted the call.
type Hook = Box<dyn Fn(Told) -> Result<(), ListenerFailure> + Send>;

/// Notes each call, with the thread it came on, and then runs its hook.
struct Recorder {
    calls: Mutex<Sender<(Told, thread::ThreadId)>>,
    hook: Hook,
}

impl Recorder {
    fn note(&self, told: Told) -> Result<(), ListenerFailure> {
        let calls = self.calls.lock().unwrap_or_else(PoisonError::into_inner);
        // The test may have stopped listening; the call still returns.
        calls.send((told, thread::current().id())).ok();
        drop(calls);
        (self.hook)(told)
    }
}

impl Listener for Recorder {
    type Value = u32;

    fn value(&self, value: u32) -> Result<(), ListenerFailure> {
        self.note(Told::Value(value))
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.note(Told::Closed)
    }
}

/// A recorder with a hook, and the end the test reads its calls from.
fn recorder(hook: Hook) -> (Recorder, Receiver<(Told, thread::ThreadId)>) {
    let (calls, told) = channel();
    let calls = Mutex::new(calls);
    (Recorder { calls, hook }, told)
}

/// A recorder that returns at once.
fn quick() -> (Recorder, Receiver<(Told, thread::ThreadId)>) {
    recorder(Box::new(|_| Ok(())))
}

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap()
}

fn gate(runtime: &Runtime) -> Gate {
    Gate::new(runtime.handle().clone())
}

/// The next call, or a failure when none comes.
fn next(told: &Receiver<(Told, thread::ThreadId)>) -> Told {
    told.recv_timeout(LIMIT).expect("the listener is called").0
}

/// Waits until the fake value has no subscriber left, which is when the bridge dropped it.
fn released(runtime: &Runtime, value: &watch::Sender<u32>) {
    let closed = async { tokio::time::timeout(LIMIT, value.closed()).await };
    runtime
        .block_on(closed)
        .expect("the subscription is released");
}

#[test]
fn the_first_call_is_the_current_value_also_long_after_its_last_change() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    value.send_replace(2);
    value.send_replace(3);
    let (listener, told) = quick();
    let subscription = gate(&runtime).subscribe(Fake(value.subscribe()), listener);
    assert_eq!(next(&told), Told::Value(3));
    value.send_replace(4);
    assert_eq!(next(&told), Told::Value(4));
    value.send_replace(5);
    assert_eq!(next(&told), Told::Value(5));
    drop(subscription);
}

#[test]
fn each_subscriber_gets_the_current_value_first() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    let (first, told_first) = quick();
    let early = gate(&runtime).subscribe(Fake(value.subscribe()), first);
    assert_eq!(next(&told_first), Told::Value(1));
    value.send_replace(2);
    assert_eq!(next(&told_first), Told::Value(2));
    let (second, told_second) = quick();
    let late = gate(&runtime).subscribe(Fake(value.subscribe()), second);
    assert_eq!(next(&told_second), Told::Value(2));
    drop((early, late));
}

/// Tells the test that the first call is in, and stays in it until the test lets it go.
fn hold(told: Told, entered: &Sender<()>, may_return: &Mutex<Receiver<()>>) {
    if told == Told::Value(0) {
        entered.send(()).ok();
        let waiting = may_return.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.recv_timeout(LIMIT).ok();
    }
}

/// A hook that blocks in its first call until the test lets it go.
fn held_in_the_first_call() -> (Hook, Receiver<()>, Sender<()>) {
    let (entered, is_inside) = channel();
    let (let_go, may_return) = channel::<()>();
    let may_return = Mutex::new(may_return);
    let hook: Hook = Box::new(move |told| {
        hold(told, &entered, &may_return);
        Ok(())
    });
    (hook, is_inside, let_go)
}

#[test]
fn a_slow_listener_does_not_block_the_setter_and_gets_the_last_value() {
    let runtime = runtime();
    let value = watch::Sender::new(0);
    let (hook, is_inside, let_go) = held_in_the_first_call();
    let (listener, told) = recorder(hook);
    let subscription = gate(&runtime).subscribe(Fake(value.subscribe()), listener);
    is_inside.recv_timeout(LIMIT).expect("the first call");
    // The listener is still inside its first call: none of these waits for it.
    (1..=100).for_each(|step| {
        value.send_replace(step);
    });
    let_go.send(()).unwrap();
    assert_eq!(next(&told), Told::Value(0));
    assert_eq!(
        next(&told),
        Told::Value(100),
        "the values between are skipped"
    );
    drop(subscription);
}

#[test]
fn cancelling_releases_the_watched_value() {
    let runtime = runtime();
    let value = watch::Sender::new(7);
    assert_eq!(value.receiver_count(), 0);
    let (listener, told) = quick();
    let subscription = gate(&runtime)
        .subscribe(Fake(value.subscribe()), listener)
        .unwrap();
    assert_eq!(next(&told), Told::Value(7));
    assert_eq!(value.receiver_count(), 1);
    subscription.cancel();
    released(&runtime, &value);
    assert_eq!(value.receiver_count(), 0);
    // The listener went with the task and was not told `closed`: the subscriber left.
    assert_eq!(
        told.recv_timeout(LIMIT).map(|(call, _)| call),
        Err(RecvTimeoutError::Disconnected)
    );
    value.send_replace(8);
    subscription.cancel();
}

#[test]
fn dropping_the_handle_releases_the_watched_value() {
    let runtime = runtime();
    let value = watch::Sender::new(7);
    let (listener, told) = quick();
    let subscription = gate(&runtime).subscribe(Fake(value.subscribe()), listener);
    assert_eq!(next(&told), Told::Value(7));
    assert_eq!(value.receiver_count(), 1);
    drop(subscription);
    released(&runtime, &value);
    assert_eq!(value.receiver_count(), 0);
}

#[test]
fn two_subscribers_are_released_one_by_one() {
    let runtime = runtime();
    let value = watch::Sender::new(7);
    let (first, told_first) = quick();
    let (second, told_second) = quick();
    let stays = gate(&runtime).subscribe(Fake(value.subscribe()), first);
    let leaves = gate(&runtime)
        .subscribe(Fake(value.subscribe()), second)
        .unwrap();
    assert_eq!(next(&told_first), Told::Value(7));
    assert_eq!(next(&told_second), Told::Value(7));
    assert_eq!(value.receiver_count(), 2);
    leaves.cancel();
    // The channel of the one that left ends when the bridge dropped its listener and value.
    assert!(told_second.recv_timeout(LIMIT).is_err());
    assert_eq!(value.receiver_count(), 1);
    value.send_replace(8);
    assert_eq!(next(&told_first), Told::Value(8));
    drop(stays);
}

#[test]
fn cancelling_does_not_wait_for_a_call_in_flight() {
    let runtime = runtime();
    let value = watch::Sender::new(0);
    let (hook, is_inside, let_go) = held_in_the_first_call();
    let (listener, told) = recorder(hook);
    let subscription = gate(&runtime)
        .subscribe(Fake(value.subscribe()), listener)
        .unwrap();
    is_inside.recv_timeout(LIMIT).expect("the first call");
    value.send_replace(1);
    // On its own thread, so a cancel that waited for the call would fail the test, not hang it.
    let (done, returned) = channel();
    let canceller = thread::spawn(move || {
        subscription.cancel();
        done.send(()).ok();
    });
    returned
        .recv_timeout(LIMIT)
        .expect("cancel returns while the listener is still inside its call");
    let_go.send(()).unwrap();
    released(&runtime, &value);
    canceller.join().unwrap();
    let calls: Vec<Told> = told.iter().map(|(call, _)| call).collect();
    assert_eq!(calls, [Told::Value(0)], "no call starts after the cancel");
}

#[test]
fn a_listener_may_cancel_its_own_subscription_inside_a_call() {
    let runtime = runtime();
    let value = watch::Sender::new(0);
    let own: Arc<OnceLock<Arc<Subscription>>> = Arc::new(OnceLock::new());
    let (ready, is_ready) = channel::<()>();
    let is_ready = Mutex::new(is_ready);
    let held = Arc::clone(&own);
    let (listener, told) = recorder(Box::new(move |_| {
        let waiting = is_ready.lock().unwrap_or_else(PoisonError::into_inner);
        waiting.recv_timeout(LIMIT).ok();
        drop(waiting);
        held.get().into_iter().for_each(|mine| mine.cancel());
        Ok(())
    }));
    let subscription = gate(&runtime)
        .subscribe(Fake(value.subscribe()), listener)
        .unwrap();
    own.set(subscription).unwrap();
    ready.send(()).unwrap();
    released(&runtime, &value);
    let calls: Vec<Told> = told.iter().map(|(call, _)| call).collect();
    assert_eq!(calls, [Told::Value(0)]);
}

#[test]
fn the_listener_is_told_when_the_owner_of_the_value_is_dropped() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    let (listener, told) = quick();
    let subscription = gate(&runtime).subscribe(Fake(value.subscribe()), listener);
    assert_eq!(next(&told), Told::Value(1));
    value.send_replace(2);
    drop(value);
    assert_eq!(next(&told), Told::Value(2), "the last value comes first");
    assert_eq!(next(&told), Told::Closed);
    assert!(told.recv_timeout(LIMIT).is_err(), "closed is the last call");
    drop(subscription);
}

#[test]
fn the_listener_is_told_when_the_runtime_stops() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    let (listener, told) = quick();
    let subscription = gate(&runtime).subscribe(Fake(value.subscribe()), listener);
    assert_eq!(next(&told), Told::Value(1));
    drop(runtime);
    assert_eq!(next(&told), Told::Closed);
    assert_eq!(value.receiver_count(), 0);
    drop(subscription);
}

/// A tracked value over `value`, a listener, and the one channel both write to.
fn tracked(value: &watch::Sender<u32>) -> (Tracked, Recorder, Receiver<(Told, thread::ThreadId)>) {
    let (listener, told) = quick();
    let calls = listener
        .calls
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone();
    let value = Fake(value.subscribe());
    (Tracked { value, calls }, listener, told)
}

#[test]
fn the_value_is_released_before_the_listener_is_told_closed() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    let (watched, listener, told) = tracked(&value);
    let subscription = gate(&runtime).subscribe(watched, listener);
    assert_eq!(next(&told), Told::Value(1));
    drop(runtime);
    assert_eq!(next(&told), Told::Released);
    assert_eq!(next(&told), Told::Closed);
    drop(subscription);
}

#[test]
fn a_subscription_made_after_the_runtime_stopped_is_told_closed_at_once() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    let gate = gate(&runtime);
    drop(runtime);
    let (listener, told) = quick();
    let subscription = gate.subscribe(Fake(value.subscribe()), listener);
    let calls: Vec<Told> = told.iter().map(|(call, _)| call).collect();
    assert_eq!(calls, [Told::Closed]);
    assert_eq!(value.receiver_count(), 0);
    assert!(subscription.is_ok());
}

#[test]
fn a_refusing_gate_starts_no_subscription() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    let gate = gate(&runtime);
    gate.refuse(ErrorCode::ChangingServer);
    let (listener, told) = quick();
    let refused = gate.subscribe(Fake(value.subscribe()), listener);
    assert_eq!(refused.err(), Some(ErrorCode::ChangingServer));
    assert_eq!(value.receiver_count(), 0);
    assert!(
        told.recv_timeout(LIMIT).is_err(),
        "the listener is not called"
    );
}

#[test]
fn a_subscription_goes_on_when_the_gate_closes_later() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    let gate = gate(&runtime);
    let (listener, told) = quick();
    let subscription = gate.subscribe(Fake(value.subscribe()), listener);
    assert_eq!(next(&told), Told::Value(1));
    gate.refuse(ErrorCode::ChangingServer);
    value.send_replace(2);
    assert_eq!(next(&told), Told::Value(2));
    drop(subscription);
}

#[test]
fn a_listener_that_fails_is_told_the_next_value() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    let (listener, told) = recorder(Box::new(|_| Err(ListenerFailure::Failed)));
    let subscription = gate(&runtime).subscribe(Fake(value.subscribe()), listener);
    assert_eq!(next(&told), Told::Value(1));
    value.send_replace(2);
    assert_eq!(next(&told), Told::Value(2));
    drop(value);
    assert_eq!(next(&told), Told::Closed);
    drop(subscription);
}

#[test]
fn a_listener_that_panics_is_not_called_again_and_releases_the_value() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    // Every call panics. A `closed` told while the first panic unwinds would abort the process.
    let (listener, told) = recorder(Box::new(|_| panic!("the listener of the test panics")));
    let subscription = gate(&runtime).subscribe(Fake(value.subscribe()), listener);
    released(&runtime, &value);
    let calls: Vec<Told> = told.iter().map(|(call, _)| call).collect();
    assert_eq!(calls, [Told::Value(1)]);
    drop(subscription);
}

#[test]
fn calls_come_on_the_runtime_never_on_the_thread_that_subscribed() {
    let runtime = runtime();
    let value = watch::Sender::new(1);
    let (listener, told) = quick();
    let subscription = gate(&runtime).subscribe(Fake(value.subscribe()), listener);
    let (first, thread_of_first) = told.recv_timeout(LIMIT).unwrap();
    assert_eq!(first, Told::Value(1));
    assert_ne!(thread_of_first, thread::current().id());
    value.send_replace(2);
    let (_, thread_of_second) = told.recv_timeout(LIMIT).unwrap();
    assert_ne!(thread_of_second, thread::current().id());
    drop(subscription);
}
