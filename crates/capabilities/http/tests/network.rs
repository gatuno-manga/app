//! The client over reqwest, against the `HttpMock` of the testkit: real sockets, plain http.

use std::error::Error;
use std::future::Future;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;

use gatuno_core::{ErrorCode, ServerOrigin, UserId};
use gatuno_http::endpoint::HEALTH_LIVENESS;
use gatuno_http::{Config, Http, HttpError, Reachability, Watch};
use gatuno_session::{Cookies, Secret, Session, TestAuth};
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, MockServer, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, RefusedPort, block_on};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const GZIP: &[u8] = &[0x1f, 0x8b, 0x08, 0x00, 0x01, 0x02];

fn try_session(server: &HttpMock) -> Result<Arc<Session>, Box<dyn Error>> {
    let origin = ServerOrigin::new(&server.uri())?;
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let session =
        Session::with_auth_state(Arc::new(FakeSecretStore::new()), origin.clone(), &auth)?;
    session.store_cookies(Cookies::new(origin, Secret::new(b"sid=abc".to_vec())))?;
    Ok(Arc::new(session))
}

/// A client signed in on `server`, with `base` as its server URL, or none.
fn try_client(server: &HttpMock, base: Option<&str>) -> Result<Http, Box<dyn Error>> {
    let origin = base.map(ServerOrigin::new).transpose()?;
    Ok(Http::build(Config::new(
        try_session(server)?,
        origin.map(Into::into),
        "device-1",
    ))?)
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
macro_rules! client {
    ($server:expr, $base:expr) => {
        try_client($server, $base).expect("setup")
    };
}

async fn serve(server: &MockServer, route: &str, template: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(template)
        .mount(server)
        .await;
}

async fn headers_of(server: &MockServer, route: &str) -> Vec<String> {
    let seen = server.received_requests().await.unwrap_or_default();
    seen.iter()
        .filter(|request| request.url.path() == route)
        .flat_map(|request| request.headers.iter().map(|(name, _)| name.to_string()))
        .collect()
}

fn assert_absent(headers: &[String], names: &[&str]) {
    let sent: Vec<_> = names.iter().filter(|name| has(headers, name)).collect();
    assert!(sent.is_empty(), "sent: {sent:?}");
}

fn assert_present(headers: &[String], names: &[&str]) {
    let missing: Vec<_> = names.iter().filter(|name| !has(headers, name)).collect();
    assert!(missing.is_empty(), "missing: {missing:?}");
}

fn has(headers: &[String], name: &str) -> bool {
    headers.iter().any(|seen| seen.eq_ignore_ascii_case(name))
}

#[test]
fn a_request_goes_through_reqwest_with_the_credentials() {
    run!(async {
        let (api, _other) = (HttpMock::start().await, ());
        serve(
            api.server(),
            "/books",
            ResponseTemplate::new(200).set_body_string("[]"),
        )
        .await;
        let http = client!(&api, Some(&api.uri()));
        let reply = http.get("/books").send().await.expect("sent");
        assert_eq!(reply.body().as_ref(), b"[]");
        let headers = headers_of(api.server(), "/books").await;
        assert_present(
            &headers,
            &[
                "authorization",
                "cookie",
                "x-device-id",
                "x-client-platform",
                "referer",
            ],
        );
        assert!(!has(&headers, "accept-encoding"));
    });
}

#[test]
fn a_401_maps_to_unauthorized_over_reqwest() {
    run!(async {
        let api = HttpMock::start().await;
        Mock::given(method("POST"))
            .and(path("/auth/signin"))
            .respond_with(ResponseTemplate::new(401))
            .mount(api.server())
            .await;
        let error = client!(&api, Some(&api.uri()))
            .post("/auth/signin")
            .send()
            .await
            .expect_err("401");
        assert_eq!(error.code(), ErrorCode::Unauthorized);
    });
}

#[test]
fn in_the_no_server_state_a_path_fails_and_a_full_url_is_sent_bare() {
    run!(async {
        let api = HttpMock::start().await;
        serve(api.server(), "/health/liveness", ResponseTemplate::new(200)).await;
        let http = client!(&api, None);
        let error = http.get("/books").send().await.expect_err("no server");
        assert_eq!(error, HttpError::NoServer);
        let probe = format!("{}/health/liveness", api.uri());
        http.get(&probe).send().await.expect("probe");
        let headers = headers_of(api.server(), "/health/liveness").await;
        assert_absent(&headers, &["authorization", "cookie", "x-device-id"]);
    });
}

#[test]
fn the_setter_moves_a_no_server_client_to_the_server() {
    run!(async {
        let api = HttpMock::start().await;
        serve(api.server(), "/books", ResponseTemplate::new(200)).await;
        let http = client!(&api, None);
        let origin = ServerOrigin::new(&api.uri()).expect("origin");
        http.set_base_url(origin.clone().into()).expect("first");
        assert!(http.set_base_url(origin.into()).is_err());
        http.get("/books").send().await.expect("sent");
    });
}

#[test]
fn an_image_on_another_host_gets_no_credentials() {
    run!(async {
        let (api, images) = (HttpMock::start().await, HttpMock::start().await);
        serve(images.server(), "/cover.png", ResponseTemplate::new(200)).await;
        let http = client!(&api, Some(&api.uri()));
        http.get(&format!("{}/cover.png", images.uri()))
            .send()
            .await
            .expect("image");
        let headers = headers_of(images.server(), "/cover.png").await;
        assert_absent(
            &headers,
            &[
                "authorization",
                "cookie",
                "x-device-id",
                "x-client-platform",
            ],
        );
        assert!(has(&headers, "referer"));
    });
}

#[test]
fn a_redirect_that_leaves_the_server_origin_drops_the_credentials() {
    run!(async {
        let (api, images) = (HttpMock::start().await, HttpMock::start().await);
        let target = format!("{}/cover.png", images.uri());
        serve(
            api.server(),
            "/go",
            ResponseTemplate::new(302).insert_header("location", target.as_str()),
        )
        .await;
        serve(images.server(), "/cover.png", ResponseTemplate::new(200)).await;
        client!(&api, Some(&api.uri()))
            .get("/go")
            .send()
            .await
            .expect("followed");
        assert!(has(&headers_of(api.server(), "/go").await, "authorization"));
        let headers = headers_of(images.server(), "/cover.png").await;
        assert_absent(&headers, &["authorization", "cookie", "x-device-id"]);
    });
}

#[test]
fn a_gzip_response_is_not_decoded() {
    run!(async {
        let api = HttpMock::start().await;
        let template = ResponseTemplate::new(200)
            .insert_header("content-encoding", "gzip")
            .set_body_raw(GZIP.to_vec(), "application/octet-stream");
        serve(api.server(), "/books", template).await;
        let reply = client!(&api, Some(&api.uri()))
            .get("/books")
            .send()
            .await
            .expect("sent");
        assert_eq!(reply.body().as_ref(), GZIP);
        assert_eq!(
            reply
                .headers()
                .get("content-encoding")
                .map(gatuno_testkit::wiremock::http::HeaderValue::as_bytes),
            Some(&b"gzip"[..])
        );
        assert!(reply.headers().get("content-length").is_some());
    });
}

#[test]
fn a_refused_connection_is_offline() {
    let closed = RefusedPort::bind().expect("port");
    let uri = closed.uri();
    run!(async {
        let api = HttpMock::start().await;
        let error = client!(&api, Some(&uri))
            .get("/books")
            .send()
            .await
            .expect_err("refused");
        assert_eq!(error, HttpError::Offline);
    });
}

/// Waits until the mock has seen the probe of the start, which is sent right after the build.
async fn probed(api: &HttpMock) {
    while requests_to(api.server(), HEALTH_LIVENESS).await == 0 {
        tokio::time::sleep(std::time::Duration::from_millis(5)).await;
    }
}

async fn requests_to(server: &MockServer, route: &str) -> usize {
    let seen = server.received_requests().await.unwrap_or_default();
    seen.iter()
        .filter(|request| request.url.path() == route)
        .count()
}

/// Whether the client turns unreachable within a few seconds.
async fn turns_unreachable(client: &Http) -> bool {
    let turned = until_unreachable(client.reachability());
    matches!(
        tokio::time::timeout(std::time::Duration::from_secs(5), turned).await,
        Ok(Some(()))
    )
}

async fn until_unreachable(mut watch: Watch<Reachability>) -> Option<()> {
    while watch.current() != Reachability::Unreachable {
        watch.changed().await?;
    }
    Some(())
}

#[test]
fn a_client_over_a_fresh_mock_stays_reachable() {
    run!(async {
        let api = HttpMock::start().await;
        let client = client!(&api, Some(&api.uri()));
        probed(&api).await;
        // The verdict of the probe is applied after its answer; give it time to turn.
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        assert_eq!(client.reachability().current(), Reachability::Reachable);
    });
}

#[test]
fn a_mock_started_without_health_is_found_unreachable() {
    run!(async {
        let api = HttpMock::start_without_health().await;
        let client = client!(&api, Some(&api.uri()));
        probed(&api).await;
        assert!(turns_unreachable(&client).await);
    });
}

#[test]
fn a_health_stub_of_the_test_wins_over_the_default() {
    run!(async {
        let api = HttpMock::start().await;
        serve(api.server(), HEALTH_LIVENESS, ResponseTemplate::new(503)).await;
        let client = client!(&api, Some(&api.uri()));
        probed(&api).await;
        assert!(turns_unreachable(&client).await);
    });
}

#[test]
fn a_response_slower_than_the_receive_timeout_is_transient() {
    run!(async {
        let api = HttpMock::start().await;
        let slow = ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(4));
        serve(api.server(), "/slow", slow).await;
        let error = client!(&api, Some(&api.uri()))
            .get("/slow")
            .send()
            .await
            .expect_err("timed out");
        assert_eq!(error, HttpError::Transient);
    });
}

#[test]
fn a_request_with_its_own_timeouts_outlasts_the_receive_timeout() {
    run!(async {
        let api = HttpMock::start().await;
        let slow = ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(4));
        serve(api.server(), "/slow", slow).await;
        let patient = std::time::Duration::from_secs(30);
        let reply = client!(&api, Some(&api.uri()))
            .get("/slow")
            .timeouts(patient, patient)
            .send()
            .await;
        assert_eq!(reply.map(|reply| reply.status().as_u16()), Ok(200));
    });
}

#[test]
fn a_request_with_its_own_timeouts_is_transient_when_the_answer_starts_too_late() {
    run!(async {
        let api = HttpMock::start().await;
        let slow = ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(4));
        serve(api.server(), "/slow", slow).await;
        let short = std::time::Duration::from_millis(500);
        let reply = client!(&api, Some(&api.uri()))
            .get("/slow")
            .timeouts(short, short)
            .send()
            .await;
        assert_eq!(reply.map(|_| ()), Err(HttpError::Transient));
    });
}

/// A server that answers at once with the head and the first half of a 10 byte body, then stalls
/// for `stall` before the other half.
fn stalling_server(stall: std::time::Duration) -> std::io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let uri = format!("http://{}", listener.local_addr()?);
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept()?;
        stream.read_exact(&mut [0; 16])?;
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n01234")?;
        stream.flush()?;
        std::thread::sleep(stall);
        stream.write_all(b"56789")
    });
    Ok(uri)
}

/// What a request with `receive` as its timeout makes of a body that stalls for two seconds
/// after its first part.
async fn body_stalled_for_two_seconds(
    uri: &str,
    receive: std::time::Duration,
) -> Result<usize, HttpError> {
    let api = HttpMock::start().await;
    let http = client!(&api, None);
    let send = std::time::Duration::from_secs(30);
    let reply = http.get(uri).timeouts(send, receive).send().await;
    reply.map(|reply| reply.body().len())
}

/// Fails when the per-chunk timeout of the body is removed: the head arrives at once, so only
/// the wait for the next part can end the request.
#[test]
fn a_body_that_stalls_between_parts_for_longer_than_the_receive_timeout_is_transient() {
    let uri = stalling_server(std::time::Duration::from_secs(2)).expect("server");
    let outcome = run!(body_stalled_for_two_seconds(
        &uri,
        std::time::Duration::from_millis(500)
    ));
    assert_eq!(outcome, Err(HttpError::Transient));
}

#[test]
fn a_body_that_stalls_between_parts_for_less_than_the_receive_timeout_is_read_whole() {
    let uri = stalling_server(std::time::Duration::from_secs(2)).expect("server");
    let outcome = run!(body_stalled_for_two_seconds(
        &uri,
        std::time::Duration::from_secs(10)
    ));
    assert_eq!(outcome, Ok(10));
}

const LIMIT: u64 = 1024;

#[test]
fn a_declared_length_over_the_limit_is_too_large() {
    run!(async {
        let api = HttpMock::start().await;
        let template = ResponseTemplate::new(200).set_body_bytes(vec![0; 1025]);
        serve(api.server(), "/big", template).await;
        let http = client!(&api, Some(&api.uri()));
        let error = http.get("/big").max_body(LIMIT).send().await;
        assert_eq!(error.expect_err("over"), HttpError::TooLarge);
    });
}

#[test]
fn a_body_of_the_limit_is_read() {
    run!(async {
        let api = HttpMock::start().await;
        let template = ResponseTemplate::new(200).set_body_bytes(vec![0; 1024]);
        serve(api.server(), "/fits", template).await;
        let http = client!(&api, Some(&api.uri()));
        let reply = http
            .get("/fits")
            .max_body(LIMIT)
            .send()
            .await
            .expect("fits");
        assert_eq!(reply.body().len(), 1024);
    });
}

/// A server that sends a chunked body with no `Content-Length` and never ends it.
fn endless_server() -> std::io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let uri = format!("http://{}", listener.local_addr()?);
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept()?;
        stream.read_exact(&mut [0; 16])?;
        stream.write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n")?;
        let chunk = [b"100\r\n".as_slice(), &[0; 256], b"\r\n"].concat();
        let closed = std::iter::repeat_with(|| stream.write_all(&chunk)).find_map(Result::err);
        closed.map_or(Ok(()), Err)
    });
    Ok(uri)
}

#[test]
fn a_body_with_no_length_is_cut_at_the_limit() {
    let uri = endless_server().expect("server");
    run!(async {
        let api = HttpMock::start().await;
        let http = client!(&api, None);
        let error = http.get(&uri).max_body(LIMIT).send().await;
        assert_eq!(error.expect_err("over"), HttpError::TooLarge);
    });
}

#[test]
fn a_streamed_redirect_that_leaves_the_server_origin_drops_the_credentials() {
    run!(async {
        let (api, images) = (HttpMock::start().await, HttpMock::start().await);
        let target = format!("{}/cover.png", images.uri());
        let redirect = ResponseTemplate::new(302).insert_header("location", target.as_str());
        serve(api.server(), "/go", redirect).await;
        serve(images.server(), "/cover.png", ResponseTemplate::new(200)).await;
        let http = client!(&api, Some(&api.uri()));
        http.get("/go").send_stream().await.expect("followed");
        assert!(has(&headers_of(api.server(), "/go").await, "authorization"));
        let headers = headers_of(images.server(), "/cover.png").await;
        assert_absent(&headers, &["authorization", "cookie", "x-device-id"]);
    });
}

#[test]
fn a_stream_has_no_body_limit_and_a_request_that_sets_one_is_refused() {
    run!(async {
        let api = HttpMock::start().await;
        serve(api.server(), "/f", ResponseTemplate::new(200)).await;
        let http = client!(&api, Some(&api.uri()));
        let refused = http.get("/f").max_body(10).send_stream().await;
        assert_eq!(refused.err(), Some(HttpError::InvalidRequest));
        assert!(headers_of(api.server(), "/f").await.is_empty());
    });
}

/// A server that sends the head of a 1000 byte body and five bytes of it, then reports on the
/// channel when the client closes the connection.
fn watching_server() -> std::io::Result<(String, std::sync::mpsc::Receiver<()>)> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let uri = format!("http://{}", listener.local_addr()?);
    let (closed, watch) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept()?;
        stream.read_exact(&mut [0; 16])?;
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n01234")?;
        let gone = std::iter::repeat_with(|| stream.read(&mut [0; 64]))
            .find(|read| matches!(read, Ok(0) | Err(_)));
        closed
            .send(())
            .map_err(std::io::Error::other)
            .map(|()| gone)
    });
    Ok((uri, watch))
}

#[test]
fn dropping_a_download_releases_the_connection() {
    let (uri, watch) = watching_server().expect("server");
    run!(async {
        let api = HttpMock::start().await;
        let http = client!(&api, Some(&api.uri()));
        let mut download = http.get(&uri).send_stream().await.expect("head");
        assert_eq!(
            download
                .chunk()
                .await
                .expect("chunk")
                .map(|each| each.len()),
            Some(5)
        );
        drop(download);
    });
    let closed = watch.recv_timeout(std::time::Duration::from_secs(5));
    assert!(closed.is_ok(), "the connection was not closed");
}

/// A server that sends five bytes of a ten byte body, waits for the signal, and closes.
fn cutting_server() -> std::io::Result<(String, std::sync::mpsc::Sender<()>)> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let uri = format!("http://{}", listener.local_addr()?);
    let (signal, wait) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept()?;
        stream.read_exact(&mut [0; 16])?;
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 10\r\n\r\n01234")?;
        stream.flush()?;
        wait.recv_timeout(std::time::Duration::from_secs(10))
            .map_err(std::io::Error::other)
    });
    Ok((uri, signal))
}

#[test]
fn a_sign_out_that_cuts_the_connection_reports_stale_not_a_transport_failure() {
    let (uri, signal) = cutting_server().expect("server");
    let after = run!(async {
        let api = HttpMock::start().await;
        let session = try_session(&api).expect("session");
        let config = Config::new(Arc::clone(&session), None, "device-1");
        let http = Http::build(config).expect("client");
        let mut download = http.get(&uri).send_stream().await.expect("head");
        download.chunk().await.expect("first part");
        session.detach();
        signal.send(()).expect("signal");
        download.chunk().await
    });
    assert_eq!(after.err(), Some(HttpError::Stale));
}

/// A server that answers a request with a 302 to `location`.
fn redirecting_server(location: String) -> std::io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let uri = format!("http://{}", listener.local_addr()?);
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept()?;
        stream.read_exact(&mut [0; 16])?;
        let head =
            format!("HTTP/1.1 302 Found\r\nLocation: {location}\r\nContent-Length: 0\r\n\r\n");
        stream.write_all(head.as_bytes())
    });
    Ok(uri)
}

/// Writes a byte every 100 ms until the peer closes.
fn drip(stream: &mut std::net::TcpStream) -> std::io::Result<()> {
    let tick = || {
        std::thread::sleep(std::time::Duration::from_millis(100));
        stream.write_all(b"x")
    };
    let closed = std::iter::repeat_with(tick).find_map(Result::err);
    closed.map_or(Ok(()), Err)
}

/// A server that sends a body one byte at a time, 100 ms apart, with a head that promises far
/// more than it sends.
fn dripping_server() -> std::io::Result<String> {
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let uri = format!("http://{}", listener.local_addr()?);
    std::thread::spawn(move || {
        let (mut stream, _) = listener.accept()?;
        stream.read_exact(&mut [0; 16])?;
        stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 1000\r\n\r\n")?;
        drip(&mut stream)
    });
    Ok(uri)
}

#[test]
fn a_pinned_request_over_a_real_socket_refuses_a_redirect_to_another_origin() {
    let landing = HttpMock::start();
    run!(async {
        let landing = landing.await;
        serve(
            landing.server(),
            "/health/liveness",
            ResponseTemplate::new(200),
        )
        .await;
        let uri = redirecting_server(format!("{}/health/liveness", landing.uri())).expect("server");
        let api = HttpMock::start().await;
        let http = client!(&api, None);
        let failure = http.get(&uri).same_origin_only().bare().send().await.err();
        assert_eq!(failure, Some(HttpError::RedirectRefused));
        assert!(
            landing
                .server()
                .received_requests()
                .await
                .unwrap_or_default()
                .is_empty()
        );
        // Not pinned, the same redirect is followed.
        let uri = redirecting_server(format!("{}/health/liveness", landing.uri())).expect("server");
        http.get(&uri).send().await.expect("followed");
    });
}

#[test]
fn the_deadline_ends_a_body_that_drips_slower_than_the_receive_timeout_would_notice() {
    let uri = dripping_server().expect("server");
    run!(async {
        let api = HttpMock::start().await;
        let http = client!(&api, None);
        let started = std::time::Instant::now();
        let failure = http
            .get(&uri)
            .deadline(std::time::Duration::from_millis(600))
            .send()
            .await
            .err();
        assert_eq!(failure, Some(HttpError::DeadlineExceeded));
        assert!(started.elapsed() < std::time::Duration::from_secs(3));
    });
}
