//! The retry after a 401 and the refresh call, over reqwest against the `HttpMock` of the
//! testkit, with a session whose refresh port is this client's. The waits of the 409 run on the
//! paused-time runner over the scripted transport.

use std::error::Error;
use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{ErrorCode, ServerAddress, ServerOrigin, UserId};
use gatuno_http::{
    Config, Http, HttpError, Reachability, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_session::{
    Clock, Cookies, RefreshOutcome, RefreshPort, Secret, Session, TestAuth, TestWiring, Token,
};
use gatuno_testkit::time::{Instant, sleep, timeout};
use gatuno_testkit::wiremock::matchers::{header, method, path};
use gatuno_testkit::wiremock::{Mock, MockServer, Request, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, block_on_paused};
use http::{HeaderMap, HeaderValue, StatusCode};
use tokio::task::JoinHandle;

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const SERVER: &str = "https://gatuno.example";
const REFRESH: &str = "/auth/refresh";
/// URLs that get no bearer token.
const EXCLUDED: [&str; 6] = [
    "/auth/signin",
    "/auth/signup",
    REFRESH,
    "/auth/mfa/verify-login",
    "/s3/covers/1.png",
    "/api/auth/signin",
];
/// An access token of `USER`, as a refresh hands out.
const NEW_ACCESS: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W10sImV4cCI6NDAwMDAwMDAwMX0.sig";

/// The late-bound port `Core` uses (#380): the session is built before the client.
#[derive(Debug, Default)]
struct LatePort(OnceLock<Arc<dyn RefreshPort>>);

#[async_trait::async_trait]
impl RefreshPort for LatePort {
    async fn refresh(&self, origin: &ServerOrigin, token: &Token) -> RefreshOutcome {
        match self.0.get() {
            Some(port) => port.refresh(origin, token).await,
            None => RefreshOutcome::Transient,
        }
    }
}

#[derive(Debug)]
struct Stopped;

impl Clock for Stopped {
    fn now_secs(&self) -> u64 {
        0
    }
}

struct App {
    http: Arc<Http>,
    session: Arc<Session>,
    port: Arc<dyn RefreshPort>,
}

fn signed_in() -> Result<TestAuth, Box<dyn Error>> {
    Ok(TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    })
}

fn try_app(
    server: &str,
    auth: &TestAuth,
    build: impl FnOnce(Config) -> Result<Http, Box<dyn Error>>,
) -> Result<App, Box<dyn Error>> {
    let address = ServerAddress::new(server)?;
    let origin = address.origin().clone();
    let late = Arc::new(LatePort::default());
    let wiring = TestWiring::new(origin.clone(), late.clone(), Arc::new(Stopped));
    let store = Arc::new(FakeSecretStore::new());
    let session = Arc::new(Session::with_refresh(store, auth, wiring)?);
    session.store_cookies(Cookies::new(origin, Secret::new(b"sid=abc".to_vec())))?;
    let http = Arc::new(build(Config::new(
        Arc::clone(&session),
        Some(address),
        "device-1",
    ))?);
    let port = http.refresh_port();
    late.0.set(Arc::clone(&port)).map_err(|_| "set twice")?;
    Ok(App {
        http,
        session,
        port,
    })
}

fn try_real(server: &str, auth: &TestAuth) -> Result<App, Box<dyn Error>> {
    try_app(server, auth, |config| Ok(Http::build(config)?))
}

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(block_on(future)?)
}

/// The helpers return `Result`; a test unwraps them here, where `expect` is allowed.
macro_rules! run {
    ($future:expr) => {
        try_run($future).expect("runtime")
    };
}
macro_rules! auth {
    () => {
        signed_in().expect("setup")
    };
}
macro_rules! app {
    ($server:expr) => {
        try_real(&$server.uri(), &auth!()).expect("setup")
    };
}

fn renewed() -> ResponseTemplate {
    ResponseTemplate::new(201).set_body_raw(
        format!(r#"{{"accessToken":"{NEW_ACCESS}","refreshToken":"rotated"}}"#),
        "application/json",
    )
}

fn json(status: u16, body: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(body.to_owned(), "application/json")
}

fn in_progress() -> ResponseTemplate {
    json(409, r#"{"statusCode":409,"code":"REFRESH_IN_PROGRESS"}"#)
}

async fn refresh_answers(server: &MockServer, template: ResponseTemplate, times: u64) {
    Mock::given(method("POST"))
        .and(path(REFRESH))
        .respond_with(template)
        .expect(times)
        .mount(server)
        .await;
}

/// `route` answers 200 to the new token and 401 to anything else.
async fn guarded(server: &MockServer, route: &str) {
    Mock::given(path(route))
        .and(header("authorization", format!("Bearer {NEW_ACCESS}")))
        .respond_with(ResponseTemplate::new(200))
        .mount(server)
        .await;
    answers(server, route, ResponseTemplate::new(401)).await;
}

async fn answers(server: &MockServer, route: &str, template: ResponseTemplate) {
    Mock::given(path(route))
        .respond_with(template)
        .mount(server)
        .await;
}

async fn seen(server: &MockServer, route: &str) -> Vec<Request> {
    let all = server.received_requests().await.unwrap_or_default();
    all.into_iter()
        .filter(|request| request.url.path() == route)
        .collect()
}

fn header_of<'req>(request: &'req Request, name: &str) -> Option<&'req str> {
    request
        .headers
        .get(name)
        .and_then(|value| value.to_str().ok())
}

async fn status_of(http: &Http, route: &str) -> Result<u16, HttpError> {
    http.get(route)
        .send()
        .await
        .map(|response| response.status().as_u16())
}

async fn outcome(app: &App, server: &str) -> RefreshOutcome {
    let Ok(origin) = ServerOrigin::new(server) else {
        return RefreshOutcome::Transient;
    };
    app.port.refresh(&origin, &Token::new("held")).await
}

fn spawned(app: &App, route: &'static str) -> JoinHandle<Result<u16, HttpError>> {
    let http = Arc::clone(&app.http);
    tokio::spawn(async move { status_of(&http, route).await })
}

async fn assert_all_200(calls: Vec<JoinHandle<Result<u16, HttpError>>>) {
    for call in calls {
        assert_eq!(call.await.ok(), Some(Ok(200)));
    }
}

#[test]
fn with_a_base_path_the_refresh_call_and_the_retry_go_under_it() {
    run!(async {
        let api = HttpMock::start().await;
        guarded(api.server(), "/api/books").await;
        Mock::given(method("POST"))
            .and(path("/api/auth/refresh"))
            .respond_with(renewed())
            .expect(1)
            .mount(api.server())
            .await;
        let app = try_real(&format!("{}/api", api.uri()), &auth!()).expect("setup");
        assert_eq!(status_of(&app.http, "/books").await, Ok(200));
        assert_eq!(seen(api.server(), "/api/books").await.len(), 2);
    });
}

#[test]
fn with_a_base_path_a_wrong_code_is_still_not_retried() {
    run!(async {
        let api = HttpMock::start().await;
        let route = "/api/auth/mfa/totp/disable";
        answers(api.server(), route, ResponseTemplate::new(401)).await;
        refresh_answers(api.server(), renewed(), 0).await;
        let app = try_real(&format!("{}/api", api.uri()), &auth!()).expect("setup");
        let refused = app.http.post("/auth/mfa/totp/disable").send().await;
        assert_eq!(
            refused.err().map(HttpError::code),
            Some(ErrorCode::Unauthorized)
        );
        assert_eq!(seen(api.server(), route).await.len(), 1);
    });
}

#[test]
fn a_401_is_refreshed_once_and_the_request_retried_once() {
    run!(async {
        let api = HttpMock::start().await;
        guarded(api.server(), "/book-requests").await;
        refresh_answers(api.server(), renewed(), 1).await;
        let app = app!(api);
        let reply = app.http.post("/book-requests").body("payload").send().await;
        assert_eq!(reply.expect("retried").status().as_u16(), 200);
        let requests = seen(api.server(), "/book-requests").await;
        assert_eq!(requests.len(), 2);
        assert!(requests.iter().all(|sent| sent.body == b"payload"));
    });
}

#[test]
fn the_refresh_call_carries_the_refresh_cookie_and_no_bearer() {
    run!(async {
        let api = HttpMock::start().await;
        guarded(api.server(), "/books").await;
        refresh_answers(api.server(), renewed(), 1).await;
        let app = app!(api);
        status_of(&app.http, "/books").await.expect("retried");
        let calls = seen(api.server(), REFRESH).await;
        let call = calls.first().expect("no refresh");
        assert_eq!(header_of(call, "cookie"), Some("refreshToken=refresh"));
        assert_eq!(header_of(call, "authorization"), None);
        assert_eq!(header_of(call, "x-client-platform"), Some("mobile"));
        assert_eq!(header_of(call, "x-device-id"), Some("device-1"));
        let origin = ServerOrigin::new(&api.uri()).expect("origin");
        let held = app.session.refresh_token_for(&origin);
        assert_eq!(held, Some(Token::new("rotated")));
    });
}

#[test]
fn concurrent_401s_share_one_refresh() {
    run!(async {
        let api = HttpMock::start().await;
        guarded(api.server(), "/books").await;
        let slow = renewed().set_delay(Duration::from_millis(300));
        refresh_answers(api.server(), slow, 1).await;
        let app = app!(api);
        let calls: Vec<_> = (0..5).map(|_| spawned(&app, "/books")).collect();
        assert_all_200(calls).await;
    });
}

#[test]
fn a_second_401_is_unauthorized_after_one_refresh() {
    run!(async {
        let api = HttpMock::start().await;
        answers(api.server(), "/books", ResponseTemplate::new(401)).await;
        refresh_answers(api.server(), renewed(), 1).await;
        let app = app!(api);
        let error = status_of(&app.http, "/books").await.expect_err("401");
        assert_eq!(error.code(), ErrorCode::Unauthorized);
        assert_eq!(seen(api.server(), "/books").await.len(), 2);
    });
}

/// Each route answers 401 with no refresh; returns the `Authorization` headers it got.
async fn refused_without_refresh(route: &str) -> Vec<bool> {
    let api = HttpMock::start().await;
    answers(api.server(), route, ResponseTemplate::new(401)).await;
    if route != REFRESH {
        refresh_answers(api.server(), renewed(), 0).await;
    }
    let Ok(app) = try_real(&api.uri(), &signed_in().unwrap_or(TestAuth::SignedOut)) else {
        return Vec::new();
    };
    let reply = app.http.post(route).send().await;
    assert_eq!(
        reply.err().map(HttpError::code),
        Some(ErrorCode::Unauthorized),
        "{route}"
    );
    let sent = seen(api.server(), route).await;
    sent.iter()
        .map(|request| header_of(request, "authorization").is_some())
        .collect()
}

async fn assert_bearer_on(routes: &[&str], sent: &[bool]) {
    for route in routes {
        assert_eq!(refused_without_refresh(route).await, sent, "{route}");
    }
}

#[test]
fn the_excluded_urls_get_no_bearer_and_no_refresh() {
    run!(assert_bearer_on(&EXCLUDED, &[false]));
}

#[test]
fn the_two_mfa_calls_carry_the_bearer_and_are_not_retried() {
    let routes = ["/auth/mfa/totp/verify-setup", "/auth/mfa/totp/disable"];
    run!(assert_bearer_on(&routes, &[true]));
}

#[test]
fn a_401_to_a_guest_is_not_refreshed() {
    run!(async {
        let api = HttpMock::start().await;
        answers(api.server(), "/books", ResponseTemplate::new(401)).await;
        refresh_answers(api.server(), renewed(), 0).await;
        let app = try_real(&api.uri(), &TestAuth::SignedOut).expect("setup");
        let error = status_of(&app.http, "/books").await.expect_err("401");
        assert_eq!(error.code(), ErrorCode::Unauthorized);
    });
}

#[test]
fn a_401_to_the_callers_own_authorization_is_not_refreshed() {
    run!(async {
        let api = HttpMock::start().await;
        answers(api.server(), "/books", ResponseTemplate::new(401)).await;
        refresh_answers(api.server(), renewed(), 0).await;
        let app = app!(api);
        let request = app.http.get("/books").header("authorization", "Bearer own");
        let error = request.send().await.expect_err("401");
        assert_eq!(error.code(), ErrorCode::Unauthorized);
    });
}

async fn failed_refresh(template: ResponseTemplate) -> (Option<HttpError>, u64) {
    let api = HttpMock::start().await;
    answers(api.server(), "/books", ResponseTemplate::new(401)).await;
    refresh_answers(api.server(), template, 1).await;
    let Ok(app) = try_real(&api.uri(), &signed_in().unwrap_or(TestAuth::SignedOut)) else {
        return (None, 0);
    };
    let error = status_of(&app.http, "/books").await.err();
    (error, app.session.session_ended().current())
}

#[test]
fn a_refused_refresh_fails_the_request_with_session_ended() {
    run!(async {
        let (error, ended) = failed_refresh(ResponseTemplate::new(401)).await;
        assert_eq!(error, Some(HttpError::SessionEnded));
        assert_eq!(ended, 1);
    });
}

/// The status a caller of `any_status` gets for a 401, with the refresh answering `refresh`.
async fn any_status_after(refresh: u16) -> Result<u16, HttpError> {
    let api = HttpMock::start().await;
    answers(api.server(), "/books", ResponseTemplate::new(401)).await;
    refresh_answers(api.server(), ResponseTemplate::new(refresh), 1).await;
    let app = try_real(&api.uri(), &signed_in().unwrap_or(TestAuth::SignedOut));
    let app = app.map_err(|_| HttpError::NoServer)?;
    let sent = app.http.get("/books").any_status().send().await;
    sent.map(|answer| answer.status().as_u16())
}

#[test]
fn any_status_answers_the_401_when_the_refresh_fails_for_now_only() {
    run!(async {
        assert_eq!(any_status_after(500).await, Ok(401));
        assert_eq!(any_status_after(401).await, Err(HttpError::SessionEnded));
    });
}

#[test]
fn a_transient_refresh_failure_fails_the_request_as_transient() {
    run!(async {
        let (error, ended) = failed_refresh(ResponseTemplate::new(500)).await;
        assert_eq!(error, Some(HttpError::Transient));
        assert_eq!(ended, 0);
    });
}

#[test]
fn a_token_replaced_while_the_request_ran_is_retried_without_a_refresh() {
    run!(async {
        let api = HttpMock::start().await;
        let late = ResponseTemplate::new(401).set_delay(Duration::from_millis(500));
        Mock::given(path("/books"))
            .and(header("authorization", format!("Bearer {NEW_ACCESS}")))
            .respond_with(ResponseTemplate::new(200))
            .mount(api.server())
            .await;
        answers(api.server(), "/books", late).await;
        refresh_answers(api.server(), renewed(), 1).await;
        let app = app!(api);
        let call = spawned(&app, "/books");
        sleep(Duration::from_millis(100)).await;
        app.session.refresh().await.expect("the other refresh");
        assert_eq!(call.await.expect("joined"), Ok(200));
    });
}

#[test]
fn cancelling_the_request_does_not_cancel_its_refresh() {
    run!(async {
        let api = HttpMock::start().await;
        answers(api.server(), "/books", ResponseTemplate::new(401)).await;
        let slow = renewed().set_delay(Duration::from_millis(500));
        refresh_answers(api.server(), slow, 1).await;
        let app = app!(api);
        let cut = timeout(Duration::from_millis(200), status_of(&app.http, "/books")).await;
        assert!(cut.is_err(), "the refresh was still running");
        sleep(Duration::from_millis(800)).await;
        let origin = ServerOrigin::new(&api.uri()).expect("origin");
        let held = app.session.refresh_token_for(&origin);
        assert_eq!(held, Some(Token::new("rotated")));
    });
}

/// What the port answers when the refresh endpoint answers `template`.
async fn answer_to(template: ResponseTemplate) -> RefreshOutcome {
    let api = HttpMock::start().await;
    refresh_answers(api.server(), template, 1).await;
    let Ok(app) = try_real(&api.uri(), &TestAuth::SignedOut) else {
        return RefreshOutcome::Transient;
    };
    outcome(&app, &api.uri()).await
}

async fn assert_answers(templates: Vec<ResponseTemplate>, expected: RefreshOutcome) {
    for (index, template) in templates.into_iter().enumerate() {
        assert_eq!(answer_to(template).await, expected, "answer {index}");
    }
}

#[test]
fn a_401_and_the_apis_403_are_refused() {
    let csrf = r#"{"statusCode":403,"error":"Forbidden","message":"Invalid CSRF token"}"#;
    let templates = vec![ResponseTemplate::new(401), json(403, csrf)];
    run!(assert_answers(templates, RefreshOutcome::Refused));
}

#[test]
fn every_other_answer_is_transient() {
    let html = ResponseTemplate::new(403).set_body_raw("<html>blocked</html>", "text/html");
    let templates = vec![
        html,
        json(403, r#"{"message":"blocked"}"#),
        json(403, r#"{"statusCode":403}"#),
        ResponseTemplate::new(429),
        ResponseTemplate::new(500),
        ResponseTemplate::new(503),
        json(409, r#"{"statusCode":409,"code":"OTHER"}"#),
        json(200, r#"{"accessToken":"only"}"#),
        ResponseTemplate::new(200).set_body_raw("<html></html>", "text/html"),
    ];
    run!(assert_answers(templates, RefreshOutcome::Transient));
}

#[test]
fn a_refresh_that_times_out_is_transient() {
    run!(async {
        let slow = renewed().set_delay(Duration::from_secs(5));
        assert_eq!(answer_to(slow).await, RefreshOutcome::Transient);
    });
}

#[test]
fn a_redirect_off_the_server_is_transient_and_not_followed() {
    run!(async {
        let other = HttpMock::start().await;
        answers(other.server(), REFRESH, ResponseTemplate::new(401)).await;
        let moved = ResponseTemplate::new(307)
            .insert_header("location", format!("{}{REFRESH}", other.uri()).as_str());
        assert_eq!(answer_to(moved).await, RefreshOutcome::Transient);
        assert!(seen(other.server(), REFRESH).await.is_empty());
    });
}

#[test]
fn a_network_error_is_transient_and_marks_the_server_unreachable() {
    run!(async {
        // Nothing listens on port 1.
        let server = "http://127.0.0.1:1";
        let app = try_real(server, &TestAuth::SignedOut).expect("setup");
        assert_eq!(outcome(&app, server).await, RefreshOutcome::Transient);
        let reachability = app.http.reachability().current();
        assert_eq!(reachability, Reachability::Unreachable);
    });
}

#[test]
fn another_origin_than_the_server_is_sent_nothing() {
    run!(async {
        let (api, other) = (HttpMock::start().await, HttpMock::start().await);
        let app = app!(api);
        assert_eq!(outcome(&app, &other.uri()).await, RefreshOutcome::Transient);
        assert!(seen(other.server(), REFRESH).await.is_empty());
    });
}

#[test]
fn a_409_is_retried_once_and_the_second_answer_counts() {
    run!(async {
        let api = HttpMock::start().await;
        Mock::given(path(REFRESH))
            .respond_with(in_progress().insert_header("retry-after", "0"))
            .up_to_n_times(1)
            .mount(api.server())
            .await;
        answers(api.server(), REFRESH, renewed()).await;
        let app = try_real(&api.uri(), &TestAuth::SignedOut).expect("setup");
        assert!(matches!(
            outcome(&app, &api.uri()).await,
            RefreshOutcome::Renewed(_)
        ));
        assert_eq!(seen(api.server(), REFRESH).await.len(), 2);
    });
}

/// A client whose every call fails with `failure`, on the scripted transport.
fn try_failing(failure: TransportFailure, auth: &TestAuth) -> Result<App, Box<dyn Error>> {
    try_app(SERVER, auth, |config| {
        Ok(Http::with_reachability(
            config,
            Reachability::Reachable,
            failing(failure),
        ))
    })
}

fn failing(
    failure: TransportFailure,
) -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static {
    move |_sent| Box::pin(std::future::ready(Err(failure)))
}

async fn outcome_of_failure(failure: TransportFailure) -> RefreshOutcome {
    let Ok(app) = try_failing(failure, &TestAuth::SignedOut) else {
        return RefreshOutcome::Refused;
    };
    outcome(&app, SERVER).await
}

#[test]
fn only_a_refused_certificate_is_told_apart_among_the_transport_failures() {
    let expected = [
        (TransportFailure::Tls, RefreshOutcome::Untrusted),
        (TransportFailure::Offline, RefreshOutcome::Transient),
        (TransportFailure::Transient, RefreshOutcome::Transient),
        (TransportFailure::TooLarge, RefreshOutcome::Transient),
    ];
    for (failure, wanted) in expected {
        let answered = block_on_paused(outcome_of_failure(failure)).expect("runtime");
        assert_eq!(answered, wanted, "{failure:?}");
    }
}

async fn renewed_after_tls_failure() -> Result<(), HttpError> {
    let Ok(app) = try_failing(TransportFailure::Tls, &auth!()) else {
        return Ok(());
    };
    let origin = ServerOrigin::new(SERVER).map_err(|_| HttpError::InvalidRequest)?;
    let session = Arc::clone(&app.session);
    let refused = session.access_token_for(&origin).ok_or(HttpError::Stale)?;
    gatuno_http::refresh::renew(session, origin, refused).await
}

#[test]
fn a_refused_certificate_during_the_refresh_reaches_the_caller_as_the_tls_error() {
    let renewed = block_on_paused(renewed_after_tls_failure()).expect("runtime");
    assert_eq!(renewed, Err(HttpError::Tls));
}

fn held_lock(wait: Option<&'static str>) -> WireResponse {
    let mut headers = HeaderMap::new();
    if let Some(seconds) = wait {
        headers.insert("retry-after", HeaderValue::from_static(seconds));
    }
    WireResponse {
        status: StatusCode::CONFLICT,
        headers,
        body: Bytes::from_static(br#"{"code":"REFRESH_IN_PROGRESS"}"#),
    }
}

/// A client whose every answer is a 409 with `wait`, on the scripted transport.
fn try_locked(wait: Option<&'static str>) -> Result<App, Box<dyn Error>> {
    try_app(SERVER, &TestAuth::SignedOut, |config| {
        Ok(Http::with_reachability(
            config,
            Reachability::Reachable,
            answering(wait),
        ))
    })
}

fn answering(
    wait: Option<&'static str>,
) -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static {
    move |_sent| Box::pin(std::future::ready(Ok(held_lock(wait))))
}

/// How long the port waits between its two calls, how many calls it made and what it answered.
async fn waited(wait: Option<&'static str>) -> (Duration, usize, RefreshOutcome) {
    let Ok(app) = try_locked(wait) else {
        return (Duration::ZERO, 0, RefreshOutcome::Refused);
    };
    let start = Instant::now();
    let answered = outcome(&app, SERVER).await;
    (start.elapsed(), app.http.recorded().len(), answered)
}

#[test]
fn the_wait_of_a_409_follows_retry_after_with_a_default_and_a_cap() {
    for (header_value, seconds) in [(None, 1), (Some("2"), 2), (Some("60"), 5), (Some("x"), 1)] {
        let (wait, calls, answered) = block_on_paused(waited(header_value)).expect("runtime");
        assert_eq!(wait.as_secs(), seconds, "{header_value:?}");
        assert_eq!(calls, 2);
        assert_eq!(answered, RefreshOutcome::Transient);
    }
}

#[test]
fn a_401_on_a_stream_is_refreshed_once_and_the_request_retried_once() {
    run!(async {
        let api = HttpMock::start().await;
        guarded(api.server(), "/books").await;
        refresh_answers(api.server(), renewed(), 1).await;
        let app = app!(api);
        let download = app.http.get("/books").send_stream().await;
        assert_eq!(download.expect("retried").status().as_u16(), 200);
        assert_eq!(seen(api.server(), "/books").await.len(), 2);
    });
}

fn plain(status: u16, body: String) -> WireResponse {
    WireResponse {
        status: StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
        headers: HeaderMap::new(),
        body: Bytes::from(body),
    }
}

/// `/books` is throttled, then refuses the token, then is throttled for good.
fn throttled_around_a_401(calls: &AtomicUsize, sent: &SentRequest) -> WireResponse {
    if sent.url.path() == REFRESH {
        let tokens = format!(r#"{{"accessToken":"{NEW_ACCESS}","refreshToken":"rotated"}}"#);
        return plain(201, tokens);
    }
    let status = if calls.fetch_add(1, Ordering::SeqCst) == 1 {
        401
    } else {
        429
    };
    plain(status, String::new())
}

fn throttled_client(config: Config) -> Http {
    let calls = AtomicUsize::new(0);
    Http::with_reachability(config, Reachability::Reachable, move |sent| {
        let reply = throttled_around_a_401(&calls, &sent);
        Box::pin(std::future::ready(Ok(reply)))
    })
}

/// How a request to [`throttled_client`] ends, and how often it and the refresh were sent.
async fn throttled_and_expired() -> (Option<ErrorCode>, usize, usize) {
    let Ok(app) = try_app(SERVER, &auth!(), |config| Ok(throttled_client(config))) else {
        return (None, 0, 0);
    };
    let failure = app.http.get("/books").send().await.err();
    let sent = app.http.recorded();
    let asked = |route: &str| sent.iter().filter(|each| each.url.path() == route).count();
    (
        failure.map(HttpError::code),
        asked("/books"),
        asked(REFRESH),
    )
}

#[test]
fn the_retry_after_a_401_does_not_give_a_throttled_request_its_repeats_anew() {
    let ended = block_on_paused(throttled_and_expired()).expect("runtime");
    // The first, three repeats and the one retry of the 401.
    assert_eq!(ended, (Some(ErrorCode::TooManyRequests), 5, 1));
}
