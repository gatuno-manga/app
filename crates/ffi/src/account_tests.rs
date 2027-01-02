//! Tests of the profile summary binding: what crosses, and that it goes through the bridge.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{ErrorCode, ServerOrigin};
use gatuno_http::{
    Config, Http, Reachability, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_session::{
    Credentials, Owner, Secret, SecretId, SecretStore, SecretStoreError, TestAuth, Token,
};
use gatuno_store::{Database, Migrations};
use http::{HeaderMap, StatusCode};
use tokio::runtime::{Builder, Runtime};
use uniffi::Lower;

use super::{Account, ProfileSummary, ProfileSummaryListener};
use crate::UniFfiTag;
use crate::gate::Gate;
use crate::stream::ListenerFailure;

/// Only reached when the binding is broken.
const LIMIT: Duration = Duration::from_secs(30);

const SERVER: &str = "https://gatuno.example";
const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
/// An access token that names [`USER`].
const ACCESS: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
const EMAIL: &str = "ana.lima@example.com";
const FIRST_AVATAR: &str = "https://cdn.example/ana-1.png";
const SECOND_AVATAR: &str = "https://cdn.example/ana-2.png";

/// Notes each summary it is told, and `None` for `closed`.
#[derive(Debug)]
struct Heard(Mutex<Sender<Option<ProfileSummary>>>);

impl Heard {
    fn note(&self, told: Option<ProfileSummary>) {
        let calls = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        calls.send(told).ok();
    }
}

impl ProfileSummaryListener for Heard {
    fn value(&self, summary: ProfileSummary) -> Result<(), ListenerFailure> {
        self.note(Some(summary));
        Ok(())
    }

    fn closed(&self) -> Result<(), ListenerFailure> {
        self.note(None);
        Ok(())
    }
}

type Told = Receiver<Option<ProfileSummary>>;

fn listener() -> (Arc<Heard>, Told) {
    let (calls, told) = channel();
    (Arc::new(Heard(Mutex::new(calls))), told)
}

/// The next call of the listener.
fn next(told: &Told) -> Option<ProfileSummary> {
    told.recv_timeout(LIMIT).unwrap()
}

/// Whether the listener is told `wanted`, now or after other summaries.
fn told_at_last(told: &Told, wanted: &ProfileSummary) -> bool {
    std::iter::repeat_with(|| told.recv_timeout(LIMIT))
        .map_while(Result::ok)
        .any(|summary| summary.as_ref() == Some(wanted))
}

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

/// What the server of a test answers when the profile is asked for.
#[derive(Debug, Clone, Copy)]
enum Server {
    /// It cannot be reached.
    Down,
    /// The profile, with this avatar.
    Avatar(&'static str),
}

/// Written by hand, as the testkit is out of reach below `src/`: the fields the profile reads, and
/// the ban, which the api does not send.
fn profile_with(avatar: &str) -> String {
    format!(
        r#"{{"data": {{"id": "{USER}", "email": "{EMAIL}", "name": "Ana Lima",
        "roles": [{{"id": "r1", "name": "moderator", "maxWeightSensitiveContent": 0}}], "isBanned": true, "suspensionReason": "spam",
        "createdAt": "2024-05-06T07:08:09.000Z", "profileImageUrl": "{avatar}"}}}}"#
    )
}

fn answer(server: Server) -> ReplyFuture {
    let reply = match server {
        Server::Down => Err(TransportFailure::Offline),
        Server::Avatar(avatar) => Ok(WireResponse {
            status: StatusCode::OK,
            headers: HeaderMap::new(),
            body: Bytes::from(profile_with(avatar)),
        }),
    };
    Box::pin(async move { reply })
}

/// The binding over a signed-out session, a scripted server and an in-memory store.
struct Rig {
    binding: Account,
    session: Arc<gatuno_session::Session>,
    server: Arc<Mutex<Server>>,
}

fn origin() -> ServerOrigin {
    ServerOrigin::new(SERVER).unwrap()
}

fn rig(runtime: &Runtime, gate: Gate) -> Rig {
    let _context = runtime.enter();
    let session =
        gatuno_session::Session::with_auth_state(Arc::new(Empty), origin(), &TestAuth::SignedOut);
    let session = Arc::new(session.unwrap());
    let server = Arc::new(Mutex::new(Server::Down));
    let script = Arc::clone(&server);
    let config = Config::new(Arc::clone(&session), Some(origin().into()), "device-1");
    let http = Http::with_reachability(config, Reachability::Reachable, move |_: SentRequest| {
        answer(*script.lock().unwrap_or_else(PoisonError::into_inner))
    });
    let sets = [gatuno_account::Account::set()];
    let wiring = gatuno_account::Wiring {
        database: Arc::new(Database::open_in_memory(&sets).unwrap()),
        session: Arc::clone(&session),
        http: Arc::new(http),
    };
    Rig {
        binding: Account::open(gate, wiring),
        session,
        server,
    }
}

impl Rig {
    fn serve(&self, server: Server) {
        *self.server.lock().unwrap_or_else(PoisonError::into_inner) = server;
    }

    fn sign_in(&self) {
        let held = Credentials::new(origin(), Token::new(ACCESS), Token::new("refresh"));
        self.session.store_sign_in(held).unwrap();
    }

    fn sign_out(&self) {
        drop(self.session.detach());
    }
}

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap()
}

fn showing(avatar: &str) -> ProfileSummary {
    ProfileSummary::SignedIn {
        display_name: Some("Ana Lima".to_owned()),
        avatar_url: Some(avatar.to_owned()),
    }
}

fn no_profile() -> ProfileSummary {
    ProfileSummary::SignedIn {
        display_name: None,
        avatar_url: None,
    }
}

#[test]
fn a_sign_out_deletes_the_cache_so_the_summary_after_a_sign_in_with_no_server_shows_no_profile() {
    let runtime = runtime();
    let rig = rig(&runtime, Gate::new(runtime.handle().clone()));
    let (heard, told) = listener();
    let subscription = rig.binding.subscribe_profile_summary(heard).unwrap();
    assert_eq!(next(&told), Some(ProfileSummary::Guest));
    // A first sign-in fills the cache.
    rig.serve(Server::Avatar(FIRST_AVATAR));
    rig.sign_in();
    assert!(told_at_last(&told, &showing(FIRST_AVATAR)));
    rig.sign_out();
    assert!(told_at_last(&told, &ProfileSummary::Guest));
    // Signed in again with the server down: the sign-out deleted the cached profile, so the
    // summary is the signed-in user with nothing to show.
    rig.serve(Server::Down);
    rig.sign_in();
    assert_eq!(next(&told), Some(no_profile()));
    rig.serve(Server::Avatar(SECOND_AVATAR));
    runtime.block_on(rig.binding.inner.refresh()).unwrap();
    assert_eq!(next(&told), Some(showing(SECOND_AVATAR)));
    rig.sign_out();
    assert_eq!(next(&told), Some(ProfileSummary::Guest));
    drop(subscription);
}

/// A rig whose user is signed in and whose profile was fetched.
fn signed_in(runtime: &Runtime, gate: Gate) -> Rig {
    let rig = rig(runtime, gate);
    rig.serve(Server::Avatar(FIRST_AVATAR));
    rig.sign_in();
    runtime.block_on(rig.binding.inner.refresh()).unwrap();
    rig
}

#[test]
fn a_late_subscriber_is_told_the_current_summary_first() {
    let runtime = runtime();
    let rig = signed_in(&runtime, Gate::new(runtime.handle().clone()));
    let (heard, told) = listener();
    let subscription = rig.binding.subscribe_profile_summary(heard).unwrap();
    assert_eq!(next(&told), Some(showing(FIRST_AVATAR)));
    drop(subscription);
}

fn lowered(summary: ProfileSummary) -> Vec<u8> {
    let mut buffer = Vec::new();
    <ProfileSummary as Lower<UniFfiTag>>::write(summary, &mut buffer);
    buffer
}

fn holds(buffer: &[u8], text: &str) -> bool {
    buffer
        .windows(text.len())
        .any(|window| window == text.as_bytes())
}

#[test]
fn only_the_name_and_the_avatar_cross_with_the_summary() {
    let runtime = runtime();
    let rig = signed_in(&runtime, Gate::new(runtime.handle().clone()));
    let (heard, told) = listener();
    let subscription = rig.binding.subscribe_profile_summary(heard).unwrap();
    let summary = next(&told).unwrap();
    // No `..`: a field added to the summary, a Boolean included, stops this from compiling.
    let ProfileSummary::SignedIn {
        display_name,
        avatar_url,
    } = summary.clone()
    else {
        panic!("signed in");
    };
    let fields: (Option<String>, Option<String>) = (display_name, avatar_url);
    assert_eq!(showing(FIRST_AVATAR), summary);
    assert!(fields.0.is_some());
    let crossed = lowered(summary);
    let private = [EMAIL, "moderator", "spam", "2024-05-06", USER];
    assert_eq!(private.map(|text| holds(&crossed, text)), [false; 5]);
    drop(subscription);
}

#[test]
fn a_refusing_gate_refuses_the_subscription() {
    let runtime = runtime();
    let gate = Gate::new(runtime.handle().clone());
    let rig = rig(&runtime, gate.clone());
    gate.refuse(ErrorCode::ChangingServer);
    let (heard, told) = listener();
    let refused = rig.binding.subscribe_profile_summary(heard);
    assert_eq!(refused.err(), Some(ErrorCode::ChangingServer));
    assert!(told.try_recv().is_err(), "the listener is not called");
}

#[test]
fn the_listener_is_told_closed_when_the_account_object_is_gone() {
    let runtime = runtime();
    let rig = rig(&runtime, Gate::new(runtime.handle().clone()));
    let (heard, told) = listener();
    let subscription = rig.binding.subscribe_profile_summary(heard).unwrap();
    assert_eq!(next(&told), Some(ProfileSummary::Guest));
    drop(rig);
    assert_eq!(next(&told), None);
    drop(subscription);
}
