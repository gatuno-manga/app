//! What a card says after a row or a mark was sent (#952, #487): the device's value stays until a
//! list that was asked for after the send arrived.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

#[path = "common/api.rs"]
pub mod api;
#[path = "device/mod.rs"]
pub mod device;
use std::time::Duration;

use api::Api;
use device::{ANA, Device, Listed, chapter, run, server_reading, user_item};
use gatuno_content::{BookRepository, ListQuery};
use gatuno_core::Ask;
use gatuno_testkit::recorded_with;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use serde_json::{Value, json};

/// A list where Ana read `read` chapters of book 1, the last one being `last`.
fn item(read: u32, last: u32) -> Value {
    let reading = server_reading(read, Some((last, f64::from(last), "en")));
    user_item((1, 10), Some(&[("en", 10)]), &reading)
}

/// The chapter reached and the chapters read of book 1.
fn position(device: &Device) -> (gatuno_core::ChapterId, u32) {
    let found = device.position(1).expect("position");
    (found.chapter.expect("chapter").chapter, found.read)
}

/// Ana's device with a list of before: one chapter read. Then she reads chapter 2.
async fn read_on() -> Device {
    let device = Device::of(ANA).await;
    device.lists(&[item(1, 1)]).await;
    let listed = [Listed::new(1, 1.0, "en").read(), Listed::new(2, 2.0, "en")];
    device.chapters(1, &listed).await;
    device.save(1, 2);
    device.mark(1, 2);
    assert_eq!(position(&device), (chapter(2), 2));
    device
}

async fn kept_until_a_later_list() {
    let device = read_on().await;
    let _api = Api::on(device.server()).await;
    let mut changes = device.progress.changes();
    device.syncs().await;
    changes.changed().await.expect("woken");
    assert_eq!(position(&device), (chapter(2), 2));
    // A list asked for after the send says what the server has, whatever that is.
    device.lists(&[item(1, 1)]).await;
    assert_eq!(position(&device), (chapter(1), 1));
}

/// `GET /books` answers the list of before, after `delay`.
async fn answers_late(device: &Device, delay: Duration) {
    let server = device.server().server();
    let alive = Mock::given(method("GET")).and(path("/health/liveness"));
    let answer = ResponseTemplate::new(200);
    alive.respond_with(answer).mount(server).await;
    let metadata = json!({"total": 1, "page": 1, "lastPage": 1});
    let changes = json!({"data": [item(1, 1)], "metadata": metadata});
    let page = recorded_with("books", &changes).expect("recorded");
    let late = ResponseTemplate::new(200).set_body_json(page);
    let mock = Mock::given(method("GET")).and(path("/books"));
    mock.respond_with(late.set_delay(delay)).mount(server).await;
}

/// A list that was on its way when the row was sent may not have it.
async fn a_list_asked_before_the_send_releases_nothing() {
    let device = read_on().await;
    let _api = Api::on(device.server()).await;
    answers_late(&device, Duration::from_millis(500)).await;
    let books = device.repository();
    let query = ListQuery::default();
    let send = async {
        gatuno_testkit::time::sleep(Duration::from_millis(100)).await;
        device.syncs().await;
    };
    let (listed, ()) = tokio::join!(books.list(&query, Ask::Saved), send);
    listed.expect("list");
    assert_eq!(position(&device), (chapter(2), 2));
}

#[test]
fn what_was_sent_stays_until_a_list_asked_for_after_it() {
    run(kept_until_a_later_list());
}

#[test]
fn a_list_that_was_on_its_way_changes_nothing() {
    run(a_list_asked_before_the_send_releases_nothing());
}
