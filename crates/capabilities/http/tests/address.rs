//! The client on a server address with a base path, over the scripted transport: where requests
//! and the probe go, and which URLs get the bearer token.

use std::error::Error;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{ServerAddress, UserId};
use gatuno_http::{Config, Http, ReplyFuture, SentRequest, WireResponse};
use gatuno_session::{Cookies, Secret, Session, TestAuth};
use gatuno_testkit::time::sleep;
use gatuno_testkit::{FakeSecretStore, block_on_paused};
use http::{HeaderMap, HeaderValue, StatusCode};

const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
const SERVER: &str = "http://host";
const API: &str = "http://host/api";
const IMAGE_HOST: &str = "http://images.example/cover.png";

fn try_client(
    address: &str,
    script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
) -> Result<Http, Box<dyn Error>> {
    let address = ServerAddress::new(address)?;
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER)?,
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let origin = address.origin().clone();
    let store = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(store, origin.clone(), &auth)?;
    session.store_cookies(Cookies::new(origin, Secret::new(b"sid=abc".to_vec())))?;
    let config = Config::new(Arc::new(session), Some(address), "device-1");
    Ok(Http::with_transport(config, script))
}

/// `/old` of any base redirects to `new` beside it; everything else answers 200.
fn answer(sent: &SentRequest) -> ReplyFuture {
    let moved = sent.url.path().ends_with("/old");
    let mut headers = HeaderMap::new();
    if moved {
        headers.insert("location", HeaderValue::from_static("new"));
    }
    let status = if moved {
        StatusCode::FOUND
    } else {
        StatusCode::OK
    };
    Box::pin(async move {
        Ok(WireResponse {
            status,
            headers,
            body: Bytes::new(),
        })
    })
}

/// What was sent for `target`, without the probe of the start.
fn try_sent(address: &str, target: &str) -> Result<Vec<SentRequest>, Box<dyn Error>> {
    block_on_paused(async {
        let http = try_client(address, |sent| answer(&sent))?;
        sleep(Duration::from_millis(10)).await;
        let probes = http.recorded().len();
        http.get(target).send().await?;
        Ok(http.recorded().split_off(probes))
    })?
}

/// What the probe of the start sent.
fn try_probe(address: &str) -> Result<Vec<SentRequest>, Box<dyn Error>> {
    block_on_paused(async {
        let http = try_client(address, |sent| answer(&sent))?;
        sleep(Duration::from_millis(10)).await;
        Ok(http.recorded())
    })?
}

fn urls(sent: &[SentRequest]) -> Vec<&str> {
    sent.iter().map(|sent| sent.url.as_str()).collect()
}

fn bearer(sent: &SentRequest) -> bool {
    sent.headers.contains_key("authorization")
}

macro_rules! sent {
    ($address:expr, $target:expr) => {
        try_sent($address, $target).expect("sent")
    };
}

#[test]
fn an_endpoint_goes_to_the_base_address_plus_the_path() {
    for (address, url) in [
        (API, "http://host/api/books"),
        (SERVER, "http://host/books"),
        ("http://host/api/", "http://host/api/books"),
    ] {
        let sent = sent!(address, "/books");
        assert_eq!(urls(&sent), [url]);
        assert!(sent.iter().all(bearer));
    }
}

#[test]
fn a_server_path_such_as_storage_goes_under_the_base_path() {
    let sent = sent!(API, "/s3/covers/1.png");
    assert_eq!(urls(&sent), ["http://host/api/s3/covers/1.png"]);
    assert!(!sent.iter().any(bearer));
}

#[test]
fn the_probe_asks_the_health_endpoint_under_the_base_path() {
    for (address, url) in [
        (API, "http://host/api/health/liveness"),
        (SERVER, "http://host/health/liveness"),
    ] {
        let sent = try_probe(address).expect("probed");
        assert_eq!(urls(&sent), [url]);
        assert!(!sent.iter().any(bearer));
    }
}

#[test]
fn a_redirect_is_followed_from_the_url_under_the_base_path() {
    let sent = sent!(API, "/old");
    assert_eq!(urls(&sent), ["http://host/api/old", "http://host/api/new"]);
    assert!(sent.iter().all(bearer));
}

#[test]
fn excluded_urls_get_no_bearer_under_the_base_path() {
    for target in [
        "/auth/signin",
        "/auth/refresh",
        "http://host/api/s3/covers/1.png",
        "http://host/s3/covers/1.png",
        "http://host/auth/signup",
    ] {
        assert!(!sent!(API, target).iter().any(bearer), "{target}");
    }
}

#[test]
fn the_base_path_is_taken_off_only_at_a_segment_boundary() {
    // Taken off in the middle of the segment, `/apis3/x` would read as `s3/x`.
    let sent = sent!(API, "http://host/apis3/x");
    assert!(sent.iter().all(bearer));
    let sent = sent!("http://host/api/s", "http://host/api/s3/x");
    assert!(!sent.iter().any(bearer));
}

#[test]
fn a_base_path_that_holds_s3_does_not_withhold_the_bearer() {
    for address in ["http://host/s3", "http://host/x/s3", "http://host/s3/api"] {
        assert!(sent!(address, "/books").iter().all(bearer), "{address}");
        assert!(
            !sent!(address, "/s3/1.png").iter().any(bearer),
            "{address} storage"
        );
    }
}

#[test]
fn a_full_url_to_another_host_is_sent_as_it_is_without_credentials() {
    let sent = sent!(API, IMAGE_HOST);
    assert_eq!(urls(&sent), [IMAGE_HOST]);
    let carried = |name: &str| sent.iter().any(|sent| sent.headers.contains_key(name));
    for name in ["authorization", "cookie", "x-device-id"] {
        assert!(!carried(name), "{name} was sent");
    }
}

fn on_server(targets: [&str; 5]) -> Result<[bool; 5], Box<dyn Error>> {
    block_on_paused(async {
        let http = try_client(API, |sent| answer(&sent))?;
        Ok(targets.map(|target| http.is_on_server(target)))
    })?
}

#[test]
fn a_path_and_a_url_on_the_origin_are_on_the_server_and_nothing_else_is() {
    let targets = [
        "/a.png",
        "http://HOST:80/a.png",
        IMAGE_HOST,
        "http://",
        "ftp://host/a",
    ];
    let found = on_server(targets).expect("client");
    assert_eq!(found, [true, true, false, false, false]);
}
