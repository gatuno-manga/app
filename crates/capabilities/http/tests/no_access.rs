//! "No access" (#946): a 403 is believed when the token it answers was good, and refreshes once
//! when that token was at its end, since the api then answered a guest. Over the `HttpMock` of the
//! testkit, whose answers carry the `Date` the test gives them.

use std::error::Error;
use std::future::Future;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use gatuno_core::{ErrorCode, ServerAddress, ServerOrigin, UserId};
use gatuno_http::{
    Config, Http, HttpError, Reachability, ReplyFuture, SentRequest, WireResponse, endpoint,
};
use gatuno_session::{Clock, RefreshOutcome, RefreshPort, Session, TestAuth, TestWiring, Token};
use gatuno_testkit::wiremock::matchers::{header, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, block_on_paused};
use http::{HeaderMap, StatusCode};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const SERVER: &str = "https://gatuno.example";
const REFRESH: &str = "/auth/refresh";
const CHAPTER: &str = "/chapters/1";
const READ_MARK: &str = "/chapters/1/read";
/// The time of the server in every answer, and the same in seconds since the Unix epoch.
const DATE: &str = "Thu, 01 Jan 2026 00:00:00 GMT";
const NOW: u64 = 1_767_225_600;
/// A time at which every token of this file has expired.
const FAR_DATE: &str = "Fri, 01 Jan 2100 00:00:00 GMT";
/// An access token of `USER`, as a refresh hands out. It ends in 2096.
const NEW_ACCESS: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W10sImV4cCI6NDAwMDAwMDAwMX0.sig";
/// The body of the api.
const FORBIDDEN: &str = r#"{"statusCode":403,"error":"Forbidden","message":"Chapter with id 1 is blocked by access policy"}"#;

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

/// The clock of the device.
#[derive(Debug)]
struct Device(u64);

impl Clock for Device {
    fn now_secs(&self) -> u64 {
        self.0
    }
}

struct App {
    http: Arc<Http>,
    session: Arc<Session>,
}

/// A session of `USER` whose token ends at `expires_at`.
fn reader(expires_at: u64) -> Result<TestAuth, Box<dyn Error>> {
    Ok(TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at,
    })
}

fn try_app(
    (server, device): (&str, u64),
    auth: &TestAuth,
    build: impl FnOnce(Config) -> Result<Http, Box<dyn Error>>,
) -> Result<App, Box<dyn Error>> {
    let address = ServerAddress::new(server)?;
    let late = Arc::new(LatePort::default());
    let clock = Arc::new(Device(device));
    let wiring = TestWiring::new(address.origin().clone(), late.clone(), clock);
    let store = Arc::new(FakeSecretStore::new());
    let session = Arc::new(Session::with_refresh(store, auth, wiring)?);
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    let http = Arc::new(build(config)?);
    late.0.set(http.refresh_port()).map_err(|_| "set twice")?;
    Ok(App { http, session })
}

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(block_on(future)?)
}

macro_rules! run {
    ($future:expr) => {
        try_run($future).expect("runtime")
    };
}
fn real(config: Config) -> Result<Http, Box<dyn Error>> {
    Ok(Http::build(config)?)
}

/// A client of `$api` with a token that ends `$left` seconds after [`NOW`]. The device says 1970,
/// so a test passes only by the time of the server.
macro_rules! app {
    ($api:expr, $left:expr) => {
        try_app(
            (&$api.uri(), 0),
            &reader(NOW.saturating_add($left)).expect("auth"),
            real,
        )
        .expect("setup")
    };
}

fn refused_at(date: &str) -> ResponseTemplate {
    ResponseTemplate::new(403)
        .insert_header("date", date)
        .set_body_raw(FORBIDDEN, "application/json")
}

fn renewed() -> ResponseTemplate {
    ResponseTemplate::new(201).set_body_raw(
        format!(r#"{{"accessToken":"{NEW_ACCESS}","refreshToken":"rotated"}}"#),
        "application/json",
    )
}

async fn answers(api: &HttpMock, route: &str, template: ResponseTemplate) {
    Mock::given(path(route))
        .respond_with(template)
        .mount(api.server())
        .await;
}

/// A chapter for the new token only, and a refresh that answers `refresh`.
async fn hidden_from_guests(refresh: ResponseTemplate) -> HttpMock {
    hidden_at(CHAPTER, refresh).await
}

/// [`hidden_from_guests`] for what is at `route`.
async fn hidden_at(route: &str, refresh: ResponseTemplate) -> HttpMock {
    let api = HttpMock::start().await;
    Mock::given(path(route))
        .and(header("authorization", format!("Bearer {NEW_ACCESS}")))
        .respond_with(ResponseTemplate::new(200))
        .mount(api.server())
        .await;
    answers(&api, route, refused_at(DATE)).await;
    answers(&api, REFRESH, refresh).await;
    api
}

async fn open(http: &Http) -> Result<u16, HttpError> {
    let reply = http.get(CHAPTER).send().await;
    reply.map(|response| response.status().as_u16())
}

/// How often the chapter and the refresh were asked for.
async fn asked(api: &HttpMock) -> (usize, usize) {
    (
        api.request_count(CHAPTER).await,
        api.request_count(REFRESH).await,
    )
}

fn code<T>(answer: Result<T, HttpError>) -> Option<ErrorCode> {
    answer.err().map(HttpError::code)
}

/// A chapter asked for `left` seconds before the token ends, over a refresh that works.
async fn opened_with(left: u64) {
    let api = hidden_from_guests(renewed()).await;
    let app = app!(api, left);
    assert_eq!(open(&app.http).await, Ok(200), "{left} s left");
    assert_eq!(asked(&api).await, (2, 1), "{left} s left");
}

#[test]
fn a_403_to_a_token_at_its_end_refreshes_once_and_sends_the_request_again() {
    run!(opened_with(0));
    run!(opened_with(60));
}

#[test]
fn a_403_to_a_token_that_is_good_for_longer_is_no_access_at_once() {
    run!(async {
        let api = hidden_from_guests(renewed()).await;
        let app = app!(api, 61);
        assert_eq!(code(open(&app.http).await), Some(ErrorCode::NoAccess));
        assert_eq!(asked(&api).await, (1, 0));
    });
}

#[test]
fn a_403_to_a_guest_is_no_access_at_once() {
    run!(async {
        let api = hidden_from_guests(renewed()).await;
        let app = try_app((&api.uri(), 0), &TestAuth::SignedOut, real).expect("setup");
        assert_eq!(code(open(&app.http).await), Some(ErrorCode::NoAccess));
        assert_eq!(asked(&api).await, (1, 0));
    });
}

#[test]
fn a_second_403_is_no_access_also_when_the_new_token_is_at_its_end_too() {
    run!(async {
        let api = HttpMock::start().await;
        answers(&api, CHAPTER, refused_at(FAR_DATE)).await;
        answers(&api, REFRESH, renewed()).await;
        let app = app!(api, 0);
        assert_eq!(code(open(&app.http).await), Some(ErrorCode::NoAccess));
        assert_eq!(asked(&api).await, (2, 1));
    });
}

#[test]
fn requests_refused_together_share_one_refresh() {
    run!(async {
        let slow = renewed().set_delay(Duration::from_millis(300));
        let api = hidden_from_guests(slow).await;
        let app = app!(api, 0);
        let both = tokio::join!(open(&app.http), open(&app.http));
        assert_eq!(both, (Ok(200), Ok(200)));
        assert_eq!(asked(&api).await, (4, 1));
    });
}

#[test]
fn a_refused_refresh_after_a_403_ends_the_session() {
    run!(async {
        let api = hidden_from_guests(ResponseTemplate::new(401)).await;
        let app = app!(api, 0);
        assert_eq!(open(&app.http).await, Err(HttpError::SessionEnded));
        assert_eq!(app.session.session_ended().current(), 1);
        assert_eq!(asked(&api).await, (1, 1));
    });
}

#[test]
fn a_refresh_without_an_answer_is_a_transient_failure_and_not_no_access() {
    run!(async {
        let api = hidden_from_guests(ResponseTemplate::new(500)).await;
        let app = app!(api, 0);
        assert_eq!(open(&app.http).await, Err(HttpError::Transient));
        let any = app.http.get(CHAPTER).any_status().send().await;
        assert_eq!(any.err(), Some(HttpError::Transient));
        assert_eq!(app.session.session_ended().current(), 0);
    });
}

#[test]
fn a_post_that_only_reads_follows_the_rule_of_a_read() {
    run!(async {
        let route = endpoint::CHAPTERS_BATCH_DATA;
        let api = hidden_at(route, renewed()).await;
        let app = app!(api, 0);
        let reply = app.http.post(route).reading().send().await;
        assert_eq!(reply.map(|response| response.status().as_u16()), Ok(200));
        assert_eq!(api.request_count(route).await, 2);
        assert_eq!(api.request_count(REFRESH).await, 1);
    });
}

#[test]
fn a_403_to_a_request_that_changes_something_is_never_sent_again() {
    run!(async {
        let api = HttpMock::start().await;
        answers(&api, READ_MARK, refused_at(DATE)).await;
        answers(&api, REFRESH, renewed()).await;
        let app = app!(api, 0);
        let marked = app.http.post(READ_MARK).send().await;
        let unmarked = app.http.delete(READ_MARK).send().await;
        let refused = [marked, unmarked].map(code);
        assert_eq!(refused, [Some(ErrorCode::NoAccess); 2]);
        assert_eq!(api.request_count(READ_MARK).await, 2);
        assert_eq!(api.request_count(REFRESH).await, 0);
    });
}

#[test]
fn a_head_follows_the_same_rule() {
    run!(async {
        // The mock knows the methods of the api's routes, and the api lists no `HEAD`.
        let file = "/files/1";
        let api = hidden_at(file, renewed()).await;
        let app = app!(api, 0);
        let reply = app.http.head(file).send().await;
        assert_eq!(reply.expect("sent again").status().as_u16(), 200);
        assert_eq!(api.request_count(file).await, 2);
        assert_eq!(api.request_count(REFRESH).await, 1);
    });
}

/// How a stream ends `left` seconds before the token does, and what was asked for.
async fn streamed(left: u64) -> (Option<ErrorCode>, (usize, usize)) {
    let api = hidden_from_guests(renewed()).await;
    let app = app!(api, left);
    let opened = app.http.get(CHAPTER).send_stream().await;
    (code(opened), asked(&api).await)
}

#[test]
fn a_stream_follows_the_same_rule() {
    assert_eq!(run!(streamed(60)), (None, (2, 1)));
    assert_eq!(run!(streamed(61)), (Some(ErrorCode::NoAccess), (1, 0)));
}

#[test]
fn a_second_403_on_a_stream_is_no_access_also_when_the_new_token_is_at_its_end_too() {
    run!(async {
        let api = HttpMock::start().await;
        answers(&api, CHAPTER, refused_at(FAR_DATE)).await;
        answers(&api, REFRESH, renewed()).await;
        let app = app!(api, 0);
        let opened = app.http.get(CHAPTER).send_stream().await;
        assert_eq!(code(opened), Some(ErrorCode::NoAccess));
        assert_eq!(asked(&api).await, (2, 1));
    });
}

fn refused_without_a_date(_sent: SentRequest) -> ReplyFuture {
    Box::pin(std::future::ready(Ok(WireResponse {
        status: StatusCode::FORBIDDEN,
        headers: HeaderMap::new(),
        body: FORBIDDEN.into(),
    })))
}

/// How many requests a 403 with no `Date` leads to, `left` seconds before the token ends by the
/// clock of the device. The refresh is answered 403 as well, which ends the session.
async fn requests_by_the_device(left: u64) -> Result<usize, Box<dyn Error>> {
    let auth = reader(NOW.saturating_add(left))?;
    let app = try_app((SERVER, NOW), &auth, |config| {
        let reachable = Reachability::Reachable;
        Ok(Http::with_reachability(
            config,
            reachable,
            refused_without_a_date,
        ))
    })?;
    assert!(open(&app.http).await.is_err(), "refused");
    let sent = app.http.recorded();
    Ok(sent
        .iter()
        .filter(|each| each.url.path() == REFRESH)
        .count())
}

#[test]
fn an_answer_without_a_date_is_judged_by_the_clock_of_the_device() {
    for (left, refreshes) in [(60, 1), (61, 0)] {
        let asked = block_on_paused(requests_by_the_device(left)).expect("runtime");
        assert_eq!(asked.expect("setup"), refreshes, "{left} s left");
    }
}
