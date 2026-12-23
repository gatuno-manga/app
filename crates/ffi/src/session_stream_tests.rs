//! Tests of the auth state binding: what crosses, and that it goes through the bridge.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_core::{ErrorCode, ServerOrigin, UserId};
use gatuno_session::TestAuth;
use tokio::runtime::{Builder, Runtime};
use uniffi::Lower;

use super::{AuthState, AuthStateListener, Scripted, Session};
use crate::UniFfiTag;
use crate::gate::Gate;
use crate::stream::ListenerFailure;

/// Only reached when the binding is broken.
const LIMIT: Duration = Duration::from_secs(30);

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";

/// Notes each state it is told, and `None` for `closed`.
#[derive(Debug)]
struct Heard(Mutex<Sender<Option<AuthState>>>);

impl Heard {
    fn note(&self, told: Option<AuthState>) {
        let calls = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        calls.send(told).ok();
    }
}

impl AuthStateListener for Heard {
    fn value(&self, state: AuthState) -> Result<(), ListenerFailure> {
        self.note(Some(state));
        Ok(())
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.note(None);
        Ok(())
    }
}

fn listener() -> (Arc<Heard>, Receiver<Option<AuthState>>) {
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

fn origin() -> ServerOrigin {
    ServerOrigin::new("https://gatuno.example").unwrap()
}

fn signed_in() -> TestAuth {
    TestAuth::SignedIn {
        user_id: UserId::new(USER).unwrap(),
        roles: vec!["admin".to_owned(), "user".to_owned()],
        expires_at: 4_000_000_000,
    }
}

/// The binding over a session that starts in `auth`, and that session.
fn session(gate: Gate, auth: &TestAuth) -> (Session, Arc<gatuno_session::Session>) {
    let store = Session::secret_store(Arc::new(Scripted(Mutex::new(Ok(None)))));
    let inner = gatuno_session::Session::with_auth_state(store, origin(), auth).unwrap();
    let inner = Arc::new(inner);
    let binding = Session {
        inner: Arc::clone(&inner),
        gate,
    };
    (binding, inner)
}

fn lowered(state: AuthState) -> Vec<u8> {
    let mut buffer = Vec::new();
    <AuthState as Lower<UniFfiTag>>::write(state, &mut buffer);
    buffer
}

fn holds(buffer: &[u8], text: &str) -> bool {
    buffer
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[test]
fn the_listener_is_told_who_is_signed_in_and_then_each_change() {
    let runtime = runtime();
    let (binding, inner) = session(Gate::new(runtime.handle().clone()), &signed_in());
    let (heard, told) = listener();
    let subscription = binding.subscribe_auth_state(heard).unwrap();
    let who = AuthState::SignedIn {
        user_id: UserId::new(USER).unwrap(),
        roles: vec!["admin".to_owned(), "user".to_owned()],
    };
    assert_eq!(told.recv_timeout(LIMIT).unwrap(), Some(who));
    drop(inner.detach());
    assert_eq!(
        told.recv_timeout(LIMIT).unwrap(),
        Some(AuthState::SignedOut)
    );
    drop(subscription);
}

#[test]
fn a_signed_out_session_is_told_first_and_closed_when_the_session_is_gone() {
    let runtime = runtime();
    let (binding, inner) = session(Gate::new(runtime.handle().clone()), &TestAuth::SignedOut);
    let (heard, told) = listener();
    let subscription = binding.subscribe_auth_state(heard).unwrap();
    assert_eq!(
        told.recv_timeout(LIMIT).unwrap(),
        Some(AuthState::SignedOut)
    );
    drop((binding, inner));
    assert_eq!(told.recv_timeout(LIMIT).unwrap(), None);
    drop(subscription);
}

#[test]
fn no_token_crosses_with_the_auth_state() {
    let runtime = runtime();
    let (binding, inner) = session(Gate::new(runtime.handle().clone()), &signed_in());
    let (heard, told) = listener();
    let subscription = binding.subscribe_auth_state(heard).unwrap();
    let state = told.recv_timeout(LIMIT).unwrap().unwrap();
    let crossed = lowered(state);
    let access = inner.access_token_for(&origin()).unwrap();
    let refresh = inner.refresh_token_for(&origin()).unwrap();
    assert!(holds(&crossed, USER), "the user id crosses");
    assert!(holds(&crossed, "admin"), "the roles cross");
    assert!(!holds(&crossed, access.expose()));
    assert!(!holds(&crossed, refresh.expose()));
    // The payload part of the access token alone would also give the claims away.
    let payload = access.expose().split('.').nth(1).unwrap();
    assert!(!holds(&crossed, payload));
    drop(subscription);
}

#[test]
fn a_refusing_gate_refuses_the_subscription() {
    let runtime = runtime();
    let gate = Gate::new(runtime.handle().clone());
    let (binding, _inner) = session(gate.clone(), &TestAuth::SignedOut);
    gate.refuse(ErrorCode::ChangingServer);
    let (heard, told) = listener();
    let refused = binding.subscribe_auth_state(heard);
    assert_eq!(refused.err(), Some(ErrorCode::ChangingServer));
    assert!(
        told.recv_timeout(LIMIT).is_err(),
        "the listener is not called"
    );
}
