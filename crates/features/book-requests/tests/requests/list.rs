//! The list: its pages, its cache and what it says of them.

use std::time::Duration;

use gatuno_book_requests::ListScreen;
use gatuno_book_requests::domain::{
    BookRequest, Failure, ListState, Load, Moment, More, PAGE_SIZE, RequestId, Source, Status,
};
use gatuno_core::ErrorCode;
use gatuno_testkit::wiremock::{Request, ResponseTemplate};
use gatuno_testkit::{HttpMock, RefusedPort, SilentPort};
use serde_json::{Value, json};

use crate::common::{
    ANA, ANA_TOKEN, App, BRUNO, LIMIT, MINE, after, answered, closed_port, created, entries, entry,
    eventually, fill, held, listed, page_of, run, serve_create, serve_list, serve_list_once,
    settled, store, titles, until, uuid,
};

/// A server that pages for real: `total` requests, `PAGE_SIZE` at a time.
fn paged(total: usize) -> impl Fn(&Request) -> ResponseTemplate + Send + Sync {
    move |request| {
        let first = page_of(request).saturating_sub(1).saturating_mul(PAGE_SIZE);
        let end = total.min(first.saturating_add(PAGE_SIZE));
        listed(&entries(first..end))
    }
}

/// A refused request, whose owner is written in capitals, and one of a status from the future.
fn odd_entries() -> [Value; 2] {
    let mut refused = entry(&ANA.to_uppercase(), 1);
    refused["status"] = json!("REJECTED");
    refused["reason"] = json!("I want it");
    refused["rejectionMessage"] = json!("No source");
    let mut odd = entry(ANA, 2);
    odd["status"] = json!("ARCHIVED");
    [refused, odd]
}

#[test]
fn a_request_of_the_api_is_read_whole() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, listed(&odd_entries())).await;
        let state = settled(&App::on(&api).requests.open_list()).await;
        let wanted = BookRequest {
            request_id: RequestId::new(&uuid(1)).expect("id"),
            title: "Book 1".to_owned(),
            url: "https://books.example/1".to_owned(),
            reason: Some("I want it".to_owned()),
            status: Status::Rejected,
            rejection_message: Some("No source".to_owned()),
            created_at: Some(Moment::from_millis(1_767_225_599_999)),
        };
        assert_eq!(state.requests[0], wanted);
        assert_eq!(state.requests[1].status, Status::Unknown);
    });
}

#[test]
fn a_list_opens_loading_and_asks_for_the_first_20_as_the_user() {
    run(async {
        let api = HttpMock::start().await;
        let (answer, hold) = held(listed(&entries(0..2)));
        serve_list(&api, answer).await;
        let list = App::on(&api).requests.open_list();
        assert_eq!(list.state(), ListState::loading());
        hold.release();
        let state = settled(&list).await;
        assert_eq!(state.source, Some(Source::Server));
        assert_eq!(state.load, Load::Ready(More::Exhausted));
        let asked = api.requests_to(MINE).await;
        assert_eq!(asked[0].url.query(), Some("page=1&limit=20"));
        assert!(asked[0].headers.contains_key("authorization"));
    });
}

/// The api of today reads neither `page` nor `limit`: every request answers the whole list.
#[test]
fn a_server_that_answers_the_whole_list_each_time_never_repeats_a_request() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, listed(&entries(0..PAGE_SIZE))).await;
        let list = App::on(&api).requests.open_list();
        assert_eq!(settled(&list).await.load, Load::Ready(More::Available));
        let state = after(&list, ListScreen::load_more).await;
        assert_eq!(state.requests.len(), PAGE_SIZE);
        assert_eq!(state.load, Load::Ready(More::Exhausted));
        list.load_more();
        list.load_more();
        after(&list, ListScreen::refresh).await;
        assert_eq!(api.request_count(MINE).await, 3);
    });
}

#[test]
fn an_answer_longer_than_a_page_is_the_whole_list_in_its_own_order() {
    run(async {
        let api = HttpMock::start().await;
        serve_list_once(&api, listed(&entries(1..=PAGE_SIZE))).await;
        // Another device created request 0 before the second page was asked for.
        serve_list(&api, listed(&entries(0..=PAGE_SIZE))).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        settled(&list).await;
        let state = after(&list, ListScreen::load_more).await;
        assert_eq!(state.requests.len(), PAGE_SIZE + 1);
        assert_eq!(titles(&state)[0], "Book 0");
        assert_eq!(state.load, Load::Ready(More::Exhausted));
        let saved = settled(&app.offline(Some(ANA_TOKEN)).requests.open_list()).await;
        assert_eq!(titles(&saved), titles(&state));
    });
}

#[test]
fn load_more_appends_until_a_page_is_not_full() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, paged(45)).await;
        let list = App::on(&api).requests.open_list();
        settled(&list).await;
        let second = after(&list, ListScreen::load_more).await;
        assert_eq!(second.requests.len(), 40);
        assert_eq!(second.load, Load::Ready(More::Available));
        let third = after(&list, ListScreen::load_more).await;
        assert_eq!(third.requests.len(), 45);
        assert_eq!(titles(&third)[44], "Book 44");
        assert_eq!(third.load, Load::Ready(More::Exhausted));
    });
}

#[test]
fn a_last_page_that_is_full_is_followed_by_an_empty_one() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, paged(40)).await;
        let list = App::on(&api).requests.open_list();
        settled(&list).await;
        let second = after(&list, ListScreen::load_more).await;
        assert_eq!(second.load, Load::Ready(More::Available));
        let third = after(&list, ListScreen::load_more).await;
        assert_eq!(third.requests, second.requests);
        assert_eq!(third.requests.len(), 40);
        assert_eq!(third.load, Load::Ready(More::Exhausted));
    });
}

#[test]
fn load_more_calls_that_come_together_ask_for_one_page() {
    run(async {
        let api = HttpMock::start().await;
        let (answer, hold) = held(listed(&entries(20..25)));
        serve_list_once(&api, listed(&entries(0..20))).await;
        serve_list_once(&api, answer).await;
        let list = App::on(&api).requests.open_list();
        settled(&list).await;
        list.load_more();
        list.load_more();
        hold.arrived().await;
        list.load_more();
        hold.release();
        let state = until(list.watch(), |state| state.requests.len() == 25).await;
        assert_eq!(state.load, Load::Ready(More::Exhausted));
        assert_eq!(api.request_count(MINE).await, 2);
    });
}

#[test]
fn a_failed_page_keeps_the_list_and_retry_asks_for_that_page() {
    run(async {
        let api = HttpMock::start().await;
        serve_list_once(&api, listed(&entries(0..20))).await;
        serve_list_once(&api, ResponseTemplate::new(500)).await;
        serve_list(&api, paged(21)).await;
        let list = App::on(&api).requests.open_list();
        settled(&list).await;
        let failed = after(&list, ListScreen::load_more).await;
        let why = Failure::Code(ErrorCode::ServerError);
        assert_eq!(failed.load, Load::MoreFailed(why));
        assert_eq!(failed.requests.len(), 20);
        let state = after(&list, ListScreen::retry).await;
        assert_eq!(state.requests.len(), 21);
        let asked = api.requests_to(MINE).await;
        assert_eq!(asked.iter().map(page_of).collect::<Vec<_>>(), [1, 2, 2]);
    });
}

#[test]
fn a_refresh_starts_again_from_page_1() {
    run(async {
        let api = HttpMock::start().await;
        serve_list_once(&api, listed(&entries(0..3))).await;
        serve_list(&api, listed(&entries(7..9))).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        settled(&list).await;
        let state = after(&list, ListScreen::refresh).await;
        assert_eq!(titles(&state), ["Book 7", "Book 8"]);
        let saved = settled(&app.offline(Some(ANA_TOKEN)).requests.open_list()).await;
        assert_eq!(titles(&saved), ["Book 7", "Book 8"]);
    });
}

#[test]
fn a_failure_of_the_server_is_not_answered_with_saved_requests() {
    run(async {
        let api = HttpMock::start().await;
        serve_list_once(&api, listed(&entries(0..3))).await;
        serve_list_once(&api, ResponseTemplate::new(503)).await;
        serve_list_once(&api, ResponseTemplate::new(403)).await;
        serve_list_once(&api, ResponseTemplate::new(200).set_body_string("<html>")).await;
        let app = App::on(&api);
        settled(&app.requests.open_list()).await;
        let list = app.requests.open_list();
        let state = settled(&list).await;
        let why = Failure::Code(ErrorCode::ServerError);
        assert_eq!((state.load, state.source), (Load::Failed(why), None));
        let refused = after(&list, ListScreen::retry).await;
        assert_eq!(refused.load, Load::Failed(Failure::Forbidden));
        let malformed = after(&list, ListScreen::retry).await;
        assert_eq!(malformed.load, Load::Failed(why));
    });
}

#[test]
fn a_list_with_a_request_of_someone_else_is_refused() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, listed(&[entry(ANA, 1), entry(BRUNO, 2)])).await;
        let app = App::on(&api);
        let state = settled(&app.requests.open_list()).await;
        assert_eq!(
            state.load,
            Load::Failed(Failure::Code(ErrorCode::ServerError))
        );
        assert!(app.owners().is_empty());
    });
}

#[test]
fn offline_the_list_holds_every_saved_request_and_says_it_is_not_the_server() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, paged(25)).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        settled(&list).await;
        let online = after(&list, ListScreen::load_more).await;
        let list = app.offline(Some(ANA_TOKEN)).requests.open_list();
        let saved = settled(&list).await;
        assert_eq!(saved.requests, online.requests);
        assert_eq!(saved.source, Some(Source::Saved));
        assert_eq!(saved.load, Load::Ready(More::Unknown));
    });
}

/// A full page saved is not a page of the server: it neither ends the list nor goes on.
#[test]
fn a_saved_page_that_is_exactly_full_or_short_says_nothing_of_the_rest() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, paged(20)).await;
        let app = App::on(&api);
        settled(&app.requests.open_list()).await;
        let list = app.offline(Some(ANA_TOKEN)).requests.open_list();
        assert_eq!(settled(&list).await.load, Load::Ready(More::Unknown));
        // Load more does nothing here, and Retry asks the server again.
        list.load_more();
        let again = after(&list, ListScreen::retry).await;
        assert_eq!(again.load, Load::Ready(More::Unknown));
        assert_eq!(again.requests.len(), 20);
    });
}

#[test]
fn offline_with_nothing_saved_is_its_own_state() {
    run(async {
        let app = App::start(&closed_port(), &store(), Some(ANA_TOKEN));
        let state = settled(&app.requests.open_list()).await;
        assert_eq!(state.load, Load::Failed(Failure::Offline));
        assert_eq!((state.requests.len(), state.source), (0, None));
    });
}

/// The next run of the app over what `app` saved, on a port that drops connections.
fn restarted_away(app: &App) -> (App, SilentPort) {
    let port = SilentPort::deaf(RefusedPort::bind().expect("port")).expect("silent");
    let away = App::start(&port.uri(), &app.database, Some(ANA_TOKEN));
    (away, port)
}

#[test]
fn a_server_that_says_nothing_is_offline_and_the_list_loads_once_when_it_is_back() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, listed(&entries(0..2))).await;
        let app = App::on(&api);
        settled(&app.requests.open_list()).await;
        let (away, port) = restarted_away(&app);
        let list = away.requests.open_list();
        let saved = settled(&list).await;
        assert_eq!(saved.source, Some(Source::Saved));
        assert_eq!(saved.requests.len(), 2);
        let back = HttpMock::start_on(port.release().expect("port")).await;
        let back = back.expect("server");
        serve_list(&back, listed(&entries(0..3))).await;
        // Nobody calls the list: the client finds the server and says so.
        let fresh = until(list.watch(), |state| state.source == Some(Source::Server)).await;
        assert_eq!(fresh.requests.len(), 3);
        assert_eq!(back.request_count("/book-requests/me").await, 1);
    });
}

#[test]
fn nothing_saved_and_a_server_that_says_nothing_is_offline() {
    run(async {
        let port = SilentPort::mute(RefusedPort::bind().expect("port")).expect("silent");
        let app = App::start(&port.uri(), &store(), Some(ANA_TOKEN));
        let state = settled(&app.requests.open_list()).await;
        assert_eq!(state.load, Load::Failed(Failure::Offline));
    });
}

#[test]
fn a_late_subscriber_gets_the_current_state() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, listed(&entries(0..2))).await;
        let list = App::on(&api).requests.open_list();
        let state = settled(&list).await;
        assert_eq!(*list.watch().borrow(), state);
    });
}

#[test]
fn a_closed_list_drops_its_request_and_takes_no_command() {
    run(async {
        let api = HttpMock::start().await;
        let (answer, hold) = held(listed(&entries(0..2)));
        serve_list(&api, answer).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        hold.arrived().await;
        let mut watch = list.watch();
        list.close();
        hold.release();
        let ended = tokio::time::timeout(LIMIT, watch.changed()).await;
        assert!(ended.expect("the task ends").is_err());
        list.refresh();
        list.retry();
        assert_eq!(list.state(), ListState::loading());
        assert_eq!(api.request_count(MINE).await, 1);
        assert!(app.owners().is_empty());
    });
}

/// The answer was on its way when the request was created: it does not hold it, and it must
/// take it neither from the list nor from the cache.
#[test]
fn a_page_asked_for_before_a_creation_does_not_lose_the_created_request() {
    run(async {
        let api = HttpMock::start().await;
        // Delayed and not held: the mock server answers nothing else while an answer is held. The
        // creation ends first, or the wait for `early` below fails.
        let late = listed(&entries(0..2)).set_delay(Duration::from_secs(2));
        serve_list(&api, late).await;
        serve_create(&api, created()).await;
        let app = App::on(&api);
        let list = app.requests.open_list();
        eventually(async || api.request_count(MINE).await > 0).await;
        let form = app.requests.open_form();
        fill(&form);
        form.submit();
        answered(&form).await;
        let early = until(list.watch(), |state| !state.requests.is_empty()).await;
        assert_eq!(titles(&early), ["Akira"]);
        assert_eq!((early.source, early.load), (None, Load::Refreshing));
        let state = settled(&list).await;
        assert_eq!(titles(&state), ["Akira", "Book 0", "Book 1"]);
        let saved = settled(&app.offline(Some(ANA_TOKEN)).requests.open_list()).await;
        assert_eq!(titles(&saved), ["Akira", "Book 0", "Book 1"]);
    });
}

/// The titles, the source and the load of a list.
type Seen = (Vec<String>, Option<Source>, Load);

fn seen(state: &ListState) -> Seen {
    let titles = titles(state).into_iter().map(str::to_owned).collect();
    (titles, state.source, state.load)
}

const TOO_MANY: Load = Load::Failed(Failure::Code(ErrorCode::TooManyRequests));

/// `REQ-G2` with a throttled server (#973).
#[test]
fn a_throttled_list_shows_the_saved_requests_and_says_why_without_asking_again() {
    run(async {
        let api = HttpMock::start().await;
        serve_list(&api, listed(&entries(0..2))).await;
        let app = App::on(&api);
        let first = settled(&app.requests.open_list()).await;
        api.reset().await.expect("reset");
        serve_list(&api, ResponseTemplate::new(429)).await;
        let list = app.requests.open_list();
        let limited = settled(&list).await;
        let wanted = (seen(&first).0, Some(Source::Saved), TOO_MANY);
        assert_eq!(seen(&limited), wanted);
        // One quick repeat, and nothing asks again by itself.
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(api.requests_to(MINE).await.len(), 2);
        // A refresh keeps what is shown and says why. It has the whole patience of the client.
        api.reset().await.expect("reset");
        let refusal = ResponseTemplate::new(429).insert_header("Retry-After", "60");
        serve_list(&api, refusal).await;
        let refreshed = after(&list, ListScreen::refresh).await;
        assert_eq!(seen(&refreshed), wanted);
    });
}

#[test]
fn a_throttled_list_with_nothing_saved_is_the_error() {
    run(async {
        let api = HttpMock::start().await;
        let refusal = ResponseTemplate::new(429).insert_header("Retry-After", "60");
        serve_list(&api, refusal).await;
        let state = settled(&App::on(&api).requests.open_list()).await;
        assert_eq!(seen(&state), (Vec::new(), None, TOO_MANY));
    });
}
