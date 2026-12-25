//! The GraphQL call. Over reqwest against the `HttpMock` of the testkit: the body it sends, the
//! answer it reads, the retry after a 401 and a refused connection. Over the scripted transport
//! on the paused-time runner: the failures a socket cannot be made to give on demand, the
//! generation rule and the "no server" state.

use std::collections::BTreeMap;
use std::error::Error;
use std::future::Future;
use std::net::TcpListener;
use std::sync::{Arc, OnceLock};

use bytes::Bytes;
use gatuno_core::{ErrorCode, ServerAddress, ServerOrigin, UserId};
use gatuno_http::{
    Answer, Config, Http, HttpError, Reachability, ReplyFuture, Resolved, SentRequest,
    TransportFailure, WireResponse, endpoint,
};
use gatuno_session::{
    Clock, Cookies, RefreshOutcome, RefreshPort, Secret, Session, TestAuth, TestWiring, Token,
};
use gatuno_testkit::wiremock::matchers::{header, method, path};
use gatuno_testkit::wiremock::{Mock, MockServer, Request, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, block_on_paused};
use http::{HeaderMap, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const SERVER: &str = "https://gatuno.example";
const REFRESH: &str = "/auth/refresh";
/// An access token of `USER`, as a refresh hands out.
const NEW_ACCESS: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6W10sImV4cCI6NDAwMDAwMDAwMX0.sig";
const QUERY: &str =
    "query NewChapters($filter: BookFilterInput) { books(filter: $filter) { data { id } } }";
/// The answer to `QUERY` for the book of [`variables`].
const BOOKS: &str = r#"{"data":{"books":{"data":[{"id":"book-1"}]}}}"#;

#[derive(Debug, Serialize)]
struct Variables {
    filter: Filter,
}

#[derive(Debug, Serialize)]
struct Filter {
    ids: Vec<String>,
    limit: u32,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Data {
    books: Page,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Page {
    data: Vec<Book>,
}

#[derive(Debug, Deserialize, PartialEq, Eq)]
struct Book {
    #[serde(rename = "id")]
    book_id: String,
}

fn variables() -> Variables {
    Variables {
        filter: Filter {
            ids: vec!["book-1".to_owned()],
            limit: 5,
        },
    }
}

/// What [`BOOKS`] reads as.
fn books() -> Data {
    Data {
        books: Page {
            data: vec![Book {
                book_id: "book-1".to_owned(),
            }],
        },
    }
}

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
    http: Http,
    session: Arc<Session>,
}

/// A signed-in session of `signed_on`, whose refresh port is the client `build` makes. `base`
/// is the client's server address, or none.
fn try_app(
    signed_on: &str,
    base: Option<&str>,
    build: impl FnOnce(Config) -> Result<Http, Box<dyn Error>>,
) -> Result<App, Box<dyn Error>> {
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let origin = ServerAddress::new(signed_on)?.origin().clone();
    let late = Arc::new(LatePort::default());
    let wiring = TestWiring::new(origin.clone(), late.clone(), Arc::new(Stopped));
    let store = Arc::new(FakeSecretStore::new());
    let session = Arc::new(Session::with_refresh(store, &auth, wiring)?);
    session.store_cookies(Cookies::new(origin, Secret::new(b"sid=abc".to_vec())))?;
    let address = base.map(ServerAddress::new).transpose()?;
    let http = build(Config::new(Arc::clone(&session), address, "device-1"))?;
    late.0.set(http.refresh_port()).map_err(|_| "set twice")?;
    Ok(App { http, session })
}

fn try_real(base: &str) -> Result<App, Box<dyn Error>> {
    try_app(base, Some(base), |config| Ok(Http::build(config)?))
}

/// A client over `script`, reachable from the start so no probe reaches the script.
fn try_scripted(
    base: Option<&str>,
    script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
) -> Result<App, Box<dyn Error>> {
    try_app(SERVER, base, |config| {
        Ok(Http::with_reachability(
            config,
            Reachability::Reachable,
            script,
        ))
    })
}

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(block_on(future)?)
}

fn try_run_paused<T>(future: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(block_on_paused(future)?)
}

/// The helpers return `Result`; a test unwraps them here, where `expect` is allowed.
macro_rules! run {
    ($future:expr) => {
        try_run($future).expect("runtime")
    };
}
macro_rules! run_paused {
    ($future:expr) => {
        try_run_paused($future).expect("runtime")
    };
}
macro_rules! app {
    ($server:expr) => {
        try_real(&$server.uri()).expect("setup")
    };
}
macro_rules! scripted {
    ($script:expr) => {
        try_scripted(Some(SERVER), $script).expect("setup")
    };
}

fn json_answer(status: u16, body: &str) -> ResponseTemplate {
    ResponseTemplate::new(status).set_body_raw(body.to_owned(), "application/json")
}

async fn answers(server: &MockServer, route: &str, template: ResponseTemplate) {
    Mock::given(method("POST"))
        .and(path(route))
        .respond_with(template)
        .mount(server)
        .await;
}

async fn refresh_answers(server: &MockServer, template: ResponseTemplate, times: u64) {
    Mock::given(method("POST"))
        .and(path(REFRESH))
        .respond_with(template)
        .expect(times)
        .mount(server)
        .await;
}

fn renewed() -> ResponseTemplate {
    json_answer(
        201,
        &format!(r#"{{"accessToken":"{NEW_ACCESS}","refreshToken":"rotated"}}"#),
    )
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

/// The body the call must send for [`QUERY`] and [`variables`].
fn sent_body() -> Value {
    json!({
        "query": QUERY,
        "variables": {"filter": {"ids": ["book-1"], "limit": 5}},
    })
}

fn body_of(request: &Request) -> Value {
    serde_json::from_slice(&request.body).unwrap_or(Value::Null)
}

async fn ask(http: &Http) -> Result<Data, HttpError> {
    http.graphql(QUERY, &variables()).await
}

/// What the call returns when the server answers `status` with `body`.
async fn asked_with(status: u16, body: &str) -> Result<Data, HttpError> {
    let api = HttpMock::start().await;
    answers(api.server(), endpoint::GRAPHQL, json_answer(status, body)).await;
    let Ok(app) = try_real(&api.uri()) else {
        return Err(HttpError::InvalidRequest);
    };
    ask(&app.http).await
}

fn wire(status: u16, body: &'static str) -> WireResponse {
    WireResponse {
        status: StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
        headers: HeaderMap::new(),
        body: Bytes::from_static(body.as_bytes()),
    }
}

fn answered() -> ReplyFuture {
    Box::pin(async { Ok(wire(200, BOOKS)) })
}

/// Every request gets [`BOOKS`].
fn answering() -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static {
    |_sent| answered()
}

/// Every request gets [`BOOKS`], after the session it is given later was detached.
fn detaching(
    held: Arc<OnceLock<Arc<Session>>>,
) -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static {
    move |_sent| {
        held.get().map(|session| session.detach());
        answered()
    }
}

fn failing(
    failure: TransportFailure,
) -> impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static {
    move |_sent| Box::pin(async move { Err(failure) })
}

/// What the GraphQL call and a REST call of the same client fail with over `failure`.
async fn both_fail_with(failure: TransportFailure) -> (Option<HttpError>, Option<HttpError>) {
    let Ok(app) = try_scripted(Some(SERVER), failing(failure)) else {
        return (None, None);
    };
    let rest = app.http.get(endpoint::BOOKS).send().await.err();
    (ask(&app.http).await.err(), rest)
}

#[test]
fn the_endpoint_is_a_constant_beside_the_rest_ones() {
    assert_eq!(endpoint::GRAPHQL, "/graphql");
}

#[test]
fn a_query_sends_its_typed_variables_and_returns_the_typed_data() {
    run!(async {
        let api = HttpMock::start().await;
        answers(api.server(), endpoint::GRAPHQL, json_answer(200, BOOKS)).await;
        let app = app!(api);
        assert_eq!(ask(&app.http).await, Ok(books()));
        let calls = seen(api.server(), "/graphql").await;
        assert_eq!(calls.len(), 1);
        let call = calls.first().expect("one call");
        assert_eq!(body_of(call), sent_body());
        assert_eq!(header_of(call, "content-type"), Some("application/json"));
        assert_eq!(header_of(call, "accept"), Some("application/json"));
    });
}

#[test]
fn the_call_carries_the_credentials_of_the_server_origin() {
    run!(async {
        let api = HttpMock::start().await;
        answers(api.server(), endpoint::GRAPHQL, json_answer(200, BOOKS)).await;
        let app = app!(api);
        ask(&app.http).await.expect("answered");
        let calls = seen(api.server(), "/graphql").await;
        let call = calls.first().expect("one call");
        let bearer = header_of(call, "authorization");
        assert!(bearer.is_some_and(|value| value.starts_with("Bearer ")));
        assert_eq!(header_of(call, "cookie"), Some("sid=abc"));
        assert_eq!(header_of(call, "x-device-id"), Some("device-1"));
        assert_eq!(header_of(call, "x-client-platform"), Some("mobile"));
    });
}

#[test]
fn with_a_base_path_the_call_goes_under_it() {
    run!(async {
        let api = HttpMock::start().await;
        answers(api.server(), "/api/graphql", json_answer(200, BOOKS)).await;
        let app = try_real(&format!("{}/api", api.uri())).expect("setup");
        assert_eq!(ask(&app.http).await, Ok(books()));
    });
}

#[test]
fn an_errors_answer_is_a_failure_with_an_error_code() {
    let body = r#"{"errors":[{"message":"Cannot query field"}],"data":null}"#;
    let error = run!(asked_with(200, body)).expect_err("errors");
    assert_eq!(error, HttpError::Graphql);
    assert_eq!(error.code(), ErrorCode::ServerError);
}

#[test]
fn errors_beside_complete_data_are_still_a_failure() {
    let body = r#"{"errors":[{"message":"partial"}],"data":{"books":{"data":[{"id":"book-1"}]}}}"#;
    assert_eq!(run!(asked_with(200, body)), Err(HttpError::Graphql));
}

#[test]
fn errors_without_a_data_field_are_a_failure() {
    let body = r#"{"errors":[{"message":"Syntax Error"}]}"#;
    assert_eq!(run!(asked_with(200, body)), Err(HttpError::Graphql));
}

#[test]
fn an_empty_errors_list_beside_the_data_is_a_success() {
    let body = r#"{"errors":[],"data":{"books":{"data":[{"id":"book-1"}]}}}"#;
    assert_eq!(run!(asked_with(200, body)), Ok(books()));
}

/// What the partial call returns when the server answers 200 with `body`.
async fn asked_partially(body: &str) -> Result<Answer<Data>, HttpError> {
    let api = HttpMock::start().await;
    answers(api.server(), endpoint::GRAPHQL, json_answer(200, body)).await;
    let Ok(app) = try_real(&api.uri()) else {
        return Err(HttpError::InvalidRequest);
    };
    app.http.graphql_partial(QUERY, &variables()).await
}

#[test]
fn the_partial_call_returns_the_data_beside_errors_and_says_so() {
    let body = r#"{"errors":[{"message":"partial"}],"data":{"books":{"data":[{"id":"book-1"}]}}}"#;
    let answer = run!(asked_partially(body)).expect("data");
    assert_eq!(answer.data, books());
    assert_eq!(answer.resolved, Resolved::Partial);
}

#[test]
fn the_partial_call_says_whole_for_an_answer_with_no_errors() {
    let answer = run!(asked_partially(BOOKS)).expect("data");
    assert_eq!(answer.resolved, Resolved::Whole);
}

#[test]
fn the_partial_call_still_fails_for_errors_with_no_data_and_for_a_malformed_answer() {
    let none = r#"{"errors":[{"message":"Syntax Error"}],"data":null}"#;
    assert_eq!(run!(asked_partially(none)).err(), Some(HttpError::Graphql));
    let wrong = r#"{"data":{"other":1}}"#;
    assert_eq!(
        run!(asked_partially(wrong)).err(),
        Some(HttpError::Malformed)
    );
}

#[test]
fn a_2xx_answer_that_is_not_the_data_asked_for_is_malformed() {
    let bodies = [
        "<html>sign in to the network</html>",
        "",
        "[]",
        r#"{"data":null}"#,
        r#"{"data":{"books":{"data":[{"id":7}]}}}"#,
        r#"{"data":{"other":true}}"#,
        r#"{"errors":"down","data":{"books":{"data":[]}}}"#,
    ];
    for body in bodies {
        let error = run!(asked_with(200, body)).expect_err(body);
        assert_eq!(error, HttpError::Malformed, "{body}");
        assert_eq!(error.code(), ErrorCode::ServerError, "{body}");
    }
}

/// What the call returns, for a type that accepts `null`, when the server answers `body`.
async fn asked_for_nullable(body: &str) -> Result<Option<Data>, HttpError> {
    let api = HttpMock::start().await;
    answers(api.server(), endpoint::GRAPHQL, json_answer(200, body)).await;
    let Ok(app) = try_real(&api.uri()) else {
        return Err(HttpError::InvalidRequest);
    };
    app.http.graphql(QUERY, &variables()).await
}

#[test]
fn a_null_data_is_a_result_for_a_type_that_accepts_null() {
    assert_eq!(run!(asked_for_nullable(r#"{"data":null}"#)), Ok(None));
    assert_eq!(run!(asked_for_nullable(BOOKS)), Ok(Some(books())));
}

#[test]
fn an_answer_without_a_data_member_is_malformed_also_for_a_nullable_type() {
    for body in ["{}", "[null]", r#"{"extensions":{}}"#] {
        let answer = run!(asked_for_nullable(body));
        assert_eq!(answer, Err(HttpError::Malformed), "{body}");
    }
}

#[test]
fn a_status_outside_2xx_maps_as_for_a_rest_call() {
    let body = r#"{"errors":[{"message":"ignored"}]}"#;
    for (status, code) in [
        (400, ErrorCode::Validation),
        (429, ErrorCode::TooManyRequests),
        (500, ErrorCode::ServerError),
    ] {
        let error = run!(asked_with(status, body)).expect_err("status");
        assert_eq!(error, HttpError::Status { status, code });
    }
}

/// `/graphql` answers [`BOOKS`] to the new token and 401 to anything else.
async fn guarded(server: &MockServer) {
    Mock::given(path(endpoint::GRAPHQL))
        .and(header("authorization", format!("Bearer {NEW_ACCESS}")))
        .respond_with(json_answer(200, BOOKS))
        .mount(server)
        .await;
    answers(server, endpoint::GRAPHQL, ResponseTemplate::new(401)).await;
}

#[test]
fn a_401_is_refreshed_once_and_the_call_retried_with_its_body() {
    run!(async {
        let api = HttpMock::start().await;
        guarded(api.server()).await;
        refresh_answers(api.server(), renewed(), 1).await;
        let app = app!(api);
        assert_eq!(ask(&app.http).await, Ok(books()));
        let calls = seen(api.server(), "/graphql").await;
        assert_eq!(calls.len(), 2);
        assert!(calls.iter().all(|call| body_of(call) == sent_body()));
        let retry = calls.last().expect("a retry");
        let bearer = format!("Bearer {NEW_ACCESS}");
        assert_eq!(header_of(retry, "authorization"), Some(bearer.as_str()));
    });
}

#[test]
fn a_second_401_is_unauthorized_after_one_refresh() {
    run!(async {
        let api = HttpMock::start().await;
        answers(api.server(), endpoint::GRAPHQL, ResponseTemplate::new(401)).await;
        refresh_answers(api.server(), renewed(), 1).await;
        let app = app!(api);
        let error = ask(&app.http).await.expect_err("401");
        assert_eq!(error.code(), ErrorCode::Unauthorized);
        assert_eq!(seen(api.server(), "/graphql").await.len(), 2);
    });
}

#[test]
fn a_refused_refresh_ends_the_session() {
    run!(async {
        let api = HttpMock::start().await;
        answers(api.server(), endpoint::GRAPHQL, ResponseTemplate::new(401)).await;
        refresh_answers(api.server(), ResponseTemplate::new(401), 1).await;
        let app = app!(api);
        assert_eq!(ask(&app.http).await, Err(HttpError::SessionEnded));
        assert_eq!(seen(api.server(), "/graphql").await.len(), 1);
    });
}

#[test]
fn a_refused_connection_is_offline_as_for_a_rest_call() {
    let closed = TcpListener::bind("127.0.0.1:0").expect("port");
    let uri = format!("http://{}", closed.local_addr().expect("addr"));
    drop(closed);
    run!(async {
        let app = try_real(&uri).expect("setup");
        let rest = app.http.get(endpoint::BOOKS).send().await.err();
        let error = ask(&app.http).await.expect_err("refused");
        assert_eq!(error, HttpError::Offline);
        assert_eq!(error.code(), ErrorCode::Offline);
        assert_eq!(Some(error), rest);
    });
}

#[test]
fn every_transport_failure_maps_as_for_a_rest_call() {
    for (failure, code) in [
        (TransportFailure::Offline, ErrorCode::Offline),
        (TransportFailure::Transient, ErrorCode::Transient),
        (TransportFailure::Tls, ErrorCode::Tls),
        (TransportFailure::TooLarge, ErrorCode::Validation),
    ] {
        let (graphql, rest) = run_paused!(both_fail_with(failure));
        assert_eq!(graphql.map(HttpError::code), Some(code), "{failure:?}");
        assert_eq!(graphql, rest, "{failure:?}");
    }
}

#[test]
fn with_no_server_the_call_fails_and_sends_nothing() {
    run_paused!(async {
        let app = try_scripted(None, answering()).expect("setup");
        let error = ask(&app.http).await.expect_err("no server");
        assert_eq!(error, HttpError::NoServer);
        assert_eq!(error.code(), ErrorCode::NoServer);
        assert!(app.http.recorded().is_empty());
    });
}

#[test]
fn an_answer_for_an_older_generation_is_dropped() {
    run_paused!(async {
        let held: Arc<OnceLock<Arc<Session>>> = Arc::default();
        let app = scripted!(detaching(Arc::clone(&held)));
        held.set(Arc::clone(&app.session)).expect("set once");
        assert_eq!(ask(&app.http).await, Err(HttpError::Stale));
        assert_eq!(app.http.recorded().len(), 1);
    });
}

#[test]
fn variables_that_are_not_json_fail_before_anything_is_sent() {
    run_paused!(async {
        let app = scripted!(answering());
        // A JSON object key must be a string; a pair is not.
        let keyed_by_pair = BTreeMap::from([((1_u8, 2_u8), "value")]);
        let answer: Result<Data, _> = app.http.graphql(QUERY, &keyed_by_pair).await;
        assert_eq!(answer, Err(HttpError::InvalidRequest));
        assert!(app.http.recorded().is_empty());
    });
}

#[test]
fn the_scripted_call_reaches_the_graphql_url_of_the_server() {
    run_paused!(async {
        let app = scripted!(answering());
        assert_eq!(ask(&app.http).await, Ok(books()));
        let sent = app.http.recorded();
        let urls: Vec<_> = sent.iter().map(|call| call.url.as_str()).collect();
        assert_eq!(urls, ["https://gatuno.example/graphql"]);
    });
}

const UNAUTHENTICATED: &str = r#"{"errors":[{"message":"Unauthorized","extensions":{"code":"UNAUTHENTICATED"}}],"data":null}"#;

/// `/graphql` answers [`BOOKS`] to the new token and a 200 `UNAUTHENTICATED` to anything else.
async fn guarded_in_body(server: &MockServer) {
    Mock::given(path(endpoint::GRAPHQL))
        .and(header("authorization", format!("Bearer {NEW_ACCESS}")))
        .respond_with(json_answer(200, BOOKS))
        .mount(server)
        .await;
    answers(server, endpoint::GRAPHQL, json_answer(200, UNAUTHENTICATED)).await;
}

#[test]
fn an_unauthenticated_error_in_a_200_is_refreshed_once_and_the_call_retried() {
    run!(async {
        let api = HttpMock::start().await;
        guarded_in_body(api.server()).await;
        refresh_answers(api.server(), renewed(), 1).await;
        let app = app!(api);
        assert_eq!(ask(&app.http).await, Ok(books()));
        let calls = seen(api.server(), "/graphql").await;
        assert_eq!(calls.len(), 2);
        assert!(calls.iter().all(|call| body_of(call) == sent_body()));
    });
}

#[test]
fn a_second_unauthenticated_error_is_unauthorized_after_one_refresh() {
    run!(async {
        let api = HttpMock::start().await;
        answers(
            api.server(),
            endpoint::GRAPHQL,
            json_answer(200, UNAUTHENTICATED),
        )
        .await;
        refresh_answers(api.server(), renewed(), 1).await;
        let app = app!(api);
        let error = ask(&app.http).await.expect_err("unauthenticated");
        assert_eq!(error.code(), ErrorCode::Unauthorized);
        assert_eq!(seen(api.server(), "/graphql").await.len(), 2);
    });
}

#[test]
fn a_refused_refresh_after_an_unauthenticated_error_ends_the_session() {
    run!(async {
        let api = HttpMock::start().await;
        answers(
            api.server(),
            endpoint::GRAPHQL,
            json_answer(200, UNAUTHENTICATED),
        )
        .await;
        refresh_answers(api.server(), ResponseTemplate::new(401), 1).await;
        let app = app!(api);
        assert_eq!(ask(&app.http).await, Err(HttpError::SessionEnded));
    });
}

#[test]
fn another_error_code_is_not_refreshed() {
    run!(async {
        let api = HttpMock::start().await;
        let body = r#"{"errors":[{"message":"x","extensions":{"code":"BAD_USER_INPUT"}}]}"#;
        answers(api.server(), endpoint::GRAPHQL, json_answer(200, body)).await;
        refresh_answers(api.server(), renewed(), 0).await;
        let app = app!(api);
        assert_eq!(ask(&app.http).await, Err(HttpError::Graphql));
        assert_eq!(seen(api.server(), "/graphql").await.len(), 1);
    });
}
