//! The screen over real parts. A book `AKIRA` of three chapters in two pages, by cursor.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    clippy::too_many_lines,
    reason = "the fixtures of a test: a failure fails the test"
)]

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use gatuno_book_details::application::Screen;
use gatuno_book_details::domain::{ChapterRow, Details, Paging, Phase, Primary, Reading, State};
use gatuno_book_details::{BookDetails, Wiring};
use gatuno_content::{ChapterKind, Content, StoredCovers, Wiring as ContentWiring};
use gatuno_core::{BookId, ChapterId, ServerAddress, UserId};
use gatuno_device::{
    AppState, CanAuthenticate, Device, ElapsedRealtime, Lifecycle, NetworkKind, StartValues,
};
use gatuno_downloads::{
    AutoDownload, AutoWiring, Downloads, Request, Selection, State as DownloadState,
    Wiring as DownloadsWiring,
};
use gatuno_http::{Config, Http, Reachability};
use gatuno_images::{Directories, Images};
use gatuno_preferences::{SensitiveContent, Settings};
use gatuno_progress::{ChapterRef, Progress, Save, Target};
use gatuno_session::{Session, TestAuth};
use gatuno_store::Migrations;
use gatuno_testkit::wiremock::matchers::{method, path, query_param};
use gatuno_testkit::wiremock::{Mock, MockBuilder, ResponseTemplate};
use gatuno_testkit::{
    FakeBiometricPrompt, FakeSecretStore, HttpMock, RefusedPort, SilentPort, block_on,
    in_memory_store, recorded_first, recorded_with,
};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::runtime::Handle;

/// The book of the fixtures.
pub const AKIRA: &str = "123e4567-e89b-12d3-a456-426614174001";
/// A book the server does not know.
pub const GONE: &str = "123e4567-e89b-12d3-a456-4266141740ff";
/// A signed-in user.
pub const ADA: &str = "aaaaaaaa-0000-4000-8000-000000000001";

/// The id of the book of the fixtures.
pub fn akira() -> BookId {
    BookId::new(AKIRA).expect("id")
}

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
    /// The session.
    pub session: Arc<Session>,
    /// The client of the server.
    pub http: Arc<Http>,
    /// The object under test.
    pub details: BookDetails,
    /// The content object.
    pub content: Arc<Content>,
    /// The downloads object.
    pub downloads: Arc<Downloads>,
    /// The automatic download of new chapters.
    pub automatic: Arc<AutoDownload>,
    /// Reading progress, over the same store and session.
    pub progress: Arc<Progress>,
    database: Arc<gatuno_store::Database>,
    root: TempDir,
    downloaded: TempDir,
    refused: Option<RefusedPort>,
    silence: Option<SilentPort>,
}

impl std::fmt::Debug for Rig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("Rig")
    }
}

/// A guest, over a server that has the book and its three chapters.
pub async fn rig() -> Rig {
    rig_as(TestAuth::SignedOut, Setup::Plain).await
}

/// How the server behaves.
#[derive(Debug, Clone, Copy)]
pub enum Setup {
    /// Every chapter is ready.
    Plain,
    /// Chapter 2 is still processing.
    Processing,
    /// Chapter 1 is still processing.
    FirstProcessing,
    /// The second page of the list is not found the first time it is asked for.
    SecondPageMissesOnce,
    /// The list shifted between two pages: the second repeats chapter 2.
    SecondPageRepeats,
    /// The second page holds only chapter 2 again, and the server has a third.
    SecondPageIsOld,
    /// As [`Setup::SecondPageIsOld`], and the server names that page again as the next one.
    SecondPageLoops,
}

/// As [`rig`], with the server behaving as `setup` says.
pub async fn rig_with(setup: Setup) -> Rig {
    rig_as(TestAuth::SignedOut, setup).await
}

/// As [`rig`], with `ADA` signed in.
pub async fn rig_signed_in() -> Rig {
    rig_as(signed_in(), Setup::Plain).await
}

/// The session of `ADA`.
fn signed_in() -> TestAuth {
    TestAuth::SignedIn {
        user_id: UserId::new(ADA).expect("id"),
        roles: Vec::new(),
        expires_at: u64::MAX,
    }
}

/// A guest, over a server whose book has `count` chapters in one page.
pub async fn rig_listing(api: HttpMock, count: u32) -> Rig {
    serve_book(&api).await;
    let items: Vec<Value> = (1..=count).map(|number| item(number, "ready")).collect();
    let page = answer(&page_body(&items, None));
    mount(&api, chapters_of("ASC").respond_with(page)).await;
    rig_on(api, TestAuth::SignedOut)
}

async fn rig_as(auth: TestAuth, setup: Setup) -> Rig {
    let api = HttpMock::start().await;
    // The probe of the client keeps no connection either.
    serve(&api, "/health/liveness", ResponseTemplate::new(200)).await;
    serve_book(&api).await;
    serve_chapters(&api, setup).await;
    rig_on(api, auth)
}

/// A new device on the server of `api`.
fn rig_on(api: HttpMock, auth: TestAuth) -> Rig {
    let sets = [
        Content::set(),
        Downloads::set(),
        Images::set(),
        Progress::set(),
    ];
    let database = Arc::new(in_memory_store(&sets).expect("store"));
    let (root, downloaded) = (TempDir::new().expect("dir"), TempDir::new().expect("dir"));
    let uri = api.uri();
    assemble(api, &uri, (database, root, downloaded, auth))
}

impl Rig {
    /// The same device after a restart with the server gone: the same store, a client whose
    /// server does not answer.
    #[must_use]
    pub fn offline(self) -> Self {
        self.offline_as(TestAuth::SignedOut)
    }

    /// As [`Rig::offline`], with `ADA` signed in.
    #[must_use]
    pub fn offline_signed_in(self) -> Self {
        self.offline_as(signed_in())
    }

    fn offline_as(self, auth: TestAuth) -> Self {
        let port = RefusedPort::bind().expect("port");
        let Self {
            api,
            database,
            root,
            downloaded,
            ..
        } = self;
        let kept = (database, root, downloaded, auth);
        let mut rig = assemble(api, &port.uri(), kept);
        rig.http.set_reachability(Reachability::Unreachable);
        rig.refused = Some(port);
        rig
    }

    /// The same device after a restart, on a server that drops connections and that the client
    /// knows nothing of yet.
    #[must_use]
    pub fn on_a_silent_server(self) -> Self {
        let silence = SilentPort::deaf(RefusedPort::bind().expect("port")).expect("silent");
        let kept = (
            self.database,
            self.root,
            self.downloaded,
            TestAuth::SignedOut,
        );
        let mut rig = assemble(self.api, &silence.uri(), kept);
        rig.silence = Some(silence);
        rig
    }

    /// The silent server answers from now on.
    pub async fn comes_back(&mut self) {
        let silence = self.silence.take().expect("a silent server");
        let port = silence.release().expect("the port");
        self.api = HttpMock::start_on(port).await.expect("the server");
        serve_book(&self.api).await;
        serve_chapters(&self.api, Setup::Plain).await;
    }
}

impl Rig {
    /// Where file `name` of chapter `number` is on this device.
    pub fn file(&self, number: u32, name: &str) -> std::path::PathBuf {
        let directory = self.downloaded.path().join(chapter(number).as_str());
        directory.join(name)
    }

    /// From now on the book of the server has `classes` as its `sensitiveContent`.
    pub async fn classifies(&self, classes: Value) {
        let mut book = book_json();
        book["sensitiveContent"] = classes;
        let first = Mock::given(method("GET")).and(path(format!("/books/{AKIRA}")));
        let first = first.respond_with(answer(&book)).with_priority(1);
        mount(&self.api, first).await;
    }

    /// From now on the server answers a list of the chapters `numbers` in one page, after `delay`.
    pub async fn lists_only(&self, numbers: &[u32], delay: Duration) {
        let page = answer(&page_body(&items_of(numbers, 0), None)).set_delay(delay);
        let first = chapters_of("ASC").respond_with(page).with_priority(1);
        mount(&self.api, first).await;
    }
}

impl Rig {
    /// From now on the server lists chapters 1, 2 and so on in one page, after `delay`, with what
    /// `read` says of each: a boolean for a user; none of them has one for a guest.
    pub async fn lists_read(&self, read: &[Option<bool>], delay: Duration) {
        let items: Vec<Value> = (1..).zip(read).map(item_read).collect();
        let page = answer(&page_body(&items, None)).set_delay(delay);
        let route = format!("/books/{AKIRA}/chapters");
        self.api.reset().await.expect("reset");
        serve(&self.api, "/health/liveness", ResponseTemplate::new(200)).await;
        serve_book(&self.api).await;
        serve(&self.api, &route, page).await;
    }

    /// Marks chapter `number` read, as the reader does.
    pub fn mark(&self, number: u32) {
        let (book, chapter) = (akira(), chapter(number));
        let marked = self
            .progress
            .begin()
            .mark_read(&ChapterRef { book, chapter });
        marked.expect("marked");
    }

    /// The server takes every mark that waits, as the sync writes it (#487).
    pub fn marks_are_sent(&self) {
        let connection = self.database.connection();
        let sent = connection.execute("UPDATE progress_read_marks SET sync_state = 'synced'", []);
        drop(connection);
        sent.expect("sent");
    }
}

/// A chapter of the list as a user gets it with `read`, and as a guest gets it without.
fn item_read((number, read): (u32, &Option<bool>)) -> Value {
    let plain = item(number, "ready");
    let Some(read) = read else {
        return plain;
    };
    let mut changes = plain;
    changes["read"] = json!(read);
    recorded_first("chapters-read", &changes).expect("recorded")
}

/// Serves the manifest of chapter `number` as a text chapter whose next chapter is `next`.
pub async fn serve_manifest(api: &HttpMock, number: u32, next: Option<u32>) {
    let target = chapter(number);
    let following = next.map(|each| chapter(each).as_str().to_owned());
    let body = recorded_with("chapter-text", &json!({"id": target.as_str(), "bookId": AKIRA,
        "title": format!("Chapter {number}"), "index": format!("{number}.00000"), "languageCode": "pt-BR",
        "contentType": "text", "content": "# Hi", "contentFormat": "markdown",
        "scrapingStatus": "ready", "next": following})).expect("recorded");
    serve(api, &format!("/chapters/{target}"), answer(&body)).await;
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
    let covers = StoredCovers::new(Arc::clone(&database), images);
    let downloads = Arc::new(Downloads::build(DownloadsWiring {
        database: Arc::clone(&database),
        content: Arc::clone(&content),
        covers: Arc::new(covers),
        directory: downloaded.path().to_path_buf(),
        session: Arc::clone(&session),
    }));
    let automatic = Arc::new(AutoDownload::build(
        Arc::clone(&downloads),
        AutoWiring {
            database: Arc::clone(&database),
            session: Arc::clone(&session),
            http: Arc::clone(&http),
            device: device(),
        },
    ));
    let details = BookDetails::build(Wiring {
        automatic: Arc::clone(&automatic),
        content: Arc::clone(&content),
        downloads: Arc::clone(&downloads),
        progress: Arc::clone(&progress),
        session: Arc::clone(&session),
        http: Arc::clone(&http),
        runtime: Handle::current(),
    });
    Rig {
        api,
        session,
        http,
        details,
        content,
        downloads,
        automatic,
        progress,
        database,
        root,
        downloaded,
        refused: None,
        silence: None,
    }
}

fn device() -> Arc<Device> {
    let start = StartValues {
        lifecycle: Lifecycle {
            state: AppState::Foreground,
            elapsed: ElapsedRealtime::from_millis(0),
        },
        network: NetworkKind::Unmetered,
        can_authenticate: CanAuthenticate::Nothing,
    };
    let prompt = Arc::new(FakeBiometricPrompt::default());
    Arc::new(Device::with_port(prompt, start))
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
            "type": "manga", "publication": 1988, "totalChapters": 3,
            "createdAt": "2024-05-06T07:08:09.000Z", "updatedAt": "2025-06-07T08:09:10.000Z",
            "authors": [{"id": "a1", "name": "Otomo", "biography": null}],
            "tags": [{"id": "t1", "name": "Action", "description": null}],
            "sensitiveContent": [],
        }),
    )
    .expect("recorded")
}

async fn mount(api: &HttpMock, mock: Mock) {
    mock.mount(api.server()).await;
}

/// `answer` on a connection the client does not keep. A kept connection is a task that lives on,
/// and how many there are, and when the start probe makes its own, changes from run to run.
fn closing(answer: ResponseTemplate) -> ResponseTemplate {
    answer.insert_header("connection", "close")
}

/// Mounts an answer for the `GET` of `route`.
pub async fn serve(api: &HttpMock, route: &str, answer: ResponseTemplate) {
    mount(
        api,
        Mock::given(method("GET"))
            .and(path(route))
            .respond_with(closing(answer)),
    )
    .await;
}

/// Answers `second` with chapter 2 again and `next` as the cursor, and `Mw==` with chapter 3.
async fn serve_old_page(api: &HttpMock, second: MockBuilder, next: &str) {
    let old = page_body(&[item(2, "ready")], Some(next));
    mount(api, second.respond_with(answer(&old))).await;
    let last = page_body(&[item(3, "ready")], None);
    let third = chapters_of("ASC").and(query_param("cursor", "Mw=="));
    mount(api, third.respond_with(answer(&last))).await;
}

async fn serve_chapters(api: &HttpMock, setup: Setup) {
    let cursor = || {
        let route = format!("/books/{AKIRA}/chapters");
        Mock::given(method("GET"))
            .and(path(route))
            .and(query_param("cursor", "Mg=="))
    };
    match setup {
        Setup::SecondPageMissesOnce => {
            let miss = cursor().respond_with(closing(ResponseTemplate::new(404)));
            mount(api, miss.up_to_n_times(1)).await;
        }
        Setup::SecondPageRepeats => {
            let repeated = page_body(&[item(2, "ready"), item(3, "ready")], None);
            mount(api, cursor().respond_with(answer(&repeated))).await;
        }
        Setup::SecondPageIsOld => serve_old_page(api, cursor(), "Mw==").await,
        Setup::SecondPageLoops => serve_old_page(api, cursor(), "Mg==").await,
        Setup::Plain | Setup::Processing | Setup::FirstProcessing => (),
    }
    let processing = match setup {
        Setup::Processing => 2,
        Setup::FirstProcessing => 1,
        _ => 0,
    };
    serve_list(api, &[1, 2, 3], processing).await;
}

async fn serve_book(api: &HttpMock) {
    let route = format!("/books/{AKIRA}");
    serve(api, &route, answer(&book_json())).await;
}

/// A chapter of the list, as `BookChapterCursorItemDto` has it.
pub fn item(number: u32, status: &str) -> Value {
    recorded_first(
        "chapters",
        &json!({"id": chapter(number).as_str(), "title": format!("Chapter {number}"),
           "index": number, "languageCode": "pt-BR", "contentType": "image",
           "scrapingStatus": status}),
    )
    .expect("recorded")
}

fn page_body(data: &[Value], next: Option<&str>) -> Value {
    recorded_with(
        "chapters",
        &json!({"data": data, "nextCursor": next, "hasNextPage": next.is_some(),
           "availableLanguages": ["pt-BR"]}),
    )
    .expect("recorded")
}

/// Serves the list of the book by cursor, ascending and descending.
///
/// The first page holds the first two of the order and the cursor `Mg==` leads to the rest.
/// `processing` is the number of the chapter the server has not finished, 0 for none.
pub async fn serve_list(api: &HttpMock, numbers: &[u32], processing: u32) {
    let mut descending: Vec<u32> = numbers.to_vec();
    descending.reverse();
    for (order, list) in [("ASC", numbers), ("DESC", &descending[..])] {
        let (head, tail) = list.split_at(list.len().min(2));
        let items = |each: &[u32]| items_of(each, processing);
        let rest = page_body(&items(tail), None);
        let first = page_body(&items(head), Some("Mg=="));
        let more = chapters_of(order).and(query_param("cursor", "Mg=="));
        mount(api, more.respond_with(answer(&rest))).await;
        mount(api, chapters_of(order).respond_with(answer(&first))).await;
    }
}

fn items_of(numbers: &[u32], processing: u32) -> Vec<Value> {
    let item_of = |number: &u32| item(*number, status_of(*number, processing));
    numbers.iter().map(item_of).collect()
}

fn status_of(number: u32, processing: u32) -> &'static str {
    if number == processing {
        "process"
    } else {
        "ready"
    }
}

fn chapters_of(order: &str) -> MockBuilder {
    let route = format!("/books/{AKIRA}/chapters");
    Mock::given(method("GET"))
        .and(path(route))
        .and(query_param("order", order))
}

fn answer(body: &Value) -> ResponseTemplate {
    closing(ResponseTemplate::new(200).set_body_json(body))
}

/// How many requests the server has seen for paths that start with `prefix`.
pub async fn requests_to(api: &HttpMock, prefix: &str) -> usize {
    let seen = api.server().received_requests().await.unwrap_or_default();
    seen.iter()
        .filter(|each| each.url.path().starts_with(prefix))
        .count()
}

/// How many times the chapter list was asked for.
pub async fn list_requests(api: &HttpMock) -> usize {
    requests_to(api, &format!("/books/{AKIRA}/chapters")).await
}

/// Waits for a state that `found` accepts, as the stream tells it.
///
/// # Panics
///
/// When none arrives in 10 seconds.
pub async fn until(screen: &Screen, found: impl Fn(&State) -> bool + Send + Sync) -> State {
    let mut states = screen.watch();
    let wait = states.wait_for(|state| found(state));
    let seen = tokio::time::timeout(Duration::from_secs(10), wait)
        .await
        .expect("the state arrives")
        .expect("the screen is alive");
    seen.clone()
}

/// The details once no page is being fetched.
///
/// # Panics
///
/// When the screen does not load them.
pub async fn loaded(screen: &Screen) -> Details {
    let idle = |state: &State| {
        matches!(state, State::Loaded(details)
            if !matches!(details.paging, Paging::Loading | Paging::LoadingMore))
    };
    match until(screen, idle).await {
        State::Loaded(details) => *details,
        other => panic!("not loaded: {other:?}"),
    }
}

/// The details once `found` accepts them.
///
/// # Panics
///
/// When none arrive.
pub async fn details_where(
    screen: &Screen,
    found: impl Fn(&Details) -> bool + Send + Sync,
) -> Details {
    let accepted = |state: &State| matches!(state, State::Loaded(details) if found(details));
    match until(screen, accepted).await {
        State::Loaded(details) => *details,
        other => panic!("not loaded: {other:?}"),
    }
}

/// Saves page `page` of chapter `number`, which has `total` pages, as the reader does.
pub fn save(rig: &Rig, number: u32, (page, total): (u32, u32)) {
    let target = Target {
        book: akira(),
        chapter: chapter(number),
        kind: ChapterKind::Image,
        total_pages: Some(total),
    };
    let operation = rig.progress.begin();
    operation
        .save(&Save {
            target,
            page,
            furthest: page,
        })
        .expect("saved");
}

/// The tasks that live as long as the client: its reachability probe. The answers of the
/// fixtures keep no connection, so a quiet runtime has exactly these.
const CLIENT_TASKS: usize = 1;

/// How long cancelled work may take to end. It is under the 3 seconds after which the client gives
/// up on an answer: a load that was not cancelled ends then too, and would pass for one that was.
const ENDED_WITHIN: Duration = Duration::from_secs(2);

fn alive_tasks() -> usize {
    Handle::current().metrics().num_alive_tasks()
}

async fn spin_until_quiet() {
    while alive_tasks() != CLIENT_TASKS {
        tokio::task::yield_now().await;
    }
}

/// Waits until only the client has tasks: the watches of the screen and its loads are gone.
///
/// # Panics
///
/// When another count is alive after [`ENDED_WITHIN`].
pub async fn only_client_tasks() {
    let waiting = tokio::time::timeout(ENDED_WITHIN, spin_until_quiet()).await;
    assert!(waiting.is_ok(), "{} tasks alive", alive_tasks());
}

/// Lets what is ready run: a command that changes nothing has had its chance to.
pub async fn idle() {
    for _ in 0..50 {
        tokio::task::yield_now().await;
    }
}

/// Details whose chapter at `row` reads as `reading`.
pub fn reads(row: usize, reading: Reading) -> impl Fn(&Details) -> bool + Send + Sync {
    move |details| details.chapters.get(row).map(|each| each.reading) == Some(reading)
}

/// Details whose chapter at `row` has the download `state`.
pub fn downloading(
    row: usize,
    state: Option<DownloadState>,
) -> impl Fn(&Details) -> bool + Send + Sync {
    move |details| details.chapters.get(row).map(|each| each.download) == Some(state)
}

/// Details whose paging is `paging`.
pub fn paged(paging: Paging) -> impl Fn(&Details) -> bool + Send + Sync {
    move |details| details.paging == paging
}

/// Details whose primary action is `primary`.
pub fn acting(primary: Primary) -> impl Fn(&Details) -> bool + Send + Sync {
    move |details| details.primary == primary
}

/// The chapters of `details`, by id.
pub fn ids(details: &Details) -> Vec<ChapterId> {
    details
        .chapters
        .iter()
        .map(|row| row.chapter_id.clone())
        .collect()
}

/// The chapter at `row`.
///
/// # Panics
///
/// When there is none.
pub fn row(details: &Details, row: usize) -> &ChapterRow {
    details.chapters.get(row).expect("a row")
}

/// Details whose strip is in `phase`.
pub fn in_phase(phase: Phase) -> impl Fn(&Details) -> bool + Send + Sync {
    move |details| details.shelf.strip.map(|strip| strip.phase) == Some(phase)
}

/// Asserts that `found` is `expected`. A function of its own, so that a scenario of many checks
/// stays under the complexity limit.
///
/// # Panics
///
/// When they differ.
#[expect(
    clippy::needless_pass_by_value,
    reason = "both sides are built in the call: a borrow would make every caller write one"
)]
pub fn same<T: PartialEq + std::fmt::Debug>(found: T, expected: T) {
    assert_eq!(found, expected);
}

/// Queues the chapters as the user of the session.
pub async fn queue(rig: &Rig, numbers: &[u32]) {
    let chapters = numbers.iter().map(|number| chapter(*number)).collect();
    let selection = Selection::Chapters(chapters);
    let asked = rig.downloads.apply(Request::Download, &selection);
    asked.await.expect("queued");
}
