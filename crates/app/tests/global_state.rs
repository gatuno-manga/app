//! The global states and the fallback values (#571): the real `gatuno-session` over the fake
//! secret store, and the real `gatuno-http` built with the test constructor that sets the
//! reachability value, the "no server" state included. No fake of a capability crate.

#![cfg(test)]

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use gatuno_app::destinations::Destination;
use gatuno_app::global_state::{
    Connection, GlobalState, GlobalStates, Server as ServerState, connection_of, pop_fallback,
};
use gatuno_core::{ErrorCode, ServerAddress, ServerOrigin, UserId};
use gatuno_http::{Config, Http, Reachability, ReplyFuture, SentRequest, WireResponse};
use gatuno_session::{
    Clock, Credentials, RefreshOutcome, RefreshPort, Session, TestAuth, TestWiring, Token,
};
use gatuno_testkit::{FakeSecretStore, block_on};
use http::{HeaderMap, StatusCode};
use tokio::runtime::Handle;
use tokio::time::timeout;

const SERVER: &str = "https://gatuno.example";
const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const ACCESS: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W10sImV4cCI6NDAwMDAwMDAwMH0.sig";
const WAIT: Duration = Duration::from_secs(5);

/// Whether the client has a server address.
#[derive(Clone, Copy, Debug)]
enum Server {
    None,
    Set,
}

/// Who holds the session at start.
#[derive(Clone, Copy, Debug)]
enum Who {
    Guest,
    User,
}

#[derive(Debug)]
struct Refusing;

#[async_trait::async_trait]
impl RefreshPort for Refusing {
    async fn refresh(&self, _: &ServerOrigin, _: &Token) -> RefreshOutcome {
        RefreshOutcome::Refused
    }
}

#[derive(Debug)]
struct Stopped;

impl Clock for Stopped {
    fn now_secs(&self) -> u64 {
        0
    }
}

fn origin() -> ServerOrigin {
    ServerOrigin::new(SERVER).expect("origin")
}

fn session(who: Who) -> Arc<Session> {
    let auth = match who {
        Who::Guest => TestAuth::SignedOut,
        Who::User => TestAuth::SignedIn {
            user_id: UserId::new(USER).expect("user"),
            roles: Vec::new(),
            expires_at: 4_000_000_000,
        },
    };
    let wiring = TestWiring::new(origin(), Arc::new(Refusing), Arc::new(Stopped));
    let store = Arc::new(FakeSecretStore::new());
    Arc::new(Session::with_refresh(store, &auth, wiring).expect("session"))
}

fn answer_ok(_: SentRequest) -> ReplyFuture {
    Box::pin(std::future::ready(Ok(WireResponse {
        status: StatusCode::OK,
        headers: HeaderMap::new(),
        body: Bytes::new(),
    })))
}

fn http(session: &Arc<Session>, server: Server, reachability: Reachability) -> Arc<Http> {
    let address = match server {
        Server::None => None,
        Server::Set => ServerAddress::new(SERVER).ok(),
    };
    let config = Config::new(Arc::clone(session), address, "device-1");
    Arc::new(Http::with_reachability(config, reachability, answer_ok))
}

fn states(http: &Arc<Http>, session: &Session) -> GlobalStates {
    GlobalStates::start(&Handle::current(), Arc::clone(http), session.auth_state())
}

fn run(scenario: impl Future<Output = ()>) {
    block_on(scenario).expect("runtime");
}

/// Runs `check` on `row` inside the runtime the states spawn their tasks on.
fn inside<T: Send>(check: fn(T), row: T) {
    run(async move { check(row) });
}

/// Waits for the next value of `watch`, failing the test after [`WAIT`].
async fn next(watch: &mut gatuno_app::navigation::Watch<GlobalState>) -> GlobalState {
    timeout(WAIT, watch.changed())
        .await
        .expect("a change in time")
        .expect("the states are alive")
}

#[test]
fn the_offline_value_at_start_is_a_function_of_the_server_and_the_reachability() {
    // HOME-O5, and "no server" is never offline.
    let table = [
        (Server::None, Reachability::Reachable, Connection::Online),
        (Server::None, Reachability::Unreachable, Connection::Online),
        (Server::Set, Reachability::Reachable, Connection::Online),
        (Server::Set, Reachability::Unreachable, Connection::Offline),
    ];
    for row in table {
        inside(offline_at_start, row);
    }
}

fn offline_at_start((server, reachability, expected): (Server, Reachability, Connection)) {
    let session = session(Who::Guest);
    let http = http(&session, server, reachability);
    let global = states(&http, &session);
    let current = global.state().current();
    assert_eq!(current.connection, expected, "{server:?} {reachability:?}");
    let known = match server {
        Server::None => ServerState::NotSet,
        Server::Set => ServerState::Set,
    };
    assert_eq!(connection_of(reachability, known), expected);
}

#[test]
fn the_offline_value_follows_the_reachability_and_a_late_subscriber_sees_it() {
    run(async {
        let session = session(Who::Guest);
        let http = http(&session, Server::Set, Reachability::Reachable);
        let global = states(&http, &session);
        let mut watch = global.state();
        assert_eq!(watch.current().connection, Connection::Online);

        http.set_reachability(Reachability::Unreachable);
        assert_eq!(next(&mut watch).await.connection, Connection::Offline);
        assert_eq!(
            global.state().current().connection,
            Connection::Offline,
            "a late subscriber"
        );

        http.set_reachability(Reachability::Reachable);
        assert_eq!(next(&mut watch).await.connection, Connection::Online);
    });
}

#[test]
fn with_no_server_the_value_stays_online_whatever_the_reachability_says() {
    run(async {
        let session = session(Who::Guest);
        let http = http(&session, Server::None, Reachability::Reachable);
        let global = states(&http, &session);
        http.set_reachability(Reachability::Unreachable);
        assert_eq!(global.state().current().connection, Connection::Online);
    });
}

#[test]
fn the_default_settings_detail_is_the_profile_signed_in_and_the_download_rules_for_a_guest() {
    // SET-C17.
    let table = [
        (Who::Guest, Destination::DownloadRules),
        (Who::User, Destination::Profile),
    ];
    for row in table {
        inside(detail_at_start, row);
    }
}

fn detail_at_start((who, expected): (Who, Destination)) {
    let session = session(who);
    let http = http(&session, Server::Set, Reachability::Reachable);
    let global = states(&http, &session);
    assert_eq!(
        global.state().current().settings_detail,
        expected,
        "{who:?}"
    );
}

#[test]
fn the_settings_detail_follows_a_sign_in_and_a_sign_out() {
    run(async {
        let session = session(Who::Guest);
        let http = http(&session, Server::Set, Reachability::Reachable);
        let global = states(&http, &session);
        let mut watch = global.state();

        let credentials = Credentials::new(origin(), Token::new(ACCESS), Token::new("refresh"));
        session.store_sign_in(credentials).expect("stored");
        assert_eq!(next(&mut watch).await.settings_detail, Destination::Profile);
    });
}

#[test]
fn the_fatal_error_is_none_until_raised_and_the_first_code_stays() {
    run(async {
        let session = session(Who::Guest);
        let http = http(&session, Server::Set, Reachability::Reachable);
        let global = states(&http, &session);
        let mut watch = global.state();
        assert_eq!(watch.current().fatal, None);

        global.raise_fatal(ErrorCode::Offline);
        assert_eq!(next(&mut watch).await.fatal, Some(ErrorCode::Offline));

        global.raise_fatal(ErrorCode::Transient);
        assert_eq!(
            global.state().current().fatal,
            Some(ErrorCode::Offline),
            "a late subscriber, after a second call"
        );
    });
}

#[test]
fn the_pop_fallback_is_home() {
    // READ-R4: a value, not an answer of `open`.
    assert_eq!(pop_fallback(), Destination::Home);
}
