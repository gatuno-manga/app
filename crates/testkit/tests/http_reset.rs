//! Replacing the answers of the mock server in the middle of a test.

#![cfg(test)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, block_on};

const HEALTH: &str = "/health/liveness";

async fn status(uri: &str, route: &str) -> u16 {
    let answer = reqwest::get(format!("{uri}{route}")).await;
    answer.expect("an answer").status().as_u16()
}

async fn serve(api: &HttpMock, route: &str, code: u16) {
    let stub = Mock::given(method("GET")).and(path(route));
    let stub = stub.respond_with(ResponseTemplate::new(code));
    stub.mount(api.server()).await;
}

#[test]
fn a_reset_forgets_the_stubs_and_the_record_and_keeps_the_health_endpoint() {
    block_on(async {
        let api = HttpMock::start().await;
        serve(&api, "/old", 200).await;
        serve(&api, "/both", 200).await;
        assert_eq!(status(&api.uri(), "/old").await, 200);
        api.reset().await.expect("reset");
        assert_eq!(api.requests_without_probe().await.len(), 0);
        serve(&api, "/both", 500).await;
        assert_eq!(status(&api.uri(), HEALTH).await, 200);
        assert_eq!(status(&api.uri(), "/old").await, 404);
        assert_eq!(status(&api.uri(), "/both").await, 500);
        assert_eq!(api.requests_without_probe().await.len(), 2);
    })
    .expect("runtime");
}

#[test]
fn a_test_can_take_the_health_endpoint_away() {
    block_on(async {
        let bare = HttpMock::start_without_health().await;
        bare.reset().await.expect("reset");
        assert_eq!(status(&bare.uri(), HEALTH).await, 404);
        let api = HttpMock::start().await;
        api.reset().await.expect("reset");
        serve(&api, HEALTH, 503).await;
        assert_eq!(status(&api.uri(), HEALTH).await, 503);
    })
    .expect("runtime");
}

/// Asks for the health endpoint until told to stop, and says whether every answer was a 200.
async fn always_healthy(uri: String, stop: Arc<AtomicBool>) -> bool {
    let client = reqwest::Client::new();
    let mut healthy = true;
    while !stop.load(Ordering::Relaxed) {
        let answer = client.get(format!("{uri}{HEALTH}")).send().await;
        healthy &= answer.expect("an answer").status() == 200;
    }
    healthy
}

/// The first answers, so that every prober asks while the server is reset.
async fn probed(api: &HttpMock) {
    while api.request_count(HEALTH).await < 100 {
        tokio::task::yield_now().await;
    }
}

async fn reset_often(api: &HttpMock) {
    for _ in 0..1000 {
        api.reset().await.expect("reset");
    }
}

#[test]
fn a_probe_that_comes_during_a_reset_never_finds_the_server_without_health() {
    let healthy = block_on(async {
        let api = HttpMock::start().await;
        let stop = Arc::new(AtomicBool::new(false));
        let probes = [(); 8].map(|()| tokio::spawn(always_healthy(api.uri(), Arc::clone(&stop))));
        probed(&api).await;
        reset_often(&api).await;
        stop.store(true, Ordering::Relaxed);
        let [one, two, three, four, five, six, seven, eight] = probes;
        tokio::try_join!(one, two, three, four, five, six, seven, eight)
    });
    let all = (true, true, true, true, true, true, true, true);
    assert_eq!(healthy.expect("runtime").expect("the probes"), all);
}
