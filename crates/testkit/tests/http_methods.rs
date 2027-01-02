//! A request with a method the api does not have for its path.

#![cfg(test)]

use gatuno_testkit::wiremock::matchers::path;
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, api_methods, block_on};

const LOGOUT: &str = "/auth/logout";

/// A stub that matches the path alone, as the one that hid the wrong method of the sign-out.
async fn serve(api: &HttpMock, route: &str) {
    let stub = Mock::given(path(route)).respond_with(ResponseTemplate::new(200));
    stub.with_priority(1).mount(api.server()).await;
}

async fn posted(api: &HttpMock, route: &str) -> u16 {
    let client = reqwest::Client::new();
    let answer = client.post(format!("{}{route}", api.uri())).send().await;
    answer.expect("an answer").status().as_u16()
}

#[test]
#[should_panic(expected = "the api has another method for these paths: [\"POST /auth/logout\"]")]
fn a_wrong_method_fails_the_test_that_ignores_the_answer() {
    block_on(async {
        let api = HttpMock::start().await;
        serve(&api, LOGOUT).await;
        assert_eq!(posted(&api, LOGOUT).await, 404);
    })
    .expect("runtime");
}

#[test]
#[should_panic(expected = "[\"POST /auth/logout\", \"POST /api/books\"]")]
fn a_wrong_method_is_seen_across_a_reset_and_below_the_prefix_of_the_api() {
    block_on(async {
        let api = HttpMock::start_without_health().await;
        posted(&api, LOGOUT).await;
        api.reset().await.expect("reset");
        serve(&api, "/api/books").await;
        assert_eq!(posted(&api, "/api/books").await, 404);
    })
    .expect("runtime");
}

#[test]
fn a_right_method_and_a_path_the_api_does_not_have_reach_the_stubs() {
    block_on(async {
        let api = HttpMock::start().await;
        serve(&api, "/auth/signin").await;
        serve(&api, "/file").await;
        assert_eq!(posted(&api, "/auth/signin").await, 200);
        assert_eq!(posted(&api, "/file").await, 200);
        assert_eq!(posted(&api, "/none").await, 404);
    })
    .expect("runtime");
}

#[test]
fn a_path_has_the_methods_of_every_route_it_matches() {
    let seen = [
        "/books/7/chapters",
        "/chapters/7/read/",
        "/chapters/batch/read",
        "/api/auth/logout",
        "/chapters",
        "/chapters//read",
        "/apiary",
    ]
    .map(api_methods);
    let none: Vec<&str> = Vec::new();
    let batch = vec!["POST", "DELETE", "POST"];
    assert_eq!(seen.first(), Some(&vec!["GET"]));
    assert_eq!(seen.get(1), Some(&vec!["POST", "DELETE"]));
    assert_eq!(seen.get(2), Some(&batch));
    assert_eq!(seen.get(3), Some(&vec!["GET"]));
    assert_eq!(
        seen.get(4..),
        Some([none.clone(), none.clone(), none].as_slice())
    );
}
