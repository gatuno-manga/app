//! Sample: stub an API endpoint with `HttpMock` and call it over HTTP.
//!
//! Scenarios return what they observed and the `#[test]` functions assert on
//! it: the workspace lints forbid `panic` (and so `assert!`) in functions that
//! return `Result`.

use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, block_on};

type Observed = Result<(u16, String), Box<dyn std::error::Error>>;

async fn get(mock: &HttpMock, route: &str) -> Observed {
    let response = reqwest::get(format!("{}{route}", mock.uri())).await?;
    let status = response.status().as_u16();
    Ok((status, response.text().await?))
}

async fn get_stubbed_ping() -> Observed {
    let mock = HttpMock::start().await;
    Mock::given(method("GET"))
        .and(path("/ping"))
        .respond_with(ResponseTemplate::new(200).set_body_string("pong"))
        .expect(1)
        .mount(mock.server())
        .await;
    get(&mock, "/ping").await
}

async fn get_unstubbed_path() -> Observed {
    let mock = HttpMock::start().await;
    get(&mock, "/missing").await
}

#[test]
fn stubbed_endpoint_returns_its_status_and_body() {
    let (status, body) = block_on(get_stubbed_ping())
        .expect("runtime")
        .expect("request");

    assert_eq!(status, 200);
    assert_eq!(body, "pong");
}

#[test]
fn unmatched_path_returns_404() {
    let (status, _body) = block_on(get_unstubbed_path())
        .expect("runtime")
        .expect("request");

    assert_eq!(status, 404);
}
