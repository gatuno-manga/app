//! Tests of the reachability binding: it goes through the bridge.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_core::{ErrorCode, ServerOrigin};
use gatuno_http::{Config, Reachability, ReplyFuture, SentRequest, TransportFailure};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError, TestAuth};
use tokio::runtime::{Builder, Runtime};

use super::{Http, ReachabilityListener};
use crate::gate::Gate;
use crate::stream::ListenerFailure;

/// Only reached when the binding is broken.
const LIMIT: Duration = Duration::from_secs(30);

/// A secret store with nothing in it.
#[derive(Debug)]
struct Empty;

impl SecretStore for Empty {
    fn read(&self, _: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(None)
    }
    fn write(&self, _: &SecretId, _: &Secret) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn delete(&self, _: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn clear_owner(&self, _: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

/// Notes each value it is told, and `None` for `closed`.
#[derive(Debug)]
struct Heard(Mutex<Sender<Option<Reachability>>>);

impl Heard {
    fn note(&self, told: Option<Reachability>) {
        let calls = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        calls.send(told).ok();
    }
}

impl ReachabilityListener for Heard {
    fn value(&self, reachability: Reachability) -> Result<(), ListenerFailure> {
        self.note(Some(reachability));
        Ok(())
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.note(None);
        Ok(())
    }
}

fn listener() -> (Arc<Heard>, Receiver<Option<Reachability>>) {
    let (calls, told) = channel();
    (Arc::new(Heard(Mutex::new(calls))), told)
}

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap()
}

/// Every request fails to connect.
fn offline(_: SentRequest) -> ReplyFuture {
    Box::pin(async { Err(TransportFailure::Offline) })
}

/// The binding over a client that starts at `start` and whose every request fails to connect,
/// and that client.
fn http(runtime: &Runtime, gate: Gate, start: Reachability) -> (Http, Arc<gatuno_http::Http>) {
    let _context = runtime.enter();
    let origin = ServerOrigin::new("https://gatuno.example").unwrap();
    let session =
        gatuno_session::Session::with_auth_state(Arc::new(Empty), origin, &TestAuth::SignedOut)
            .unwrap();
    // No server: no probe runs, so only the test changes the value.
    let config = Config::new(Arc::new(session), None, "device-1");
    let inner = gatuno_http::Http::with_reachability(config, start, offline);
    let inner = Arc::new(inner);
    let binding = Http {
        inner: Arc::clone(&inner),
        gate,
    };
    (binding, inner)
}

#[test]
fn the_listener_is_told_the_reachability_now_and_then_each_change() {
    let runtime = runtime();
    let gate = Gate::new(runtime.handle().clone());
    let (binding, inner) = http(&runtime, gate, Reachability::Reachable);
    let (heard, told) = listener();
    let subscription = binding.subscribe_reachability(heard).unwrap();
    assert_eq!(
        told.recv_timeout(LIMIT).unwrap(),
        Some(Reachability::Reachable)
    );
    inner.set_reachability(Reachability::Unreachable);
    assert_eq!(
        told.recv_timeout(LIMIT).unwrap(),
        Some(Reachability::Unreachable)
    );
    drop(subscription);
}

#[test]
fn a_subscriber_that_comes_late_is_told_the_value_as_it_stands() {
    let runtime = runtime();
    let gate = Gate::new(runtime.handle().clone());
    let (binding, _inner) = http(&runtime, gate, Reachability::Unreachable);
    let (heard, told) = listener();
    let subscription = binding.subscribe_reachability(heard).unwrap();
    assert_eq!(
        told.recv_timeout(LIMIT).unwrap(),
        Some(Reachability::Unreachable)
    );
    drop(subscription);
}

#[test]
fn the_listener_is_told_closed_when_the_client_is_gone() {
    let runtime = runtime();
    let gate = Gate::new(runtime.handle().clone());
    let (binding, inner) = http(&runtime, gate, Reachability::Reachable);
    let (heard, told) = listener();
    let subscription = binding.subscribe_reachability(heard).unwrap();
    assert_eq!(
        told.recv_timeout(LIMIT).unwrap(),
        Some(Reachability::Reachable)
    );
    drop((binding, inner));
    assert_eq!(told.recv_timeout(LIMIT).unwrap(), None);
    drop(subscription);
}

#[test]
fn a_refusing_gate_refuses_the_subscription() {
    let runtime = runtime();
    let gate = Gate::new(runtime.handle().clone());
    let (binding, _inner) = http(&runtime, gate.clone(), Reachability::Reachable);
    gate.refuse(ErrorCode::ChangingServer);
    let (heard, told) = listener();
    let refused = binding.subscribe_reachability(heard);
    assert_eq!(refused.err(), Some(ErrorCode::ChangingServer));
    assert!(
        told.recv_timeout(LIMIT).is_err(),
        "the listener is not called"
    );
}
