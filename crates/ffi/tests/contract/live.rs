//! The live messages: the broker takes the token of the session, grants the topics of the user and
//! brings what the api publishes: `{"pattern": <topic>, "data": {"event", "payload"}}`.

use std::sync::Arc;
use std::time::Duration;

use gatuno_authentication::domain::SignInOutcome;
use gatuno_realtime::{Broker, Config, ConnectOutcome, Realtime, Security, Subscription};
use serde_json::{Value, json};

use crate::app::{App, BOOK, address, chapter, given, run, signed_in};

const WAIT: Duration = Duration::from_secs(20);

fn decode(payload: &[u8]) -> Option<Value> {
    serde_json::from_slice(payload).ok()
}

async fn next(messages: &mut Subscription<Value>) -> Value {
    let message = tokio::time::timeout(WAIT, messages.next()).await;
    message.expect("in time").expect("the stream is open")
}

/// The broker of the run, as `GET /interactions/mqtt-topics` names it, which no crate asks yet.
async fn advertised(app: &App) -> (Broker, Value) {
    let answer = app.http.get("/interactions/mqtt-topics").send().await;
    let answer: Value = serde_json::from_slice(answer.expect("topics").body()).expect("json");
    let port = answer["data"]["broker"]["port"].as_u64().expect("port");
    assert_eq!(port.to_string(), given("CONTRACT_BROKER"));
    let broker = Broker::Advertised {
        port: u16::try_from(port).expect("a port"),
        security: Security::Plain,
    };
    (broker, answer["data"]["topics"].clone())
}

/// Of a chapter no other test saves a position in: a second one without the time of the first is
/// a conflict.
async fn save_a_position(app: &App) {
    let place = json!({"chapterId": chapter(2).as_str(), "bookId": BOOK, "pageIndex": 0,
        "totalPages": 2, "completed": false});
    let request = app.http.post("/users/me/reading-progress");
    let request = request.header("content-type", "application/json");
    request.body(place.to_string()).send().await.expect("saved");
}

/// Asks for a book as the user and refuses it as the admin, which the user is told.
/// Gives the id of the request.
async fn refuse_a_request(app: &App) -> String {
    let wish = json!({"title": "Live", "url": "https://books.example.com/live"});
    let request = app.http.post("/book-requests").body(wish.to_string());
    let request = request.header("content-type", "application/json");
    let made: Value =
        serde_json::from_slice(request.send().await.expect("created").body()).expect("json");
    let admin = App::on("contract-admin");
    let (email, password) = (given("CONTRACT_ADMIN"), given("CONTRACT_SECRET"));
    assert_eq!(
        admin.sign_in((&email, &password)).await,
        SignInOutcome::SignedIn
    );
    let asked = made["id"].as_str().expect("id").to_owned();
    let route = format!("/admin/book-requests/{asked}/reject");
    let reject = admin
        .http
        .patch(&route)
        .header("content-type", "application/json");
    let reject = reject.body(json!({"message": "Not now"}).to_string());
    reject.send().await.expect("rejected");
    asked
}

/// A connection of the user, with a token that is fresh enough to last for the connect.
async fn connected(app: &App, broker: Broker) -> Realtime {
    app.session.refresh().await.expect("refreshed");
    let config = Config::new(Arc::clone(&app.session), Some(address()), "contract-reader");
    let realtime = Realtime::build(config).expect("realtime");
    let outcome = realtime.connect_once(broker).await;
    assert!(matches!(outcome, ConnectOutcome::Connected), "{outcome:?}");
    realtime
}

#[test]
#[ignore = "needs the api of `just contract-test`"]
fn the_user_is_told_of_a_saved_position_and_of_a_refused_request() {
    run(async {
        let app = signed_in().await;
        let (broker, topics) = advertised(app).await;
        let realtime = connected(app, broker).await;
        let topic = |index: usize| topics[index].as_str().expect("topic");
        let notices = realtime.subscribe(topic(0), decode).await;
        let mut notices = notices.expect("notifications");
        let positions = realtime.subscribe(topic(1), decode).await;
        let mut positions = positions.expect("reading progress");
        save_a_position(app).await;
        let position = next(&mut positions).await;
        assert!(
            position.to_string().contains(chapter(2).as_str()),
            "{position}"
        );
        let refused = refuse_a_request(app).await;
        let notice = next(&mut notices).await;
        // Up to v2.7.0 the names in `args` are all "[object Object]", so the request is the proof.
        assert_eq!(notice["data"]["event"], "book-request.rejected", "{notice}");
        let about = &notice["data"]["payload"]["data"]["requestId"];
        assert_eq!(about.as_str(), Some(refused.as_str()), "{notice}");
    });
}
