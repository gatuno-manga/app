//! A server that is gone without a word (#829), over real sockets: a port that drops connections,
//! as a home server seen from a mobile network, and one that opens them and never answers. The
//! health probe of the client meets the same silence.

#![cfg(test)]

pub mod common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use gatuno_content::{
    ChapterQuery, Content, ContentError, ListQuery, Loaded, Origin, SensitiveContent, Wiring,
};
use gatuno_core::{Ask, ChapterId, ErrorCode};
use gatuno_http::{Http, Reachability};
use gatuno_store::Database;
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{
    HttpMock, RefusedPort, SilentPort, TestkitError, block_on, recorded_first, recorded_with,
};
use serde_json::{Value, json};

use common::{
    AKIRA, book_id, details_json, fixture, get, parts, received, serve, server, server_with_books,
    settings, store, taken,
};

type Silence = fn(RefusedPort) -> Result<SilentPort, TestkitError>;
type Read = Result<Origin, ContentError>;

const SILENCES: [Silence; 2] = [SilentPort::deaf, SilentPort::mute];
const CHAPTER: &str = "c0000000-0000-4000-8000-000000000003";
/// One timeout of a request.
const ONE: Duration = Duration::from_secs(3);
/// What a busy machine adds.
const SLACK: Duration = Duration::from_millis(1500);

/// A start of the app on `server` over `database`, with its client.
fn start(server: &str, database: &Arc<Database>) -> (Content, Arc<Http>) {
    let (session, http) = parts(server);
    let content = Content::build(Wiring {
        database: Arc::clone(database),
        session,
        http: Arc::clone(&http),
        settings: settings(SensitiveContent::Shown),
    });
    (content, http)
}

fn silent(silence: Silence) -> SilentPort {
    silence(RefusedPort::bind().expect("port")).expect("silent")
}

fn origin<T>(read: Result<Loaded<T>, ContentError>) -> Read {
    read.map(|loaded| loaded.origin)
}

/// Every kind of read, one after the other.
async fn read_all(content: &Content) -> Vec<Read> {
    let chapter = ChapterId::new(CHAPTER).expect("id");
    vec![
        origin(content.books(&ListQuery::default()).await),
        origin(content.book_details(&book_id(AKIRA)).await),
        origin(content.chapters(&ChapterQuery::new(book_id(AKIRA))).await),
        origin(content.chapter_manifest(&chapter).await),
        origin(content.tags().await),
        origin(content.authors().await),
    ]
}

fn chapter_json() -> Value {
    recorded_with(
        "chapter-text",
        &json!({"id": CHAPTER, "bookId": AKIRA, "title": "Chapter 3", "index": "3.00000",
           "languageCode": "pt-BR", "contentType": "text", "content": "Hello",
           "contentFormat": "markdown", "scrapingStatus": "ready"}),
    )
    .expect("recorded")
}

fn list_json() -> Value {
    let item = json!({"id": CHAPTER, "title": "Chapter 3", "index": 3, "contentType": "text"});
    let item = recorded_first("chapters", &item).expect("recorded");
    recorded_with(
        "chapters",
        &json!({"data": [item], "nextCursor": null, "hasNextPage": false,
                      "availableLanguages": ["pt-BR"]}),
    )
    .expect("recorded")
}

/// A device that has read each of them once.
async fn seen() -> Arc<Database> {
    let api = server_with_books().await;
    let akira = fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    let list = list_json();
    let names = json!([{"id": "1", "name": "Action"}]);
    let answers = [
        (format!("/books/{AKIRA}"), details_json(&akira)),
        (format!("/books/{AKIRA}/chapters"), list),
        (
            format!("/chapters/{CHAPTER}"),
            details_json(&chapter_json()),
        ),
        ("/tags".to_owned(), names.clone()),
        ("/authors".to_owned(), names),
    ];
    for (route, body) in &answers {
        serve(&api, get(route), taken(body)).await;
    }
    let database = store();
    let reads = read_all(&start(&api.uri(), &database).0).await;
    assert_eq!(reads, vec![Ok(Origin::Server); 6]);
    database
}

/// Waits until the client knows the server is away.
async fn known_away(http: &Http) {
    let mut reach = http.reachability();
    while reach.current() == Reachability::Reachable {
        reach.changed().await.expect("the client is alive");
    }
}

#[test]
fn everything_saved_shows_after_one_timeout_and_then_at_once() {
    for silence in SILENCES {
        block_on(everything_saved(silence)).expect("runtime");
    }
}

async fn everything_saved(silence: Silence) {
    let database = seen().await;
    let port = silent(silence);
    let (content, http) = start(&port.uri(), &database);
    let took = saved_list(&content).await;
    assert!((ONE..ONE.saturating_add(SLACK)).contains(&took), "{took:?}");
    // The probe of the start began with the first read and ends about when it does: either can be
    // first. Once it has ended nothing waits.
    known_away(&http).await;
    let began = Instant::now();
    assert_eq!(read_all(&content).await, vec![Ok(Origin::Cache); 6]);
    assert!(began.elapsed() < SLACK, "at once: {:?}", began.elapsed());
}

/// How long the list takes to come from this device.
async fn saved_list(content: &Content) -> Duration {
    let began = Instant::now();
    let read = content.books(&ListQuery::default()).await;
    assert_eq!(origin(read), Ok(Origin::Cache));
    began.elapsed()
}

#[test]
fn nothing_saved_is_the_offline_error_and_takes_two_timeouts_at_most() {
    for silence in SILENCES {
        block_on(nothing_saved(silence)).expect("runtime");
    }
}

async fn nothing_saved(silence: Silence) {
    let port = silent(silence);
    let (content, _http) = start(&port.uri(), &store());
    let began = Instant::now();
    let read = content.books(&ListQuery::default()).await;
    assert_eq!(origin(read), Err(ContentError::Offline));
    let took = began.elapsed();
    let most = ONE.saturating_mul(2).saturating_add(SLACK);
    assert!(took < most, "{took:?}");
}

#[test]
fn a_refresh_still_asks_a_server_known_to_be_away() {
    block_on(async {
        let database = seen().await;
        let port = silent(SilentPort::deaf);
        let (content, http) = start(&port.uri(), &database);
        known_away(&http).await;
        let query = ListQuery::default();
        let began = Instant::now();
        assert_eq!(origin(content.books(&query).await), Ok(Origin::Cache));
        assert!(began.elapsed() < SLACK, "at once: {:?}", began.elapsed());
        let asked = content.books_asking(&query, Ask::Server).await;
        assert_eq!(origin(asked), Ok(Origin::Cache));
        assert!(began.elapsed() >= ONE, "it asked");
        // The server is back, and the client does not know it yet.
        let port = port.release().expect("the port");
        let api = HttpMock::start_on(port).await.expect("server");
        let none = recorded_with(
            "books",
            &json!({"data": [], "metadata": {"total": 0, "page": 1, "lastPage": 0}}),
        )
        .expect("recorded");
        serve(&api, get("/books"), taken(&none)).await;
        let asked = content.books_asking(&query, Ask::Server).await;
        assert_eq!(origin(asked), Ok(Origin::Server));
    })
    .expect("runtime");
}

/// A server whose health endpoint answers and whose list takes longer than a request waits.
async fn slow() -> HttpMock {
    let api = server().await;
    let answer = ResponseTemplate::new(200).set_delay(Duration::from_secs(5));
    serve(&api, get("/books"), answer).await;
    api
}

#[test]
fn one_slow_route_of_a_server_that_is_there_is_no_outage() {
    block_on(async {
        let (api, database) = (slow().await, seen().await);
        let (saved, http) = start(&api.uri(), &database);
        let (empty, _other) = start(&api.uri(), &store());
        let query = ListQuery::default();
        let (saved, empty) = tokio::join!(saved.books(&query), empty.books(&query));
        assert_eq!(origin(saved), Ok(Origin::Cache));
        let timed_out = ContentError::Failed(ErrorCode::Transient);
        assert_eq!(origin(empty), Err(timed_out), "not offline");
        assert_eq!(http.reachability().current(), Reachability::Reachable);
        assert_eq!(received(&api).await, 2, "each asked once");
    })
    .expect("runtime");
}

/// What the list says when the server answers `status` and there are saved books.
async fn refused_with(status: u16) -> Read {
    let database = seen().await;
    let api = server().await;
    serve(&api, get("/books"), ResponseTemplate::new(status)).await;
    let (content, _http) = start(&api.uri(), &database);
    origin(content.books(&ListQuery::default()).await)
}

#[test]
fn an_error_of_the_server_is_not_hidden_by_saved_data() {
    let codes = [
        (404, ErrorCode::NotFound),
        (500, ErrorCode::ServerError),
        (503, ErrorCode::ServerError),
    ];
    for (status, code) in codes {
        let read = block_on(refused_with(status)).expect("runtime");
        assert_eq!(read, Err(ContentError::Failed(code)));
    }
}
