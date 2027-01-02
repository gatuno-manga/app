//! The reader over real parts. Every test runs as a guest: signed out, which must open.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::too_many_lines,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::future::Future;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_content::{Content, StoredCovers, Wiring as ContentWiring};
use gatuno_core::UserId;
use gatuno_core::{ChapterId, ServerAddress};
use gatuno_downloads::{
    ByteCount, Downloads, FileName, FileRecord, Reading, Record, Records, State, StoredRecords,
    Wiring as DownloadsWiring,
};
use gatuno_http::{Config, Http, Reachability};
use gatuno_images::{Directories, Images};
use gatuno_preferences::{SensitiveContent, Settings};
use gatuno_progress::Progress;
use gatuno_reader::application::Screen;
use gatuno_reader::domain::State as Shown;
use gatuno_reader::{Reader, Wiring};
use gatuno_session::{Session, TestAuth};
use gatuno_store::Migrations;
use gatuno_testkit::wiremock::matchers::{method, path};
use gatuno_testkit::wiremock::{Mock, Request, Respond, ResponseTemplate};
use gatuno_testkit::{
    FakeSecretStore, HttpMock, RefusedPort, block_on, in_memory_store, recorded_with,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::runtime::Handle;

/// A cached book of the fixtures.
pub const AKIRA: &str = "123e4567-e89b-12d3-a456-426614174001";
/// Bytes that start as a PNG: the image every page route answers.
pub const PNG: &[u8] = b"\x89PNG\r\n\x1a\npixels";

/// The id of chapter `number`.
pub fn chapter(number: u32) -> ChapterId {
    ChapterId::new(&format!("c0000000-0000-4000-8000-{number:012}")).expect("id")
}

/// Runs a scenario on a runtime.
pub fn run<F: Future>(scenario: F) -> F::Output {
    block_on(scenario).expect("runtime")
}

/// Everything a test touches.
pub struct Rig {
    /// The server.
    pub api: HttpMock,
    /// The session, signed out.
    pub session: Arc<Session>,
    /// The client of the server.
    pub http: Arc<Http>,
    /// The object under test.
    pub reader: Reader,
    /// The content object.
    pub content: Arc<Content>,
    /// The downloads object.
    pub downloads: Arc<Downloads>,
    /// Reading progress, over the same store and session.
    pub progress: Arc<Progress>,
    /// The store.
    pub database: Arc<gatuno_store::Database>,
    /// The download directory.
    pub downloaded: TempDir,
    /// The directory of the page cache.
    pub root: TempDir,
    /// The port of a server that is down, held so no one else is given it.
    pub refused: Option<RefusedPort>,
}

impl std::fmt::Debug for Rig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Rig")
    }
}

/// A reader over a server that has the book `AKIRA`.
pub async fn rig() -> Rig {
    rig_as(TestAuth::SignedOut, "").await
}

/// The id of the signed-in user of [`rig_signed_in`].
pub const ADA: &str = "aaaaaaaa-0000-4000-8000-000000000001";

/// As [`rig`], with a user signed in.
pub async fn rig_signed_in() -> Rig {
    rig_signed_in_under("").await
}

/// As [`rig_signed_in`], with the server under the base path `prefix`, such as `/api`.
pub async fn rig_signed_in_under(prefix: &str) -> Rig {
    let user_id = UserId::new(ADA).expect("id");
    let auth = TestAuth::SignedIn {
        user_id,
        roles: Vec::new(),
        expires_at: u64::MAX,
    };
    rig_as(auth, prefix).await
}

async fn rig_as(auth: TestAuth, prefix: &str) -> Rig {
    let api = HttpMock::start().await;
    let health = format!("{prefix}/health/liveness");
    serve(&api, &health, ResponseTemplate::new(200)).await;
    let book = book_json();
    serve(
        &api,
        &format!("{prefix}/books/{AKIRA}"),
        ResponseTemplate::new(200).set_body_json(&book),
    )
    .await;
    let sets = [
        Content::set(),
        Downloads::set(),
        Images::set(),
        Progress::set(),
    ];
    let database = Arc::new(in_memory_store(&sets).expect("store"));
    let (root, downloaded) = (TempDir::new().expect("dir"), TempDir::new().expect("dir"));
    let uri = format!("{}{prefix}", api.uri());
    let rig = assemble(api, &uri, (database, root, downloaded, auth));
    rig.content
        .book_details(&gatuno_core::BookId::new(AKIRA).expect("id"))
        .await
        .expect("the book is cached, so its chapters are");
    rig
}

impl Rig {
    /// The same device after a restart with the server gone: the same store and directories, a
    /// client whose server does not answer.
    #[must_use]
    pub fn offline(self) -> Self {
        let port = RefusedPort::bind().expect("port");
        let mut rig = self.offline_at(&port.uri());
        rig.refused = Some(port);
        rig
    }

    /// [`Rig::offline`] with the server at `address`, which nothing answers yet.
    #[must_use]
    pub fn offline_at(self, address: &str) -> Self {
        let Self {
            api,
            database,
            root,
            downloaded,
            ..
        } = self;
        let rig = assemble(
            api,
            address,
            (database, root, downloaded, TestAuth::SignedOut),
        );
        rig.http.set_reachability(Reachability::Unreachable);
        rig
    }
}

fn assemble(
    api: HttpMock,
    server: &str,
    kept: (Arc<gatuno_store::Database>, TempDir, TempDir, TestAuth),
) -> Rig {
    let (database, root, downloaded, auth) = kept;
    let address = ServerAddress::new(server).expect("address");
    let secrets = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(secrets, address.origin().clone(), &auth);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    let http = Arc::new(Http::build(config).expect("client"));
    let images = Arc::new(Images::build(
        Directories {
            covers: root.path().join("covers"),
            pages: root.path().join("pages"),
        },
        Arc::clone(&database),
        Arc::clone(&http),
    ));
    let progress = Arc::new(Progress::build(Arc::clone(&database), Arc::clone(&session)));
    let content = Arc::new(Content::build(ContentWiring {
        database: Arc::clone(&database),
        session: Arc::clone(&session),
        http: Arc::clone(&http),
        settings: settings(),
    }));
    let covers = StoredCovers::new(Arc::clone(&database), Arc::clone(&images));
    let downloads = Arc::new(Downloads::build(DownloadsWiring {
        database: Arc::clone(&database),
        content: Arc::clone(&content),
        covers: Arc::new(covers),
        directory: downloaded.path().to_path_buf(),
        session: Arc::clone(&session),
    }));
    let reading = Arc::new(Reading::build(Arc::clone(&downloads), Arc::clone(&content)));
    let reader = Reader::build(Wiring {
        content: Arc::clone(&content),
        reading,
        images,
        progress: Arc::clone(&progress),
        http: Arc::clone(&http),
        documents: root.path().join("documents"),
        runtime: Handle::current(),
    });
    Rig {
        api,
        session,
        http,
        reader,
        content,
        downloads,
        progress,
        database,
        downloaded,
        root,
        refused: None,
    }
}

fn settings() -> Arc<Settings> {
    let dir = TempDir::new().expect("dir");
    let file = dir.path().join("settings.json");
    let _kept = dir.keep();
    let settings = gatuno_preferences::open(file, Arc::new(FakeSecretStore::new()));
    settings
        .set_sensitive_content(SensitiveContent::Shown)
        .expect("value");
    Arc::new(settings)
}

fn book_json() -> Value {
    recorded_with(
        "book",
        &json!({
            "id": AKIRA, "title": "Akira", "description": "About Akira",
            "cover": "https://cdn.example/akira.webp",
            "coverMetadata": {"width": 300, "height": 450, "sizeBytes": 1234},
            "type": "manga", "publication": 1988, "totalChapters": 12,
            "createdAt": "2024-05-06T07:08:09.000Z", "updatedAt": "2025-06-07T08:09:10.000Z",
            "authors": [], "tags": [], "sensitiveContent": [],
        }),
    )
    .expect("recorded")
}

/// `answer` on a connection the client does not keep. A kept connection is a task that lives on,
/// and how many there are, and when the start probe makes its own, changes from run to run.
fn closing(answer: ResponseTemplate) -> ResponseTemplate {
    answer.insert_header("connection", "close")
}

/// Mounts an answer for the `GET` of `route`.
pub async fn serve(api: &HttpMock, route: &str, answer: ResponseTemplate) {
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(closing(answer))
        .mount(api.server())
        .await;
}

/// Serves `/pages/<name>` as an image.
pub async fn serve_page(api: &HttpMock, name: &str) {
    let answer = ResponseTemplate::new(200).set_body_raw(PNG.to_vec(), "image/png");
    serve(api, &format!("/pages/{name}"), answer).await;
}

/// The requests the server got for pages, not counting the probe of the client.
pub async fn page_requests(api: &HttpMock) -> usize {
    let seen = api.server().received_requests().await.unwrap_or_default();
    let pages = seen
        .iter()
        .filter(|each| each.url.path().starts_with("/pages/"));
    pages.count()
}

/// How many requests the server has seen for paths that start with `prefix`.
pub async fn requests_to(api: &HttpMock, prefix: &str) -> usize {
    let seen = api.server().received_requests().await.unwrap_or_default();
    seen.iter()
        .filter(|each| each.url.path().starts_with(prefix))
        .count()
}

/// Waits until the server has seen `count` requests for paths that start with `prefix`: the
/// signal that a slow answer is in flight.
///
/// # Panics
///
/// When they do not arrive in 10 seconds.
pub async fn request_arrived(api: &HttpMock, prefix: &str, count: usize) {
    tokio::time::timeout(Duration::from_secs(10), spin_until_seen(api, prefix, count))
        .await
        .expect("the request reaches the server");
}

async fn spin_until_seen(api: &HttpMock, prefix: &str, count: usize) {
    while requests_to(api, prefix).await < count {
        tokio::task::yield_now().await;
    }
}

async fn spin_until_alive(count: usize) {
    while alive_tasks() != count {
        tokio::task::yield_now().await;
    }
}

/// Asks for page `position` on a task of its own.
pub fn ask(
    screen: Arc<gatuno_reader::application::Screen>,
    position: u32,
) -> tokio::task::JoinHandle<Result<PathBuf, gatuno_reader::domain::PageError>> {
    tokio::spawn(async move { screen.page(position).await })
}

/// The tasks that live as long as the client: its reachability probe. The answers of the
/// fixtures keep no connection, so a quiet runtime has exactly these.
const CLIENT_TASKS: usize = 1;

/// How long cancelled work may take to end. It is under the 3 seconds after which the client gives
/// up on an answer: a load that was not cancelled ends then too, and would pass for one that was.
const ENDED_WITHIN: Duration = Duration::from_secs(2);

/// The tasks alive on the runtime of the test.
fn alive_tasks() -> usize {
    tokio::runtime::Handle::current()
        .metrics()
        .num_alive_tasks()
}

/// Waits until the client and `kept` tasks more are alive.
///
/// What else was started has ended then, long before a slow answer it waited for could come. The
/// count is absolute: one measured before the work would depend on how far the start probe is.
///
/// # Panics
///
/// When another count is alive after [`ENDED_WITHIN`].
pub async fn only_client_tasks_and(kept: usize) {
    let count = CLIENT_TASKS.saturating_add(kept);
    let waiting = tokio::time::timeout(ENDED_WITHIN, spin_until_alive(count)).await;
    assert!(
        waiting.is_ok(),
        "{} tasks alive, not {count}",
        alive_tasks()
    );
}

/// An image chapter of `count` pages named `<number>-<n>.png`, as `GET /chapters/:id` sends it.
pub fn image_chapter(number: u32, count: u32) -> Value {
    let target = chapter(number);
    let pages: Vec<Value> = (0..count)
        .map(|position| {
            json!({"id": position, "index": position,
                   "path": format!("/pages/{number}-{position}.png"),
                   "metadata": {"width": 800, "height": 1200, "sizeBytes": PNG.len(),
                                "blurHash": "LEHV6n"}})
        })
        .collect();
    recorded_with("chapter-images", &json!({"id": target.as_str(), "bookId": AKIRA, "title": format!("Chapter {number}"),
        "index": format!("{number}.00000"), "languageCode": "pt-BR", "contentType": "image",
        "scrapingStatus": "ready", "pages": pages, "next": chapter(number.saturating_add(1)).as_str()})).expect("recorded")
}

/// Mounts a chapter body, and the page routes of an image chapter.
pub async fn mount(rig: &Rig, number: u32, body: &Value) {
    let route = format!("/chapters/{}", chapter(number).as_str());
    serve(
        &rig.api,
        &route,
        ResponseTemplate::new(200).set_body_json(body),
    )
    .await;
}

/// Mounts a chapter body that answers once, then lets the next mock for the route answer.
pub async fn serve_once(rig: &Rig, number: u32, body: &Value) {
    let route = format!("/chapters/{}", chapter(number).as_str());
    Mock::given(method("GET"))
        .and(path(route))
        .respond_with(closing(ResponseTemplate::new(200).set_body_json(body)))
        .up_to_n_times(1)
        .mount(rig.api.server())
        .await;
}

/// Nothing is ever sent: this returns when the sender is dropped, also by a failed test.
fn wait_for_release(released: &Mutex<Receiver<()>>) {
    let released = released.lock().unwrap_or_else(PoisonError::into_inner);
    released.recv().unwrap_or(());
}

/// An answer the server holds back until the test drops the sender. The mock server answers
/// nothing else meanwhile.
fn held(answer: ResponseTemplate) -> (impl Respond, Sender<()>) {
    let (hold, released) = channel::<()>();
    let released = Mutex::new(released);
    let respond = move |_: &Request| {
        wait_for_release(&released);
        answer.clone()
    };
    (respond, hold)
}

/// [`mount_images`] with the chapter body held back until the sender is dropped, so the state
/// before the answer can be read however slow the test is.
pub async fn mount_images_held(rig: &Rig, number: u32, count: u32) -> Sender<()> {
    let body = ResponseTemplate::new(200).set_body_json(image_chapter(number, count));
    let (answer, hold) = held(closing(body));
    Mock::given(method("GET"))
        .and(path(format!("/chapters/{}", chapter(number).as_str())))
        .respond_with(answer)
        .mount(rig.api.server())
        .await;
    mount_pages(rig, number, count).await;
    hold
}

/// Mounts an image chapter and the routes of its pages.
pub async fn mount_images(rig: &Rig, number: u32, count: u32) {
    mount(rig, number, &image_chapter(number, count)).await;
    mount_pages(rig, number, count).await;
}

async fn mount_pages(rig: &Rig, number: u32, count: u32) {
    for position in 0..count {
        serve_page(&rig.api, &format!("{number}-{position}.png")).await;
    }
}

/// Downloads chapter `number` the way the engine leaves it: the files on disk under their final
/// names, the record done, and the manifest in the cache of `content`.
pub async fn download(rig: &Rig, number: u32, count: u32) -> Vec<PathBuf> {
    rig.content
        .chapter_manifest(&chapter(number))
        .await
        .expect("manifest");
    let target = chapter(number);
    let directory = rig.downloaded.path().join(target.as_str()).join("pages");
    std::fs::create_dir_all(&directory).expect("directory");
    let mut files = Vec::new();
    let mut paths = Vec::new();
    for position in 0..count {
        let text = format!("pages/{:04}.png", position.saturating_add(1));
        let file = rig.downloaded.path().join(target.as_str()).join(&text);
        std::fs::write(&file, PNG).expect("file");
        files.push(FileRecord {
            name: FileName::new(&text).expect("name"),
            length: Some(ByteCount::new(u64::try_from(PNG.len()).expect("length"))),
        });
        paths.push(file);
    }
    let record = Record {
        owner: gatuno_downloads::Owner::Guest,
        chapter: target,
        book: gatuno_core::BookId::new(AKIRA).expect("id"),
        state: State::Done,
        files,
    };
    StoredRecords::new(
        Arc::clone(&rig.database),
        Arc::new(gatuno_downloads::SessionScopes::new(Arc::clone(
            &rig.session,
        ))),
    )
    .save(&record)
    .expect("record");
    paths
}

/// The state once the screen stopped loading.
pub async fn settled(screen: &Screen) -> Shown {
    let mut states = screen.watch();
    let wait = states.wait_for(|state| !matches!(state, Shown::Loading));
    let settled = tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("the chapter loads")
        .expect("the screen is alive");
    settled.clone()
}

/// The server stops answering, as `http` knows it.
pub fn unreachable(rig: &Rig) {
    rig.http.set_reachability(Reachability::Unreachable);
}

/// A document file the server serves: the bytes of a PDF.
pub const PDF: &[u8] = b"%PDF-1.7\nbody of the document";

/// A text chapter as `GET /chapters/:id` sends it.
pub fn text_chapter(number: u32, format: &str, content: &str) -> Value {
    let target = chapter(number);
    recorded_with(
        "chapter-text",
        &json!({"id": target.as_str(), "bookId": AKIRA, "title": format!("Chapter {number}"),
        "index": format!("{number}.00000"), "languageCode": "pt-BR", "contentType": "text",
        "scrapingStatus": "ready", "content": content, "contentFormat": format}),
    )
    .expect("recorded")
}

/// A document chapter whose file is at `/files/<name>`.
pub fn document_chapter(number: u32, format: &str, name: &str) -> Value {
    let target = chapter(number);
    recorded_with(
        "chapter-pdf",
        &json!({"id": target.as_str(), "bookId": AKIRA, "title": format!("Chapter {number}"),
        "index": format!("{number}.00000"), "languageCode": "pt-BR", "contentType": "document",
        "scrapingStatus": "ready", "documentPath": format!("/files/{name}"),
        "documentFormat": format}),
    )
    .expect("recorded")
}

/// Records chapter `number` as downloaded, the way the engine leaves it, with `files` under
/// their relative names (none for a text chapter). The manifest is cached by the call.
pub async fn download_files(rig: &Rig, number: u32, files: &[(&str, &[u8])]) -> Vec<PathBuf> {
    rig.content
        .chapter_manifest(&chapter(number))
        .await
        .expect("manifest");
    let target = chapter(number);
    let mut records = Vec::new();
    let mut paths = Vec::new();
    for (name, bytes) in files {
        let file = rig.downloaded.path().join(target.as_str()).join(name);
        std::fs::create_dir_all(file.parent().expect("parent")).expect("directory");
        std::fs::write(&file, bytes).expect("file");
        records.push(FileRecord {
            name: FileName::new(name).expect("name"),
            length: Some(ByteCount::new(u64::try_from(bytes.len()).expect("length"))),
        });
        paths.push(file);
    }
    let record = Record {
        chapter: target,
        book: gatuno_core::BookId::new(AKIRA).expect("id"),
        state: State::Done,
        files: records,
        owner: gatuno_downloads::Owner::of(None),
    };
    let scopes = Arc::new(gatuno_downloads::SessionScopes::new(Arc::clone(
        &rig.session,
    )));
    StoredRecords::new(Arc::clone(&rig.database), scopes)
        .save(&record)
        .expect("record");
    paths
}
