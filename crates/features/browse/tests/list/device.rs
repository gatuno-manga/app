//! The offline states over real parts: a server that goes away and comes back on its port, the
//! client with its reachability, `content`, `preferences` and an in-memory store.

use std::sync::Arc;
use std::time::Duration;

use gatuno_browse::application::Screen;
use gatuno_browse::domain::{
    Failure, FilterEdit, Load, More, Notice, Opening, Options, Pick, SensitiveClass, Source, State,
};
use gatuno_content::{BookType, PublicationOperator};
use gatuno_core::ErrorCode;
use gatuno_http::Reachability;
use gatuno_testkit::wiremock::matchers::{method, path, query_param};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{FakeSecretStore, HttpMock, RefusedPort, SilentPort, recorded_with};
use serde_json::{Value, json};

use crate::common::{label_id, titles};
use crate::rig::{Kept, Rig, real, until};

/// What a book is told apart by: the title, the type, the year and the classes.
type Spec = (&'static str, &'static str, u32, &'static [&'static str]);

const BOOKS: [Spec; 3] = [
    ("Akira", "manga", 1988, &[]),
    ("Berserk", "manga", 1997, &["Gore"]),
    ("Claymore", "manhwa", 2001, &[]),
];

/// A book of the list of `gatuno-manga/api`, whose id ends in `number`.
fn book(number: usize, (title, kind, year, classes): Spec) -> Value {
    let class = |name: &&str| json!({"id": format!("sc-{name}"), "name": name, "weight": 2});
    recorded_with(
        "book",
        &json!({
            "id": format!("b0000000-0000-4000-8000-{number:012}"), "title": title,
            "description": null, "cover": null, "coverMetadata": null,
            "type": kind, "publication": year, "totalChapters": 12,
            "createdAt": "2024-05-06T07:08:09.000Z", "updatedAt": "2025-06-07T08:09:10.000Z",
            "authors": [], "tags": [],
            "sensitiveContent": classes.iter().map(class).collect::<Vec<_>>(),
        }),
    )
    .expect("recorded")
}

/// Page 1 has the three books and page 2 a fourth one, "Dororo"; the total is of the server.
async fn serve_books(api: &HttpMock) {
    let first: Vec<Value> = (1..)
        .zip(BOOKS)
        .map(|(each, spec)| book(each, spec))
        .collect();
    let second = vec![book(4, ("Dororo", "manga", 1967, &[]))];
    for (page, data) in [(1, first), (2, second)] {
        let metadata = json!({"total": 23, "page": page, "lastPage": 2});
        let body =
            recorded_with("books", &json!({"data": data, "metadata": metadata})).expect("recorded");
        let mock = Mock::given(method("GET"))
            .and(path("/books"))
            .and(query_param("page", page.to_string()));
        mock.respond_with(ResponseTemplate::new(200).set_body_json(body))
            .mount(api.server())
            .await;
    }
}

async fn serve_tags(api: &HttpMock) {
    let answer = json!([{"id": label_id(1), "name": "Action", "altNames": []}]);
    let mock = Mock::given(method("GET")).and(path("/tags"));
    mock.respond_with(ResponseTemplate::new(200).set_body_json(answer))
        .mount(api.server())
        .await;
}

/// The server on `port`.
async fn serve_on(port: RefusedPort) -> HttpMock {
    let api = HttpMock::start_on(port).await.expect("the port listens");
    serve_books(&api).await;
    serve_tags(&api).await;
    api
}

/// A device and its server, with an open list on page 1 of the server.
struct Scene {
    api: HttpMock,
    rig: Rig,
    screen: Screen,
}

async fn scene() -> Scene {
    let api = serve_on(RefusedPort::bind().expect("port")).await;
    let rig = Rig::on(&api.uri());
    let screen = rig.browse.open(Opening::default());
    until(&screen, is_ready).await;
    Scene { api, rig, screen }
}

const fn is_ready(state: &State) -> bool {
    matches!(state.load, Load::Ready(_))
}

/// The server goes away, and the client finds out.
async fn take_down(api: HttpMock, rig: &Rig) -> RefusedPort {
    let port = api.stop().await.expect("the port is free");
    let mut reach = rig.http.reachability();
    rig.http.network_changed();
    let away = async {
        while reach.current() == Reachability::Reachable {
            reach.changed().await.expect("the client is alive");
        }
    };
    let found = tokio::time::timeout(Duration::from_secs(10), away).await;
    found.expect("the client finds out");
    port
}

async fn notice(screen: &Screen, wanted: Notice) -> State {
    until(screen, |state| state.notice == Some(wanted)).await
}

fn sorted(state: &State) -> Vec<String> {
    let mut found = titles(state);
    found.sort();
    found
}

#[test]
fn a_server_that_goes_away_and_comes_back_under_an_open_list() {
    real(async {
        let Scene { api, rig, screen } = scene().await;
        let port = take_down(api, &rig).await;
        let paused = notice(&screen, Notice::PagingPaused).await;
        assert_eq!(titles(&paused), ["Akira", "Berserk", "Claymore"]);
        assert_eq!((paused.total, paused.source), (23, Some(Source::Server)));
        screen.load_more();
        assert_eq!(screen.state().load, Load::Ready(More::Available));
        screen.refresh();
        let saved = notice(&screen, Notice::EndOfSaved).await;
        assert_eq!(sorted(&saved), ["Akira", "Berserk", "Claymore"]);
        assert_eq!((saved.total, saved.source), (3, Some(Source::Cache)));
        let api = serve_on(port).await;
        // The client probes, waits for a stable server and says so; nobody calls the screen.
        rig.http.network_changed();
        let back = until(&screen, |state| state.source == Some(Source::Server)).await;
        assert_eq!((back.total, back.load), (23, Load::Ready(More::Available)));
        assert_eq!(api.request_count("/books").await, 1);
    });
}

#[test]
fn a_page_asked_for_before_the_client_knows_is_cut_and_the_list_goes_on_later() {
    real(async {
        let Scene { api, rig, screen } = scene().await;
        let port = take_down(api, &rig).await;
        notice(&screen, Notice::PagingPaused).await;
        // The port takes the connection and says nothing until the state was read, then refuses.
        let port = SilentPort::mute(port).expect("silent");
        rig.http.set_reachability(Reachability::Reachable);
        until(&screen, |state| state.notice.is_none()).await;
        screen.load_more();
        assert_eq!(screen.state().load, Load::LoadingMore);
        let port = port.release().expect("port");
        let cut = notice(&screen, Notice::PagingPaused).await;
        assert_eq!((cut.books.len(), cut.total), (3, 23));
        let cut = until(&screen, is_ready).await;
        assert_eq!(cut.load, Load::Ready(More::Available));
        let _api = serve_on(port).await;
        rig.http.set_reachability(Reachability::Reachable);
        until(&screen, |state| state.notice.is_none()).await;
        screen.load_more();
        let whole = until(&screen, |state| state.books.len() == 4).await;
        assert_eq!(whole.load, Load::Ready(More::Exhausted));
        assert_eq!((whole.total, whole.source), (23, Some(Source::Server)));
    });
}

#[test]
fn nothing_saved_loads_by_itself_when_the_server_comes() {
    real(async {
        let port = RefusedPort::bind().expect("port");
        let rig = Rig::on(&port.uri());
        let screen = rig.browse.open(Opening::default());
        let state = notice(&screen, Notice::NothingSaved).await;
        assert_eq!(state.load, Load::Failed(Failure::Offline));
        assert_eq!(state.source, None);
        let api = serve_on(port).await;
        rig.http.set_reachability(Reachability::Reachable);
        let state = until(&screen, |state| !state.books.is_empty()).await;
        assert_eq!((state.source, state.notice), (Some(Source::Server), None));
        assert_eq!(api.request_count("/books").await, 1);
    });
}

/// A server whose page 2 takes longer than a request waits, while its health endpoint answers.
#[test]
fn a_slow_page_of_a_server_that_is_there_fails_alone_and_does_not_pause_the_list() {
    real(async {
        let api = HttpMock::start().await;
        let slow = ResponseTemplate::new(200).set_delay(Duration::from_secs(5));
        let second = Mock::given(method("GET"))
            .and(path("/books"))
            .and(query_param("page", "2"));
        let late = second.respond_with(slow).up_to_n_times(1);
        late.mount(api.server()).await;
        serve_books(&api).await;
        let rig = Rig::on(&api.uri());
        let screen = rig.browse.open(Opening::default());
        until(&screen, is_ready).await;
        screen.load_more();
        // The books of page 1 are saved, so `content` has an answer from this device.
        let failed = Load::AppendFailed(Failure::Code(ErrorCode::Transient));
        let state = until(&screen, |state| state.load == failed).await;
        let kept = (state.books.len(), state.total, state.source, state.notice);
        assert_eq!(kept, (3, 23, Some(Source::Server), None));
        // Longer than the probe the timeout started and the stable period together.
        tokio::time::sleep(Duration::from_secs(4)).await;
        assert_eq!(screen.state(), state);
        assert_eq!(rig.http.reachability().current(), Reachability::Reachable);
        assert_eq!(api.request_count("/books").await, 2, "nothing repeats it");
        screen.retry();
        until(&screen, |state| state.books.len() == 4).await;
    });
}

/// A list saved on this device, on a server that drops connections until it is back.
#[test]
fn a_silent_server_shows_the_saved_books_and_the_list_reloads_once_when_it_is_back() {
    real(async {
        let api = serve_on(RefusedPort::bind().expect("port")).await;
        let kept = Kept::new();
        let start = |uri: &str| Rig::over(uri, &kept, Arc::new(FakeSecretStore::new()));
        let first = start(&api.uri());
        until(&first.browse.open(Opening::default()), is_ready).await;
        let port = SilentPort::deaf(RefusedPort::bind().expect("port")).expect("silent");
        let rig = start(&port.uri());
        let screen = rig.browse.open(Opening::default());
        let saved = notice(&screen, Notice::EndOfSaved).await;
        assert_eq!((saved.books.len(), saved.total), (3, 3));
        let back = serve_on(port.release().expect("port")).await;
        let fresh = until(&screen, |state| state.source == Some(Source::Server)).await;
        assert_eq!((fresh.total, fresh.notice), (23, None));
        assert_eq!(back.request_count("/books").await, 1);
    });
}

/// Applies `edits` in place of the filter.
fn filter(screen: &Screen, edits: &[FilterEdit]) {
    screen.open_filters();
    screen.clear_filters();
    for edit in edits {
        screen.edit_filter(edit);
    }
    screen.apply_filters();
}

/// The saved books `edits` leave.
async fn saved_with(screen: &Screen, edits: &[FilterEdit]) -> Vec<String> {
    filter(screen, edits);
    let state = until(screen, is_ready).await;
    assert_eq!(state.source, Some(Source::Cache));
    assert_eq!(state.active.is_empty(), edits.is_empty());
    sorted(&state)
}

#[test]
fn the_year_type_and_sensitive_filters_run_on_the_saved_books() {
    real(async {
        let Scene { api, rig, screen } = scene().await;
        let _port = take_down(api, &rig).await;
        let year = [
            FilterEdit::Year(Some(1997)),
            FilterEdit::Operator(PublicationOperator::AtLeast),
        ];
        let class = |class| [FilterEdit::Sensitive(class, Pick::Chosen)];
        let manhwa = [FilterEdit::Type(BookType::Manhwa, Pick::Chosen)];
        assert_eq!(saved_with(&screen, &year).await, ["Berserk", "Claymore"]);
        assert_eq!(saved_with(&screen, &manhwa).await, ["Claymore"]);
        let gore = saved_with(&screen, &class(SensitiveClass::Gore)).await;
        assert_eq!(gore, ["Berserk"]);
        let safe = saved_with(&screen, &class(SensitiveClass::Safe)).await;
        assert_eq!(safe, ["Akira", "Claymore"]);
        filter(&screen, &[FilterEdit::Year(Some(1900))]);
        let none = notice(&screen, Notice::NoMatch).await;
        assert_eq!((none.books.len(), none.total), (0, 0));
        assert_eq!(none.load, Load::Ready(More::Exhausted));
    });
}

/// The state once both option lists of the open sheet ended.
async fn options(screen: &Screen) -> (Options, Options) {
    let ended = |state: &State| {
        let sheet = state.sheet.as_ref();
        sheet.is_some_and(|sheet| {
            sheet.tags != Options::Loading && sheet.authors != Options::Loading
        })
    };
    let sheet = until(screen, ended).await.sheet.expect("open");
    (sheet.tags, sheet.authors)
}

#[test]
fn the_options_say_not_saved_or_failed_and_load_when_the_server_is_back() {
    real(async {
        let port = RefusedPort::bind().expect("port");
        let rig = Rig::on(&port.uri());
        let screen = rig.browse.open(Opening::default());
        screen.open_filters();
        let missing = Options::Failed(Failure::Offline);
        assert_eq!(options(&screen).await, (missing.clone(), missing));
        // The server has the tags and no route for the authors.
        let api = serve_on(port).await;
        rig.http.set_reachability(Reachability::Reachable);
        until(&screen, |state| {
            let sheet = state.sheet.as_ref();
            sheet.is_some_and(|sheet| sheet.tags.find(&label_id(1)).is_some())
        })
        .await;
        let (_, authors) = options(&screen).await;
        assert!(
            matches!(authors, Options::Failed(Failure::Code(_))),
            "failed, not missing: {authors:?}"
        );
        assert_eq!(api.request_count("/authors").await, 1);
    });
}

#[test]
fn saved_options_are_on_offer_offline_on_the_next_start() {
    real(async {
        let api = serve_on(RefusedPort::bind().expect("port")).await;
        let kept = Kept::new();
        let start = |uri: &str| Rig::over(uri, &kept, Arc::new(FakeSecretStore::new()));
        let screen = start(&api.uri()).browse.open(Opening::default());
        screen.open_filters();
        options(&screen).await;
        let port = RefusedPort::bind().expect("port");
        let screen = start(&port.uri()).browse.open(Opening::default());
        screen.open_filters();
        let (tags, authors) = options(&screen).await;
        assert!(tags.find(&label_id(1)).is_some());
        assert_eq!(authors, Options::Failed(Failure::Offline));
    });
}
