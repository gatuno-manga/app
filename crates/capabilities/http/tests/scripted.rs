//! The client over the scripted transport, on the paused-time runner (#591): the origin rule,
//! the generation rule and the error mapping run around a function the test supplies.

use std::error::Error;
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{ErrorCode, ServerOrigin, UserId};
use gatuno_http::{
    Config, Http, HttpError, Reply, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_session::{Cookies, Credentials, Secret, Session, TestAuth, Token};
use gatuno_testkit::{FakeSecretStore, block_on_paused};
use http::{HeaderMap, HeaderValue, StatusCode};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const OTHER_TOKEN: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W119.sig";
const SERVER: &str = "https://gatuno.example";
const IMAGE_HOST: &str = "https://images.example/cover.png";

fn try_origin() -> Result<ServerOrigin, Box<dyn Error>> {
    Ok(ServerOrigin::new(SERVER)?)
}

fn try_session(user: &str) -> Result<Arc<Session>, Box<dyn Error>> {
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(user)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let store = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(store, try_origin()?, &auth)?;
    session.store_cookies(Cookies::new(
        try_origin()?,
        Secret::new(b"sid=abc".to_vec()),
    ))?;
    Ok(Arc::new(session))
}

fn response(status: u16) -> WireResponse {
    WireResponse {
        status: StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
        headers: HeaderMap::new(),
        body: Bytes::from_static(b"body"),
    }
}

fn redirect_to(location: &str) -> WireResponse {
    let mut wire = response(302);
    wire.headers.insert(
        "location",
        HeaderValue::from_str(location).unwrap_or(HeaderValue::from_static("/")),
    );
    wire
}

fn answer(reply: Reply) -> ReplyFuture {
    Box::pin(async move { reply })
}

fn always(status: u16) -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static {
    move |_sent| answer(Ok(response(status)))
}

fn failing(
    failure: TransportFailure,
) -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static {
    move |_sent| answer(Err(failure))
}

fn try_client(
    base: Option<ServerOrigin>,
    script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
) -> Result<Http, Box<dyn Error>> {
    let config = Config::new(try_session(USER)?, base.map(Into::into), "device-1");
    try_over(config, script)
}

/// The constructor spawns the probe task, so it needs a runtime. This one ends before the task
/// runs: these tests see only their own requests.
fn try_over(
    config: Config,
    script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
) -> Result<Http, Box<dyn Error>> {
    try_run(async { Http::with_transport(config, script) })
}

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(block_on_paused(future)?)
}

fn try_error_of(http: &Http, path: &str) -> Result<HttpError, Box<dyn Error>> {
    try_run(http.get(path).send())?
        .err()
        .ok_or_else(|| "expected a failure".into())
}

/// The helpers return `Result`; a test unwraps them here, where `expect` is allowed.
macro_rules! origin {
    () => {
        try_origin().expect("setup")
    };
}
macro_rules! session {
    ($user:expr) => {
        try_session($user).expect("setup")
    };
}
macro_rules! client {
    ($base:expr, $script:expr) => {
        try_client($base, $script).expect("setup")
    };
}
macro_rules! on_server {
    ($script:expr) => {
        client!(Some(origin!()), $script)
    };
}
macro_rules! run {
    ($future:expr) => {
        try_run($future).expect("runtime")
    };
}
macro_rules! error_of {
    ($http:expr, $path:expr) => {
        try_error_of($http, $path).expect("a failure")
    };
}

macro_rules! status_maps_to {
    ($status:expr, $code:expr) => {{
        let http = on_server!(always($status));
        let error = error_of!(&http, "/books");
        assert_eq!(error.code(), $code);
        assert_eq!(
            error,
            HttpError::Status {
                status: $status,
                code: $code,
                wait: None,
            }
        );
    }};
}

#[test]
fn status_401_of_an_excluded_url_is_unauthorized() {
    let http = on_server!(always(401));
    let error = error_of!(&http, "/auth/signin");
    assert_eq!(error.code(), ErrorCode::Unauthorized);
}

#[test]
fn any_status_answers_with_the_response_of_a_refusal() {
    let http = on_server!(always(429));
    let response = run!(http.post("/auth/signin").any_status().send()).expect("response");
    assert_eq!(response.status().as_u16(), 429);
    assert_eq!(response.body().as_ref(), b"body");
}

#[test]
fn status_400_is_validation() {
    status_maps_to!(400, ErrorCode::Validation);
}

#[test]
fn status_403_is_no_access() {
    status_maps_to!(403, ErrorCode::NoAccess);
}

#[test]
fn status_422_is_validation() {
    status_maps_to!(422, ErrorCode::Validation);
}

#[test]
fn status_404_is_not_found() {
    status_maps_to!(404, ErrorCode::NotFound);
}

#[test]
fn status_429_is_too_many_requests() {
    status_maps_to!(429, ErrorCode::TooManyRequests);
}

#[test]
fn status_500_is_server_error() {
    status_maps_to!(500, ErrorCode::ServerError);
}

#[test]
fn status_503_is_server_error() {
    status_maps_to!(503, ErrorCode::ServerError);
}

#[test]
fn an_unfollowable_redirect_is_a_server_error() {
    status_maps_to!(304, ErrorCode::ServerError);
}

#[test]
fn a_success_returns_status_headers_and_body() {
    let http = on_server!(always(200));
    let reply = run!(http.get("/books").send()).expect("sent");
    assert_eq!(reply.status(), StatusCode::OK);
    assert_eq!(reply.body().as_ref(), b"body");
}

#[test]
fn a_failed_connection_is_offline() {
    let http = on_server!(failing(TransportFailure::Offline));
    let error = error_of!(&http, "/books");
    assert_eq!(error, HttpError::Offline);
    assert_eq!(error.code(), ErrorCode::Offline);
}

#[test]
fn a_broken_connection_is_transient() {
    let http = on_server!(failing(TransportFailure::Transient));
    assert_eq!(error_of!(&http, "/books").code(), ErrorCode::Transient);
}

#[test]
fn a_refused_certificate_is_tls_and_not_offline() {
    let http = on_server!(failing(TransportFailure::Tls));
    let error = error_of!(&http, "/books");
    assert_eq!(error, HttpError::Tls);
    assert_eq!(error.code(), ErrorCode::Tls);
    assert_ne!(error.code(), ErrorCode::Offline);
}

#[test]
fn an_invalid_header_fails_before_sending() {
    let http = on_server!(always(200));
    let result = run!(http.get("/books").header("bad name", "x").send());
    assert_eq!(result.err(), Some(HttpError::InvalidRequest));
    assert!(http.recorded().is_empty());
}

#[test]
fn the_record_holds_two_requests_in_order() {
    let http = on_server!(always(200));
    run!(http.get("/books").send()).expect("sent");
    run!(http.post("/auth/logout").body("{}").send()).expect("sent");
    let record = http.recorded();
    let seen: Vec<_> = record
        .iter()
        .map(|sent| (sent.method.as_str(), sent.url.path()))
        .collect();
    assert_eq!(seen, [("GET", "/books"), ("POST", "/auth/logout")]);
    assert_eq!(
        record.get(1).and_then(|sent| sent.body.clone()),
        Some(Bytes::from("{}"))
    );
}

#[test]
fn a_request_with_no_answer_ends_with_the_callers_time_bound() {
    let http = on_server!(|_sent| Box::pin(std::future::pending()));
    let bounded =
        async { tokio::time::timeout(Duration::from_secs(60), http.get("/books").send()).await };
    assert!(run!(bounded).is_err());
    assert_eq!(http.recorded().len(), 1);
}

/// How long a request with a 60 s send and a 30 s receive timeout waited, and what it ended with.
async fn timed_upload(http: &Http) -> (Duration, Result<u16, HttpError>) {
    let start = gatuno_testkit::time::Instant::now();
    let request = http
        .patch("/users/me/avatar")
        .timeouts(Duration::from_secs(60), Duration::from_secs(30));
    let outcome = request.send().await;
    (
        start.elapsed(),
        outcome.map(|reply| reply.status().as_u16()),
    )
}

#[test]
fn a_request_with_its_own_timeouts_gives_up_when_no_answer_starts_within_their_sum() {
    let http = on_server!(|_sent| Box::pin(std::future::pending()));
    let (waited, outcome) = run!(timed_upload(&http));
    assert_eq!(outcome, Err(HttpError::Transient));
    assert_eq!(waited, Duration::from_secs(90));
}

async fn late(seconds: u64) -> Reply {
    gatuno_testkit::time::sleep(Duration::from_secs(seconds)).await;
    Ok(response(200))
}

/// An answer that takes `seconds`.
fn after(seconds: u64) -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static {
    move |_sent| Box::pin(late(seconds))
}

#[test]
fn a_request_with_its_own_timeouts_takes_an_answer_that_starts_just_inside_them() {
    let http = on_server!(after(89));
    let (waited, outcome) = run!(timed_upload(&http));
    assert_eq!(outcome, Ok(200));
    assert_eq!(waited, Duration::from_secs(89));
}

#[test]
fn with_no_server_a_path_fails_at_once_and_sends_nothing() {
    let http = client!(None, always(200));
    assert_eq!(error_of!(&http, "/books"), HttpError::NoServer);
    assert_eq!(HttpError::NoServer.code(), ErrorCode::NoServer);
    assert!(http.recorded().is_empty());
}

#[test]
fn with_no_server_a_full_url_is_sent_without_credentials() {
    let http = client!(None, always(200));
    run!(http.get("https://gatuno.example/health/liveness").send()).expect("sent");
    let record = http.recorded();
    let headers = &record.first().expect("nothing was sent").headers;
    assert!(headers.get("authorization").is_none());
    assert!(headers.get("cookie").is_none());
    assert!(headers.get("x-device-id").is_none());
}

#[test]
fn the_setter_moves_the_client_from_no_server_to_the_server() {
    let http = client!(None, always(200));
    http.set_base_url(origin!().into()).expect("first");
    run!(http.get("/books").send()).expect("sent");
    assert_eq!(http.base_url(), Some(&origin!().into()));
    assert_eq!(
        http.recorded().first().map(|sent| sent.url.as_str()),
        Some("https://gatuno.example/books")
    );
}

#[test]
fn the_setter_called_twice_fails_and_changes_nothing() {
    let http = client!(None, always(200));
    http.set_base_url(origin!().into()).expect("first");
    let other = ServerOrigin::new("https://other.example").expect("origin");
    assert!(http.set_base_url(other.into()).is_err());
    assert_eq!(http.base_url(), Some(&origin!().into()));
}

#[test]
fn the_server_origin_gets_the_credentials_and_the_headers() {
    let http = on_server!(always(200));
    run!(http.get("/books").send()).expect("sent");
    let record = http.recorded();
    let headers = &record.first().expect("nothing was sent").headers;
    let text = |name: &str| headers.get(name).and_then(|value| value.to_str().ok());
    assert!(text("authorization").is_some_and(|value| value.starts_with("Bearer ")));
    assert_eq!(text("cookie"), Some("sid=abc"));
    assert_eq!(text("x-device-id"), Some("device-1"));
    assert_eq!(text("x-client-platform"), Some("mobile"));
    assert_eq!(text("referer"), Some("https://gatuno.canto.internal/"));
    assert!(headers.get("accept-encoding").is_none());
}

#[test]
fn an_image_on_another_host_gets_no_credentials() {
    let http = on_server!(always(200));
    run!(
        http.get(IMAGE_HOST)
            .header("authorization", "Bearer mine")
            .send()
    )
    .expect("sent");
    let record = http.recorded();
    let headers = &record.first().expect("nothing was sent").headers;
    for name in [
        "authorization",
        "cookie",
        "x-device-id",
        "x-client-platform",
    ] {
        assert!(headers.get(name).is_none(), "{name} was sent");
    }
    assert!(headers.get("referer").is_some());
}

#[test]
fn a_redirect_off_the_server_origin_drops_the_credentials() {
    let http = on_server!(|sent| match sent.url.host_str() {
        Some("gatuno.example") => answer(Ok(redirect_to(IMAGE_HOST))),
        _ => answer(Ok(response(200))),
    });
    run!(http.get("/covers/1").send()).expect("sent");
    let record = http.recorded();
    let (first, second) = (
        record.first().expect("no hop"),
        record.get(1).expect("one hop"),
    );
    assert!(first.headers.get("authorization").is_some());
    assert_eq!(second.url.as_str(), IMAGE_HOST);
    for name in ["authorization", "cookie", "x-device-id"] {
        assert!(
            second.headers.get(name).is_none(),
            "{name} followed the redirect"
        );
    }
}

#[test]
fn a_redirect_inside_the_server_origin_keeps_the_credentials() {
    let http = on_server!(|sent| match sent.url.path() {
        "/old" => answer(Ok(redirect_to("/new"))),
        _ => answer(Ok(response(200))),
    });
    run!(http.get("/old").send()).expect("sent");
    let record = http.recorded();
    let second = record.get(1).expect("one hop");
    assert_eq!(second.url.path(), "/new");
    assert!(second.headers.get("authorization").is_some());
}

#[test]
fn a_303_turns_a_post_into_a_get_without_its_body() {
    let http = on_server!(|sent| match sent.url.path() {
        "/submit" => answer(Ok(WireResponse {
            status: StatusCode::SEE_OTHER,
            ..redirect_to("/done")
        })),
        _ => answer(Ok(response(200))),
    });
    run!(
        http.post("/submit")
            .header("content-type", "application/json")
            .body("{}")
            .send()
    )
    .expect("sent");
    let record = http.recorded();
    let second = record.get(1).expect("one hop");
    assert_eq!(second.method.as_str(), "GET");
    assert!(second.body.is_none());
    assert!(second.headers.get("content-type").is_none());
}

#[test]
fn a_redirect_loop_ends_with_a_typed_error() {
    let http = on_server!(|_sent| answer(Ok(redirect_to("/again"))));
    assert_eq!(error_of!(&http, "/loop"), HttpError::TooManyRedirects);
    assert_eq!(http.recorded().len(), 11);
}

#[test]
fn a_content_encoded_response_keeps_its_bytes_and_headers() {
    let gzip: &[u8] = &[0x1f, 0x8b, 0x08, 0x00, 0x01, 0x02];
    let http = on_server!(move |_sent| {
        let mut wire = response(200);
        wire.body = Bytes::from_static(gzip);
        wire.headers
            .insert("content-encoding", HeaderValue::from_static("gzip"));
        wire.headers
            .insert("content-length", HeaderValue::from_static("6"));
        answer(Ok(wire))
    });
    let reply = run!(http.get("/books").send()).expect("sent");
    assert_eq!(reply.body().as_ref(), gzip);
    assert_eq!(
        reply.headers().get("content-encoding"),
        Some(&HeaderValue::from_static("gzip"))
    );
    assert_eq!(
        reply.headers().get("content-length"),
        Some(&HeaderValue::from_static("6"))
    );
}

#[test]
fn a_result_from_an_older_generation_is_dropped() {
    let held = session!(USER);
    let config = Config::new(Arc::clone(&held), Some(origin!().into()), "device-1");
    let http = try_over(config, move |_sent| {
        held.detach();
        answer(Ok(response(200)))
    })
    .expect("setup");
    assert_eq!(error_of!(&http, "/books"), HttpError::Stale);
}

#[test]
fn a_failure_from_an_older_generation_is_dropped_too() {
    let held = session!(USER);
    let config = Config::new(Arc::clone(&held), Some(origin!().into()), "device-1");
    let http = try_over(config, move |_sent| {
        held.detach();
        answer(Err(TransportFailure::Offline))
    })
    .expect("setup");
    assert_eq!(error_of!(&http, "/books"), HttpError::Stale);
}

#[test]
fn a_result_for_another_user_is_dropped() {
    let held = session!(USER);
    let config = Config::new(Arc::clone(&held), Some(origin!().into()), "device-1");
    let server = origin!();
    let http = try_over(config, move |_sent| {
        let other = Credentials::new(
            server.clone(),
            Token::new(OTHER_TOKEN),
            Token::new("refresh"),
        );
        held.store_rotated(other).ok();
        answer(Ok(response(200)))
    })
    .expect("setup");
    assert_eq!(error_of!(&http, "/books"), HttpError::Stale);
}

fn other_user() -> Credentials {
    let refresh = Token::new("refresh");
    Credentials::new(origin!(), Token::new(OTHER_TOKEN), refresh)
}

#[test]
fn a_request_for_a_session_is_sent_in_that_one_only() {
    let held = session!(USER);
    let config = Config::new(Arc::clone(&held), Some(origin!().into()), "device-1");
    let sent = Arc::new(AtomicUsize::new(0));
    let count = Arc::clone(&sent);
    let http = try_over(config, move |_sent| {
        count.fetch_add(1, Ordering::Relaxed);
        answer(Ok(response(200)))
    })
    .expect("setup");
    let scope = held.scope();
    let same = run!(http.get("/books").for_scope(&scope).send());
    assert!(same.is_ok());
    held.store_rotated(other_user()).expect("stored");
    let other = run!(http.post("/books").for_scope(&scope).send());
    assert_eq!(other.err(), Some(HttpError::Stale));
    let stream = run!(http.get("/books").for_scope(&scope).send_stream());
    assert_eq!(stream.err(), Some(HttpError::Stale));
    assert_eq!(sent.load(Ordering::Relaxed), 1);
}

#[test]
fn the_timeouts_are_five_seconds_to_connect_and_three_to_receive() {
    assert_eq!(
        gatuno_http::constants::CONNECT_TIMEOUT,
        Duration::from_secs(5)
    );
    assert_eq!(
        gatuno_http::constants::RECEIVE_TIMEOUT,
        Duration::from_secs(3)
    );
}

#[test]
fn the_endpoints_are_constants() {
    assert_eq!(gatuno_http::endpoint::AUTH_REFRESH, "/auth/refresh");
    assert_eq!(gatuno_http::endpoint::HEALTH_LIVENESS, "/health/liveness");
    assert_eq!(gatuno_http::endpoint::USERS_ME, "/users/me");
    assert_eq!(gatuno_http::endpoint::USERS_ME_AVATAR, "/users/me/avatar");
    assert_eq!(gatuno_http::endpoint::USERS_ME_BANNER, "/users/me/banner");
}

#[test]
fn a_pinned_request_does_not_follow_a_redirect_to_another_origin() {
    let http = on_server!(|sent| match sent.url.host_str() {
        Some("gatuno.example") => answer(Ok(redirect_to(IMAGE_HOST))),
        _ => answer(Ok(response(200))),
    });
    let failure = run!(http.get("/health/liveness").same_origin_only().send()).err();
    assert_eq!(failure, Some(HttpError::RedirectRefused));
    assert_eq!(http.recorded().len(), 1);
}

#[test]
fn a_pinned_request_does_not_follow_a_redirect_to_another_port_or_scheme() {
    for target in ["https://gatuno.example:8443/x", "http://gatuno.example/x"] {
        let http = on_server!(move |_sent| answer(Ok(redirect_to(target))));
        let failure = run!(http.get("/x").same_origin_only().send()).err();
        assert_eq!(failure, Some(HttpError::RedirectRefused), "{target}");
        assert_eq!(http.recorded().len(), 1);
    }
}

#[test]
fn a_pinned_request_to_http_is_not_sent_on_to_the_https_of_the_same_host() {
    let http = client!(None, |sent| match sent.url.scheme() {
        "http" => answer(Ok(redirect_to("https://gatuno.example/health/liveness"))),
        _ => answer(Ok(response(200))),
    });
    let failure = run!(
        http.get("http://gatuno.example/health/liveness")
            .same_origin_only()
            .send()
    )
    .err();
    assert_eq!(failure, Some(HttpError::UpgradeRefused { port: None }));
    assert_eq!(http.recorded().len(), 1);
}

#[test]
fn the_refused_upgrade_names_the_port_of_the_https_target() {
    let http = client!(None, |_sent| answer(Ok(redirect_to(
        "https://gatuno.example:8443/health/liveness"
    ))));
    let failure = run!(
        http.get("http://gatuno.example/health/liveness")
            .same_origin_only()
            .send()
    )
    .err();
    assert_eq!(
        failure,
        Some(HttpError::UpgradeRefused { port: Some(8443) })
    );
}

#[test]
fn an_upgrade_to_another_host_is_a_plain_refusal() {
    let http = client!(None, |_sent| answer(Ok(redirect_to(
        "https://other.example/health/liveness"
    ))));
    let failure = run!(
        http.get("http://gatuno.example/health/liveness")
            .same_origin_only()
            .send()
    )
    .err();
    assert_eq!(failure, Some(HttpError::RedirectRefused));
}

#[test]
fn a_pinned_request_follows_a_redirect_inside_its_origin() {
    let http = on_server!(|sent| match sent.url.path() {
        "/old" => answer(Ok(redirect_to("/new"))),
        _ => answer(Ok(response(200))),
    });
    run!(http.get("/old").same_origin_only().send()).expect("followed");
    assert_eq!(http.recorded().len(), 2);
}

#[test]
fn a_pinned_request_pins_the_origin_it_was_sent_to_not_the_server() {
    let http = on_server!(|sent| match sent.url.path() {
        "/old" => answer(Ok(redirect_to("/new"))),
        _ => answer(Ok(response(200))),
    });
    run!(
        http.get("https://other.example/old")
            .same_origin_only()
            .send()
    )
    .expect("followed");
    let record = http.recorded();
    assert_eq!(
        record.get(1).map(|sent| sent.url.as_str()),
        Some("https://other.example/new")
    );
}

#[test]
fn a_pinned_redirect_loop_still_ends_at_the_limit() {
    let http = on_server!(|_sent| answer(Ok(redirect_to("/again"))));
    let failure = run!(http.get("/loop").same_origin_only().send()).err();
    assert_eq!(failure, Some(HttpError::TooManyRedirects));
    assert_eq!(http.recorded().len(), 11);
}

#[test]
fn a_redirect_from_https_to_http_is_refused_by_default() {
    let http = on_server!(|sent| match sent.url.scheme() {
        "https" => answer(Ok(redirect_to("http://images.example/cover.png"))),
        _ => answer(Ok(response(200))),
    });
    assert_eq!(error_of!(&http, "/covers/1"), HttpError::RedirectRefused);
    assert_eq!(http.recorded().len(), 1);
    let streamed = run!(http.get("/covers/1").send_stream()).err();
    assert_eq!(streamed, Some(HttpError::RedirectRefused));
}

#[test]
fn a_redirect_from_https_to_http_is_followed_when_allowed() {
    let http = on_server!(|sent| match sent.url.scheme() {
        "https" => answer(Ok(redirect_to("http://images.example/cover.png"))),
        _ => answer(Ok(response(200))),
    });
    run!(http.get("/covers/1").allow_downgrade().send()).expect("followed");
    assert_eq!(http.recorded().len(), 2);
}

#[test]
fn a_redirect_from_http_to_https_is_followed_by_default() {
    let http = client!(None, |sent| match sent.url.scheme() {
        "http" => answer(Ok(redirect_to("https://images.example/cover.png"))),
        _ => answer(Ok(response(200))),
    });
    run!(http.get("http://images.example/cover.png").send()).expect("followed");
    assert_eq!(http.recorded().len(), 2);
}

#[test]
fn a_bare_request_carries_no_credentials_to_the_server_origin() {
    let http = on_server!(always(200));
    run!(
        http.get("/health/liveness")
            .header("authorization", "Bearer caller")
            .header("cookie", "a=b")
            .header("x-device-id", "mine")
            .bare()
            .send()
    )
    .expect("sent");
    let record = http.recorded();
    let sent = record.first().expect("sent");
    for name in [
        "authorization",
        "cookie",
        "x-device-id",
        "x-client-platform",
    ] {
        assert!(sent.headers.get(name).is_none(), "{name} was sent");
    }
    assert!(sent.headers.get("referer").is_some());
}

#[test]
fn a_bare_request_does_not_refresh_after_a_401() {
    let http = on_server!(always(401));
    let failure = run!(http.get("/health/liveness").bare().send()).err();
    assert_eq!(failure.map(HttpError::code), Some(ErrorCode::Unauthorized));
    assert_eq!(http.recorded().len(), 1);
}

#[test]
fn a_bare_request_keeps_the_credentials_off_every_redirect_hop() {
    let http = on_server!(|sent| match sent.url.path() {
        "/old" => answer(Ok(redirect_to("/new"))),
        _ => answer(Ok(response(200))),
    });
    run!(http.get("/old").bare().send()).expect("followed");
    for sent in http.recorded() {
        assert!(sent.headers.get("authorization").is_none());
        assert!(sent.headers.get("cookie").is_none());
    }
}

#[test]
fn a_deadline_covers_every_redirect_of_the_request() {
    let http = on_server!(|_sent| Box::pin(async {
        tokio::time::sleep(Duration::from_secs(4)).await;
        Ok(redirect_to("/again"))
    }));
    let failure = run!(http.get("/slow").deadline(Duration::from_secs(10)).send()).err();
    assert_eq!(failure, Some(HttpError::DeadlineExceeded));
    assert_eq!(failure.map(HttpError::code), Some(ErrorCode::Transient));
    assert_eq!(http.recorded().len(), 3);
}

#[test]
fn a_request_inside_its_deadline_is_answered() {
    let http = on_server!(|_sent| Box::pin(async {
        tokio::time::sleep(Duration::from_secs(1)).await;
        Ok(response(200))
    }));
    run!(http.get("/ok").deadline(Duration::from_secs(10)).send()).expect("answered");
}

#[test]
fn a_redirect_refusal_maps_to_a_server_error() {
    assert_eq!(HttpError::RedirectRefused.code(), ErrorCode::ServerError);
    assert_eq!(
        HttpError::UpgradeRefused { port: None }.code(),
        ErrorCode::ServerError
    );
}
