//! A body read chunk by chunk (`send_stream`), over the scripted transport: the head comes
//! first, the rules of `send` still apply, and a chunk of an ended session is dropped.

use std::error::Error;
use std::future::Future;
use std::sync::Arc;

use bytes::Bytes;
use gatuno_core::{ServerOrigin, UserId};
use gatuno_http::{
    Config, Http, HttpError, Reply, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_session::{Session, TestAuth};
use gatuno_testkit::{FakeSecretStore, block_on_paused};
use http::{HeaderMap, HeaderValue, StatusCode};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const SERVER: &str = "https://gatuno.example";

fn try_session() -> Result<Arc<Session>, Box<dyn Error>> {
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let store = Arc::new(FakeSecretStore::new());
    Ok(Arc::new(Session::with_auth_state(
        store,
        ServerOrigin::new(SERVER)?,
        &auth,
    )?))
}

fn wire(status: u16, body: &'static [u8]) -> WireResponse {
    let mut headers = HeaderMap::new();
    headers.insert("content-length", HeaderValue::from(body.len()));
    WireResponse {
        status: StatusCode::from_u16(status).unwrap_or(StatusCode::OK),
        headers,
        body: Bytes::from_static(body),
    }
}

fn answer(reply: Reply) -> ReplyFuture {
    Box::pin(async move { reply })
}

fn try_client(
    session: Arc<Session>,
    script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
) -> Result<Http, Box<dyn Error>> {
    let config = Config::new(session, Some(ServerOrigin::new(SERVER)?.into()), "device-1");
    try_run(async { Http::with_transport(config, script) })
}

fn try_run<T>(future: impl Future<Output = T>) -> Result<T, Box<dyn Error>> {
    Ok(block_on_paused(future)?)
}

#[test]
fn the_head_and_then_the_body_chunk_by_chunk() {
    let http = try_client(try_session().expect("setup"), |_sent| {
        answer(Ok(wire(200, b"abc")))
    })
    .expect("setup");
    let (status, declared, chunks) = try_run(async {
        let mut download = http.get("/s3/page.webp").send_stream().await?;
        let declared = download.headers().get("content-length").cloned();
        let first = download.chunk().await?;
        let end = download.chunk().await?;
        Ok::<_, HttpError>((download.status(), declared, (first, end)))
    })
    .expect("runtime")
    .expect("a download");
    assert_eq!(status, StatusCode::OK);
    assert_eq!(declared, Some(HeaderValue::from_static("3")));
    assert_eq!(chunks, (Some(Bytes::from_static(b"abc")), None));
}

#[test]
fn a_status_outside_2xx_fails_before_any_body() {
    let http = try_client(try_session().expect("setup"), |_sent| {
        answer(Ok(wire(404, b"gone")))
    })
    .expect("setup");
    let failed = try_run(http.get("/s3/page.webp").send_stream())
        .expect("runtime")
        .err();
    assert!(matches!(
        failed,
        Some(HttpError::Status { status: 404, .. })
    ));
}

#[test]
fn a_failure_of_the_transport_is_typed() {
    let http = try_client(try_session().expect("setup"), |_sent| {
        answer(Err(TransportFailure::Transient))
    })
    .expect("setup");
    let failed = try_run(http.get("/s3/page.webp").send_stream())
        .expect("runtime")
        .err();
    assert_eq!(failed, Some(HttpError::Transient));
}

#[test]
fn a_chunk_read_after_the_session_ended_is_dropped() {
    let held = try_session().expect("setup");
    let http = try_client(Arc::clone(&held), |_sent| answer(Ok(wire(200, b"abc")))).expect("setup");
    let after = try_run(async {
        let mut download = http.get("/s3/page.webp").send_stream().await?;
        held.detach();
        download.chunk().await
    })
    .expect("runtime");
    assert_eq!(after.err(), Some(HttpError::Stale));
}
