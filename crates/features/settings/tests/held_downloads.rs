//! A rule relaxed on the page lets held downloads go, end to end: the real `downloads`,
//! `preferences`, `device`, `content` and `http`, over a mock server. The page calls nothing of
//! `downloads` (`SET-C8`, `DOWN-C13`).

#![cfg(test)]
#![expect(
    clippy::too_many_lines,
    reason = "the wiring of the parts is one list, as in the start of the app"
)]

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use gatuno_content::{Content, StoredCovers, Wiring as ContentWiring};
use gatuno_core::{BookId, ChapterId, ServerAddress};
use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_downloads::{
    Downloads, Drained, Engine, Queued, Request, Selection, State, TransferWiring, Waiting, Watch,
    Wiring as DownloadsWiring, Work,
};
use gatuno_http::{Config, Http};
use gatuno_images::{Directories, Images};
use gatuno_preferences::{BookType, DownloadNetwork, Settings as Preferences};
use gatuno_session::{Session, TestAuth};
use gatuno_settings::application::{Desk, DownloadRulesScreen};
use gatuno_store::Migrations;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{
    FakeBiometricPrompt, FakeSecretStore, HttpMock, block_on, in_memory_store, recorded_first,
    recorded_with,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::runtime::Handle;

const BOOK: &str = "123e4567-e89b-12d3-a456-426614174001";
const CHAPTER: &str = "c0000000-0000-4000-8000-000000000001";
const HELD: State = State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork));

async fn serve(api: &HttpMock, route: &str, body: Value) {
    let answer = ResponseTemplate::new(200).set_body_json(body);
    let given = Mock::given(method("GET")).and(path(route));
    given.respond_with(answer).mount(api.server()).await;
}

/// A server with one manga of one text chapter.
async fn server() -> HttpMock {
    let api = HttpMock::start().await;
    let book = recorded_with(
        "book",
        &json!({"id": BOOK, "title": "Akira", "description": null, "cover": null,
        "coverMetadata": null, "type": "manga", "publication": 1988, "totalChapters": 1,
        "createdAt": "2024-05-06T07:08:09.000Z", "updatedAt": "2025-06-07T08:09:10.000Z",
        "authors": [], "tags": [], "sensitiveContent": []}),
    )
    .expect("recorded");
    serve(&api, &format!("/books/{BOOK}"), book).await;
    let listed = recorded_first(
        "chapters",
        &json!({"id": CHAPTER, "title": "Chapter 1", "index": 1, "languageCode": "pt-BR",
        "contentType": "text", "scrapingStatus": "ready"}),
    )
    .expect("recorded");
    let list = recorded_with(
        "chapters",
        &json!({"data": [listed], "nextCursor": null, "hasNextPage": false,
        "availableLanguages": ["pt-BR"]}),
    )
    .expect("recorded");
    serve(&api, &format!("/books/{BOOK}/chapters"), list).await;
    let manifest = recorded_with(
        "chapter-text",
        &json!({"id": CHAPTER, "bookId": BOOK, "title": "Chapter 1",
        "index": "1.00000", "languageCode": "pt-BR", "contentType": "text", "content": "# Hi",
        "contentFormat": "markdown", "scrapingStatus": "ready"}),
    )
    .expect("recorded");
    serve(&api, &format!("/chapters/{CHAPTER}"), manifest).await;
    api
}

/// A device on mobile data.
fn on_mobile_data() -> Arc<Device> {
    let start = StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::Metered,
        can_authenticate: CanAuthenticate::Nothing,
    };
    let prompt = Arc::new(FakeBiometricPrompt::default());
    Arc::new(Device::with_port(prompt, start))
}

struct Parts {
    preferences: Arc<Preferences>,
    content: Arc<Content>,
    downloads: Arc<Downloads>,
    engine: Engine,
}

/// A guest's app over the server at `uri`, with its files under `root`.
fn parts(uri: &str, root: &Path) -> Parts {
    let sets = [Content::set(), Downloads::set(), Images::set()];
    let database = Arc::new(in_memory_store(&sets).expect("store"));
    let address = ServerAddress::new(uri).expect("address");
    let secrets = Arc::new(FakeSecretStore::new());
    let origin = address.origin().clone();
    let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    let http = Arc::new(Http::build(config).expect("client"));
    let file = root.join("settings.json");
    let preferences = gatuno_preferences::open(file, Arc::new(FakeSecretStore::new()));
    let preferences = Arc::new(preferences);
    let content = Arc::new(Content::build(ContentWiring {
        database: Arc::clone(&database),
        session: Arc::clone(&session),
        http: Arc::clone(&http),
        settings: Arc::clone(&preferences),
    }));
    let directories = Directories {
        covers: root.join("covers"),
        pages: root.join("pages"),
    };
    let images = Images::build(directories, Arc::clone(&database), Arc::clone(&http));
    let directory = root.join("downloads");
    let downloads = Arc::new(Downloads::build(DownloadsWiring {
        database: Arc::clone(&database),
        content: Arc::clone(&content),
        covers: Arc::new(StoredCovers::new(database, Arc::new(images))),
        directory: directory.clone(),
        session: Arc::clone(&session),
    }));
    let transfer = TransferWiring {
        content: Arc::clone(&content),
        http,
        session,
        directory,
        settings: Arc::clone(&preferences),
        device: on_mobile_data(),
    };
    let engine = Engine::build(Arc::clone(&downloads), transfer);
    Parts {
        preferences,
        content,
        downloads,
        engine,
    }
}

async fn becomes(mut work: Watch<Work>, expected: Work) {
    while work.current() != expected {
        work.changed().await.expect("the queue");
    }
}

/// Waits until the queue says `expected`.
async fn asks_for(downloads: &Downloads, expected: Work) {
    let asking = becomes(downloads.watch_work(), expected);
    let ended = tokio::time::timeout(Duration::from_secs(10), asking).await;
    ended.expect("the queue asks for it");
}

/// Queues the book on mobile data and runs the queue once, which leaves its chapter held.
async fn hold(parts: &Parts) {
    let book = BookId::new(BOOK).expect("id");
    parts.content.book_details(&book).await.expect("the book");
    let whole = Selection::Book(book);
    let queued = parts.downloads.apply(Request::Download, &whole).await;
    queued.expect("queued");
    let run = parts.engine.drain().await.expect("a run");
    assert_eq!((run.how, state(parts)), (Drained::Idle, Some(HELD)));
}

fn state(parts: &Parts) -> Option<State> {
    let chapter = ChapterId::new(CHAPTER).expect("id");
    parts.downloads.state(&chapter).expect("state")
}

async fn relax_with_everything_held() {
    let (api, root) = (server().await, TempDir::new().expect("dir"));
    let parts = parts(&api.uri(), root.path());
    hold(&parts).await;
    let _following = parts.engine.follow();
    let desk = Desk::open(Arc::clone(&parts.preferences), Handle::current());
    let page = DownloadRulesScreen::open(Arc::new(desk));

    page.choose(BookType::Book, DownloadNetwork::WifiAndMobile);
    tokio::time::sleep(Duration::from_millis(250)).await;
    let work = parts.downloads.watch_work().current();
    assert_eq!(work, Work::HeldByNetwork, "the rule of another type");

    page.choose(BookType::Manga, DownloadNetwork::WifiAndMobile);
    asks_for(&parts.downloads, Work::Pending).await;
    parts.engine.drain().await.expect("a run");
    assert_eq!(state(&parts), Some(State::Done));
}

#[test]
fn relaxing_the_rule_of_its_type_lets_a_held_chapter_download() {
    block_on(relax_with_everything_held()).expect("runtime");
}
