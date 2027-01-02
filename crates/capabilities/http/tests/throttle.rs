//! "Too many requests" (#944), over the scripted transport on the paused-time runner: when a
//! refused request is sent again, when it is given up and what is sent once.

#![cfg(test)]

use std::error::Error;
use std::future::{Future, ready};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{ErrorCode, ServerOrigin, UserId, Waiting};
use gatuno_http::constants::{RECEIVE_TIMEOUT, THROTTLE_GAP, THROTTLE_PLACES};
use gatuno_http::{
    Config, Http, HttpError, Reachability, ReplyFuture, SentRequest, WireResponse, endpoint,
};
use gatuno_session::{Credentials, Session, TestAuth, Token};
use gatuno_testkit::time::{Instant, sleep, timeout};
use gatuno_testkit::{FakeSecretStore, block_on_paused};
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use serde_json::{Value, json};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const SERVER: &str = "https://gatuno.example";
const HEALTH: &str = "/health/liveness";
/// An access token of `USER` with a role, which the session did not have.
const WITH_ROLE: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJhZG1pbiJdLCJleHAiOjQwMDAwMDAwMDF9.sig";
const NOW: &str = "Sat, 02 Jan 2027 10:00:00 GMT";
/// The answer of the api's throttler to a GraphQL call.
const THROTTLED: &str = r#"{"errors":[{"message":"ThrottlerException: Too Many Requests","path":["books"],"extensions":{"code":"INTERNAL_SERVER_ERROR"}}],"data":{"books":null}}"#;

/// The throttler refused one field of the root, and another field failed before it.
const SECOND: &str = r#"{"errors":[{"message":"Not found"},{"message":"ThrottlerException: Too Many Requests"}],"data":null}"#;

type Headers = &'static [(&'static str, &'static str)];

fn wire(status: u16, headers: Headers, body: &'static str) -> WireResponse {
    let named = headers.iter().map(|(name, value)| {
        let name = HeaderName::from_static(name);
        (name, HeaderValue::from_static(value))
    });
    WireResponse {
        status: StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
        headers: named.collect::<HeaderMap>(),
        body: Bytes::from_static(body.as_bytes()),
    }
}

fn limited(headers: Headers) -> WireResponse {
    wire(429, headers, "")
}

fn fine() -> WireResponse {
    wire(200, &[], r#"{"data":{"books":[]}}"#)
}

/// `first` to the first request, then an answer.
fn once(first: WireResponse) -> impl Fn(&SentRequest, usize) -> WireResponse + Send + Sync {
    move |_, before| match before {
        0 => first.clone(),
        _ => fine(),
    }
}

/// What the server was asked and when, in time since the start.
#[derive(Debug)]
struct Seen {
    start: Instant,
    sent: Mutex<Vec<(String, Duration)>>,
}

impl Seen {
    fn note(&self, sent: &SentRequest) {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push((sent.url.path().to_owned(), self.start.elapsed()));
    }

    /// The moments at which `route` was asked.
    fn times(&self, route: &str) -> Vec<Duration> {
        let sent = self.sent.lock().unwrap_or_else(PoisonError::into_inner);
        sent.iter()
            .filter(|(path, _)| path == route)
            .map(|(_, time)| *time)
            .collect()
    }
}

struct App {
    http: Arc<Http>,
    session: Arc<Session>,
    seen: Arc<Seen>,
}

/// A signed-in client. The script gets each request and how many its route got before it.
fn try_app(
    start: Reachability,
    script: impl Fn(&SentRequest, usize) -> WireResponse + Send + Sync + 'static,
) -> Result<App, Box<dyn Error>> {
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let origin = ServerOrigin::new(SERVER)?;
    let store = Arc::new(FakeSecretStore::new());
    let session = Arc::new(Session::with_auth_state(store, origin.clone(), &auth)?);
    let seen = Arc::new(Seen {
        start: Instant::now(),
        sent: Mutex::new(Vec::new()),
    });
    let config = Config::new(Arc::clone(&session), Some(origin.into()), "device-1");
    let notes = Arc::clone(&seen);
    let http = Http::with_reachability(config, start, move |sent| -> ReplyFuture {
        let before = notes.times(sent.url.path()).len();
        notes.note(&sent);
        let reply = script(&sent, before);
        Box::pin(ready(Ok(reply)))
    });
    Ok(App {
        http: Arc::new(http),
        session,
        seen,
    })
}

macro_rules! app {
    ($script:expr) => {
        try_app(Reachability::Reachable, $script).expect("setup")
    };
}

fn run<T>(future: impl Future<Output = T>) -> T {
    block_on_paused(future).expect("runtime")
}

fn too_many(wait: Option<u64>) -> HttpError {
    HttpError::Status {
        status: 429,
        code: ErrorCode::TooManyRequests,
        wait: wait.map(Duration::from_secs),
    }
}

fn secs(times: &[u64]) -> Vec<Duration> {
    times.iter().copied().map(Duration::from_secs).collect()
}

/// When `/books` is asked while every answer is a 429 with `headers`, and the failure.
async fn refused_with(headers: Headers) -> (Vec<Duration>, Option<HttpError>) {
    let app = app!(move |_, _| limited(headers));
    let failure = app.http.get("/books").send().await.err();
    (app.seen.times("/books"), failure)
}

#[test]
fn each_form_of_the_header_names_the_wait() {
    let forms: [(Headers, u64); 7] = [
        (&[("retry-after", "3")], 3),
        (&[("retry-after-short", " 1 ")], 1),
        (&[("retry-after-medium", "7")], 7),
        (&[("retry-after-long", "9")], 9),
        (&[("retry-after-short", "1"), ("retry-after-long", "6")], 6),
        // By the clock of the server, which is years from the one of this machine.
        (
            &[
                ("date", NOW),
                ("retry-after", "Sat, 02 Jan 2027 10:00:05 GMT"),
            ],
            5,
        ),
        (&[("retry-after", "soon"), ("retry-after-medium", "4")], 4),
    ];
    for (headers, wait) in forms {
        let (times, failure) = run(refused_with(headers));
        // Three repeats at most, and 10 s of waiting in all.
        let made = (0..=3).map(|nth| wait * nth).filter(|due| *due <= 10);
        let wanted = secs(&made.collect::<Vec<_>>());
        assert_eq!(times, wanted, "{headers:?}");
        assert_eq!(failure, Some(too_many(Some(wait))), "{headers:?}");
    }
}

#[test]
fn an_answer_with_no_wait_that_can_be_read_is_asked_again_after_1_2_and_4_s() {
    let forms: [Headers; 6] = [
        &[],
        &[("retry-after", "soon")],
        &[("retry-after", "")],
        &[("retry-after", "1.5")],
        &[("retry-after-short", "-1")],
        &[
            ("date", NOW),
            ("retry-after", "Sat, 02 Jan 2027 09:59:00 GMT"),
        ],
    ];
    for headers in forms {
        let (times, failure) = run(refused_with(headers));
        assert_eq!(times, secs(&[0, 1, 3, 7]), "{headers:?}");
        assert_eq!(failure, Some(too_many(None)), "{headers:?}");
    }
}

#[test]
fn a_date_without_the_time_of_the_server_is_read_by_the_clock_of_the_device() {
    let headers: Headers = &[("retry-after", "Fri, 01 Jan 2100 00:00:00 GMT")];
    let (times, failure) = run(refused_with(headers));
    assert_eq!(times, secs(&[0]));
    let Some(HttpError::Status {
        wait: Some(wait), ..
    }) = failure
    else {
        panic!("{failure:?}");
    };
    // A day is the most a failure reports.
    assert_eq!(wait, Duration::from_hours(24));
}

#[test]
fn waits_of_10_s_in_all_are_made_and_one_of_11_s_fails_at_once_with_the_wait() {
    let (made, _) = run(refused_with(&[("retry-after-medium", "10")]));
    assert_eq!(made, secs(&[0, 10]));
    let (two, failure) = run(refused_with(&[("retry-after-medium", "4")]));
    assert_eq!(two, secs(&[0, 4, 8]));
    assert_eq!(failure, Some(too_many(Some(4))));
    let (longer, failure) = run(refused_with(&[("retry-after-long", "11")]));
    assert_eq!(longer, secs(&[0]));
    assert_eq!(failure, Some(too_many(Some(11))));
}

#[test]
fn a_request_that_changes_data_is_sent_again_whole_and_answered() {
    run(async {
        let app = app!(once(limited(&[])));
        let sent = app.http.post("/book-requests").body("a book").send().await;
        assert_eq!(sent.expect("answered").status(), StatusCode::OK);
        let record = app.http.recorded();
        assert_eq!(record.len(), 2);
        assert!(
            record
                .iter()
                .all(|each| each.body.as_deref() == Some(b"a book"))
        );
        assert!(
            record
                .iter()
                .all(|each| each.headers.contains_key("authorization"))
        );
    });
}

#[test]
fn a_throttled_redirect_target_is_asked_again_without_the_request_before_it() {
    run(async {
        let app = app!(|sent, before| match (sent.url.path(), before) {
            ("/book-requests", _) => wire(303, &[("location", "/done")], ""),
            (_, 0) => limited(&[]),
            _ => fine(),
        });
        app.http.post("/book-requests").send().await.expect("sent");
        assert_eq!(app.seen.times("/book-requests"), secs(&[0]));
        assert_eq!(app.seen.times("/done"), secs(&[0, 1]));
    });
}

#[test]
fn a_wait_that_would_end_after_the_deadline_is_not_made() {
    run(async {
        let app = app!(|_, _| limited(&[("retry-after", "4")]));
        let request = app.http.get("/books").deadline(Duration::from_secs(6));
        // Not "deadline exceeded", which says that the server was silent.
        assert_eq!(request.send().await.err(), Some(too_many(Some(4))));
        assert_eq!(app.seen.times("/books"), secs(&[0, 4]));
        assert_eq!(app.seen.start.elapsed(), Duration::from_secs(4));
    });
}

async fn sign_out_after_2_s(app: &App) -> Duration {
    sleep(Duration::from_secs(2)).await;
    app.session.detach();
    app.seen.start.elapsed()
}

#[test]
fn a_sign_out_during_the_wait_ends_it_at_once_and_nothing_is_sent() {
    run(async {
        let app = app!(|_, _| limited(&[("retry-after", "9")]));
        let request = app.http.get("/books").send();
        let (sent, left) = tokio::join!(request, sign_out_after_2_s(&app));
        assert_eq!(sent.err(), Some(HttpError::Stale));
        assert_eq!(app.seen.start.elapsed(), left);
        sleep(Duration::from_secs(60)).await;
        assert_eq!(app.seen.times("/books"), secs(&[0]));
    });
}

#[test]
fn a_caller_that_leaves_during_the_wait_sends_nothing_more() {
    run(async {
        let app = app!(|_, _| limited(&[("retry-after", "3")]));
        let request = app.http.get("/books").send();
        assert!(timeout(Duration::from_secs(1), request).await.is_err());
        sleep(Duration::from_secs(60)).await;
        assert_eq!(app.seen.times("/books"), secs(&[0]));
    });
}

async fn ask(http: Arc<Http>) -> Result<(), HttpError> {
    http.get("/books").send().await.map(drop)
}

/// The moments at which `count` requests refused together are sent again.
async fn come_back(count: usize) -> Vec<Duration> {
    let app = app!(move |_, before| if before < count {
        limited(&[("retry-after-short", "1")])
    } else {
        fine()
    });
    let tasks: Vec<_> = (0..count)
        .map(|_| tokio::spawn(ask(Arc::clone(&app.http))))
        .collect();
    for task in tasks {
        assert_eq!(task.await.expect("joined"), Ok(()));
    }
    app.seen.times("/books").split_off(count)
}

#[test]
fn requests_refused_together_come_back_one_after_the_other() {
    let times = run(come_back(10));
    let wanted: Vec<_> = (0..10)
        .map(|place| Duration::from_secs(1) + THROTTLE_GAP * place)
        .collect();
    assert_eq!(times, wanted);
}

#[test]
fn a_crowd_shares_the_places_so_its_line_stays_short() {
    let times = run(come_back(30));
    let last = Duration::from_secs(1) + THROTTLE_GAP * (THROTTLE_PLACES - 1);
    assert_eq!(times.last(), Some(&last));
    for time in &times {
        assert_eq!(times.iter().filter(|other| *other == time).count(), 3);
    }
}

/// The status and the wait of the answer to a throttled `POST`, and how often it was sent.
async fn throttled_post(route: &str) -> (u16, Option<Duration>, usize) {
    let app = app!(|_, _| limited(&[("retry-after-short", "2")]));
    let answer = app.http.post(route).any_status().send().await;
    let answer = answer.expect("response");
    let sent = app.http.recorded().len();
    (answer.status().as_u16(), answer.retry_after(), sent)
}

#[test]
fn sign_in_sign_up_the_refresh_and_the_mfa_routes_are_sent_once() {
    let routes = [
        endpoint::SIGN_IN,
        endpoint::SIGN_UP,
        endpoint::AUTH_REFRESH,
        endpoint::MFA_VERIFY_LOGIN,
        endpoint::MFA_STATUS,
        endpoint::MFA_TOTP_SETUP,
        endpoint::MFA_TOTP_VERIFY_SETUP,
        endpoint::MFA_TOTP_DISABLE,
        "/auth/signin/",
        "/auth/signin?next=home",
    ];
    for route in routes {
        let wait = Some(Duration::from_secs(2));
        assert_eq!(run(throttled_post(route)), (429, wait, 1), "{route}");
    }
}

#[test]
fn a_caller_of_any_status_gets_the_429_after_the_repeats() {
    run(async {
        let app = app!(|_, _| limited(&[]));
        let answer = app.http.post("/book-requests").any_status().send().await;
        assert_eq!(answer.expect("response").status().as_u16(), 429);
        assert_eq!(app.http.recorded().len(), 4);
    });
}

#[test]
fn a_request_of_a_caller_that_waits_by_itself_is_sent_once_and_its_failure_has_the_wait() {
    run(async {
        let app = app!(|_, _| limited(&[("retry-after-short", "1")]));
        let failure = app.http.get("/chapters/1").once().send().await.err();
        assert_eq!(failure, Some(too_many(Some(1))));
        assert_eq!(app.seen.times("/chapters/1").len(), 1);
    });
}

#[test]
fn a_stream_is_sent_once_and_its_failure_has_the_wait() {
    run(async {
        let app = app!(|_, _| limited(&[("retry-after", "2")]));
        let failure = app.http.get("/s3/1.webp").send_stream().await.err();
        assert_eq!(failure, Some(too_many(Some(2))));
        assert_eq!(app.http.recorded().len(), 1);
    });
}

/// How often `document` is sent while the api throttles it, and the failure.
async fn throttled_call(document: &str) -> (usize, Option<HttpError>) {
    let app = app!(|_, _| wire(200, &[("retry-after-short", "1")], THROTTLED));
    let answer: Result<Value, _> = app.http.graphql(document, &json!({})).await;
    (app.http.recorded().len(), answer.err())
}

#[test]
fn a_throttled_query_is_sent_again_and_ends_as_too_many_requests() {
    let documents = [
        "query Books { books { id } }",
        "{ books { id } }",
        "# a comment ends here\rquery Books { books { id } }",
        "query($id: ID!) { book(id: $id) { id } }",
        "\n  # mutation\n, query Books { books { id } }",
    ];
    for document in documents {
        let (sent, failure) = run(throttled_call(document));
        assert_eq!(sent, 4, "{document}");
        assert_eq!(failure, Some(too_many(Some(1))), "{document}");
    }
}

#[test]
fn a_throttled_document_that_may_change_data_is_sent_once() {
    let documents = [
        "mutation Like { like(id: 1) }",
        "# query\nmutation { like(id: 1) }",
        "fragment F on Book { id } mutation { like(id: 1) { ...F } }",
        "# only a comment",
        "# a comment ends here\rmutation { like(id: 1) }",
    ];
    for document in documents {
        let (sent, failure) = run(throttled_call(document));
        assert_eq!(sent, 1, "{document}");
        assert_eq!(failure, Some(too_many(Some(1))), "{document}");
    }
}

#[test]
fn a_throttled_query_that_is_answered_on_the_second_try_is_a_result() {
    run(async {
        let app = app!(once(wire(200, &[], THROTTLED)));
        let answer: Result<Value, _> = app.http.graphql("{ books { id } }", &json!({})).await;
        assert_eq!(answer, Ok(json!({"books": []})));
        assert_eq!(app.seen.times(endpoint::GRAPHQL), secs(&[0, 1]));
    });
}

#[test]
fn the_partial_call_is_too_many_requests_also_beside_data() {
    run(async {
        let app = app!(|_, _| wire(200, &[], THROTTLED));
        let answer = app
            .http
            .graphql_partial::<_, Value>("{ books { id } }", &json!({}))
            .await;
        assert_eq!(answer.err(), Some(too_many(None)));
    });
}

#[test]
fn a_mutation_refused_with_the_status_is_sent_once() {
    run(async {
        let app = app!(|_, _| limited(&[]));
        let answer: Result<Value, _> = app.http.graphql("mutation { a }", &json!({})).await;
        assert_eq!(answer.err(), Some(too_many(None)));
        assert_eq!(app.http.recorded().len(), 1);
    });
}

#[test]
fn a_rest_answer_that_holds_the_words_of_the_throttler_is_a_result() {
    run(async {
        let app = app!(|_, _| wire(200, &[], THROTTLED));
        assert!(app.http.get("/books").send().await.is_ok());
        assert_eq!(app.http.recorded().len(), 1);
    });
}

#[test]
fn a_429_and_its_waits_leave_the_server_reachable_and_start_no_probe() {
    run(async {
        let app = app!(|_, _| limited(&[("retry-after", "10")]));
        let mut watch = app.http.reachability();
        app.http.get("/books").send().await.expect_err("refused");
        assert_eq!(watch.take_change(), None);
        assert_eq!(app.seen.times(HEALTH).len(), 0);
    });
}

#[test]
fn a_429_does_not_say_that_a_server_that_was_away_is_back() {
    run(async {
        let app = try_app(Reachability::Unreachable, |_, _| limited(&[])).expect("setup");
        sleep(Duration::from_secs(1)).await;
        app.http
            .get("/books")
            .any_status()
            .send()
            .await
            .expect("answered");
        sleep(Duration::from_secs(120)).await;
        assert_eq!(app.http.reachability().current(), Reachability::Unreachable);
        // The next probe comes when it was due, not a stable period after the 429.
        assert_eq!(
            app.seen.times(HEALTH).first(),
            Some(&Duration::from_secs(2))
        );
        assert!(app.seen.times(HEALTH).len() < 10);
    });
}

#[test]
fn a_throttled_probe_does_not_report_a_server_away() {
    run(async {
        let app = app!(|_, _| limited(&[]));
        app.http.network_changed();
        sleep(RECEIVE_TIMEOUT).await;
        assert_eq!(app.seen.times(HEALTH).len(), 1);
        assert_eq!(app.http.reachability().current(), Reachability::Reachable);
    });
}

/// When a request refused with a wait of 3 s comes back after `before` has run.
async fn comes_back_after(app: &App, before: impl Future<Output = ()>) -> Duration {
    before.await;
    let asked = app.seen.start.elapsed();
    app.http.get("/live").send().await.expect("answered");
    let times = app.seen.times("/live");
    times.last().expect("sent").saturating_sub(asked)
}

/// `/live` is throttled once, every other route always.
fn one_live_route(sent: &SentRequest, before: usize) -> WireResponse {
    if sent.url.path() == "/live" && before > 0 {
        fine()
    } else {
        limited(&[("retry-after", "3")])
    }
}

async fn leave_after_1_s(http: Arc<Http>) {
    let left = timeout(Duration::from_secs(1), ask_for(http, None)).await;
    left.expect_err("still waiting");
}

/// Sends `/gone` nine times at once and leaves each after a second.
async fn nine_leave(http: Arc<Http>) {
    join_nine(|| tokio::spawn(leave_after_1_s(Arc::clone(&http)))).await;
}

/// Sends `/gone` nine times at once with a deadline that ends before the wait.
async fn nine_are_out_of_time(http: Arc<Http>) {
    let total = Some(Duration::from_secs(2));
    join_nine(|| tokio::spawn(ask_for(Arc::clone(&http), total))).await;
}

async fn join_nine<T>(start: impl Fn() -> tokio::task::JoinHandle<T>) {
    let tasks: Vec<_> = (0..9).map(|_| start()).collect();
    for task in tasks {
        task.await.expect("joined");
    }
}

async fn ask_for(http: Arc<Http>, deadline: Option<Duration>) {
    let request = http.get("/gone");
    let request = match deadline {
        Some(total) => request.deadline(total),
        None => request,
    };
    request.send().await.expect_err("refused");
}

#[test]
fn callers_that_left_give_their_places_back() {
    run(async {
        let app = app!(one_live_route);
        let wait = comes_back_after(&app, nine_leave(Arc::clone(&app.http))).await;
        assert_eq!(wait, Duration::from_secs(3));
    });
}

#[test]
fn requests_refused_for_their_deadline_give_their_places_back() {
    run(async {
        let app = app!(one_live_route);
        let wait = comes_back_after(&app, nine_are_out_of_time(Arc::clone(&app.http))).await;
        assert_eq!(wait, Duration::from_secs(3));
    });
}

#[test]
fn a_request_that_came_back_gives_its_place_back() {
    // Each repeat is due at the moment the one before was sent.
    let (times, _) = run(refused_with(&[("retry-after", "0")]));
    assert_eq!(times, secs(&[0, 0, 0, 0]));
}

/// How a request with a deadline of 1.2 s ends.
async fn ask_briefly(app: &App) -> Option<HttpError> {
    let request = app.http.get("/books").deadline(Duration::from_millis(1200));
    request.send().await.err()
}

async fn ask_after(app: &App, later: Duration) -> Result<(), HttpError> {
    sleep(later).await;
    ask(Arc::clone(&app.http)).await
}

fn refused_twice(_: &SentRequest, before: usize) -> WireResponse {
    match before {
        0 | 1 => limited(&[]),
        _ => fine(),
    }
}

#[test]
fn requests_refused_some_ms_apart_come_back_a_gap_apart() {
    run(async {
        let app = app!(refused_twice);
        let (now, later) = (Duration::ZERO, Duration::from_millis(10));
        let both = tokio::join!(ask_after(&app, now), ask_after(&app, later));
        assert_eq!(both, (Ok(()), Ok(())));
        // The second was due 10 ms after the first: it takes the next place from there.
        let wanted = [0, 10, 1000, 1360].map(Duration::from_millis);
        assert_eq!(app.seen.times("/books"), wanted);
    });
}

#[test]
fn a_place_in_the_line_after_the_deadline_is_not_waited_for() {
    run(async {
        let app = app!(|_, _| limited(&[("retry-after", "1")]));
        let both = tokio::join!(ask_briefly(&app), ask_briefly(&app));
        assert_eq!(both, (Some(too_many(Some(1))), Some(too_many(Some(1)))));
        // The second was due at 1.35 s, after its deadline of 1.2 s.
        assert_eq!(app.seen.times("/books"), secs(&[0, 0, 1]));
    });
}

#[test]
fn a_place_in_the_line_past_the_budget_is_not_waited_for() {
    run(async {
        let app = app!(|_, _| limited(&[("retry-after", "10")]));
        let both = tokio::join!(app.http.get("/books").send(), app.http.get("/books").send());
        assert!(both.0.is_err() && both.1.is_err());
        assert_eq!(app.seen.times("/books"), secs(&[0, 0, 10]));
    });
}

#[test]
fn a_throttler_error_that_is_not_the_first_of_the_list_counts() {
    run(async {
        let app = app!(once(wire(200, &[], SECOND)));
        let answer: Result<Value, _> = app.http.graphql("{ books { id } }", &json!({})).await;
        assert_eq!(answer, Ok(json!({"books": []})));
    });
}

/// Stores a token of the same user with another role after a second.
async fn change_the_roles(app: &App) {
    sleep(Duration::from_secs(1)).await;
    let origin = ServerOrigin::new(SERVER).expect("origin");
    let tokens = Credentials::new(origin, Token::new(WITH_ROLE), Token::new("next"));
    app.session.store_rotated(tokens).expect("stored");
}

#[test]
fn new_roles_of_the_same_user_do_not_end_the_wait() {
    run(async {
        let app = app!(once(limited(&[("retry-after", "3")])));
        let mut states = app.session.auth_state();
        let (sent, ()) = tokio::join!(app.http.get("/books").send(), change_the_roles(&app));
        assert!(states.changed().await.is_some(), "the auth state changed");
        assert!(sent.is_ok());
        assert_eq!(app.seen.times("/books"), secs(&[0, 3]));
    });
}

#[test]
fn only_a_429_carries_a_wait() {
    run(async {
        let app = app!(|_, _| wire(503, &[("retry-after", "5")], ""));
        let failure = app.http.get("/books").send().await.err();
        let code = ErrorCode::ServerError;
        let (status, wait) = (503, None);
        assert_eq!(failure, Some(HttpError::Status { status, code, wait }));
        assert_eq!(app.http.recorded().len(), 1);
    });
}

#[test]
fn a_number_of_seconds_too_large_to_hold_is_a_very_long_wait() {
    let (times, failure) = run(refused_with(&[("retry-after", "99999999999999999999999")]));
    assert_eq!(times, secs(&[0]));
    assert_eq!(failure, Some(too_many(Some(86_400))));
}

fn fine_once(_: &SentRequest, before: usize) -> WireResponse {
    match before {
        0 => fine(),
        _ => limited(&[]),
    }
}

#[test]
fn a_throttled_probe_in_the_stable_period_does_not_report_the_server_back() {
    run(async {
        let app = try_app(Reachability::Unreachable, fine_once).expect("setup");
        sleep(Duration::from_secs(120)).await;
        assert!(app.seen.times(HEALTH).len() > 2);
        assert_eq!(app.http.reachability().current(), Reachability::Unreachable);
    });
}

/// Asks for a list that is always refused, waiting as `waiting` says. The times of the sends.
async fn refused_while(waiting: Waiting, headers: Headers) -> Vec<Duration> {
    let app = app!(move |_, _| limited(headers));
    let sent = app.http.get("/books").waiting(waiting).send().await;
    assert!(sent.is_err());
    app.seen.times("/books")
}

#[test]
fn a_brief_wait_makes_one_repeat_and_gives_up() {
    run(async {
        let times = refused_while(Waiting::Brief, &[]).await;
        assert_eq!(times, secs(&[0, 1]));
    });
}

#[test]
fn a_brief_wait_does_not_start_a_wait_it_cannot_end() {
    run(async {
        let started = Instant::now();
        let times = refused_while(Waiting::Brief, &[("retry-after", "5")]).await;
        assert_eq!(times, secs(&[0]));
        assert_eq!(started.elapsed(), Duration::ZERO);
        // The same header is waited for by a read with nothing to show.
        let times = refused_while(Waiting::Full, &[("retry-after", "5")]).await;
        assert_eq!(times, secs(&[0, 5, 10]));
    });
}
