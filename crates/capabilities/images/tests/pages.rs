//! The page cache over the in-memory store, a temporary directory and `HttpMock`; the
//! unreachable server is the scripted transport of `gatuno-http`.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use gatuno_core::{BookId, ServerAddress, ServerOrigin};
use gatuno_http::{
    Config, Credentials, Http, Reachability, ReplyFuture, SentRequest, WireResponse,
};
use gatuno_images::bound::{Bound, FreeSpace};
use gatuno_images::{
    BARE_DEADLINE, Directories, ImageError, ImageResource, Images, MAX_BARE_DOWNLOADS,
    PAGE_CAP_BYTES, PageResource,
};
use gatuno_store::rusqlite::Connection;
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::path;
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, block_on, block_on_paused, in_memory_store, signed_in_session};
use http::header::CONTENT_TYPE;
use http::{HeaderMap, HeaderValue, StatusCode};
use tempfile::TempDir;

use common::{PNG, Recovered, downloaded_again, leave};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// The bytes of one page, and room for two.
const ONE: u64 = 14;
const TWO: u64 = 28;

/// More free space than any ceiling of a test, so the ceiling is the bound.
const PLENTY: u64 = u64::MAX;

fn image() -> ResponseTemplate {
    typed("image/png", PNG)
}

fn typed(content_type: &str, body: &[u8]) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.to_vec(), content_type)
}

async fn serve(api: &HttpMock, route: &str, template: ResponseTemplate) {
    Mock::given(path(route))
        .respond_with(template)
        .mount(api.server())
        .await;
}

async fn serve_images(api: &HttpMock, routes: &[&str]) {
    for route in routes {
        serve(api, route, image()).await;
    }
}

async fn requests(api: &HttpMock, route: &str) -> usize {
    api.request_count(route).await
}

/// The page with the id `name`, served at `/<name>`.
fn page(name: &str) -> PageResource {
    PageResource {
        resource_id: name.to_owned(),
        source: format!("/{name}"),
        credentials: Credentials::Session,
    }
}

/// A client signed in on `server`.
fn client(server: &str) -> Arc<Http> {
    let address = ServerAddress::new(server).expect("address");
    let session = signed_in_session(address.origin()).expect("session");
    let config = Config::new(session, Some(address), "device-1");
    Arc::new(Http::build(config).expect("client"))
}

fn directories(root: &Path) -> Directories {
    Directories {
        covers: root.join("covers"),
        pages: root.join("pages"),
    }
}

struct Rig {
    images: Images,
    database: Arc<Database>,
    root: TempDir,
    /// The free space the page cache is told of, once [`Rig::bounded`] replaced the filesystem.
    free: Arc<AtomicU64>,
}

impl Rig {
    /// A page cache over an empty directory, bounded by the real filesystem. It needs a runtime.
    fn new(api: &HttpMock) -> Self {
        Self::over(client(&api.uri()))
    }

    fn over(http: Arc<Http>) -> Self {
        let root = TempDir::new().expect("directory");
        let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
        let images = Images::build(directories(root.path()), Arc::clone(&database), http);
        Self {
            images,
            database,
            root,
            free: Arc::default(),
        }
    }

    /// The same cache with `ceiling` and a filesystem that has `free` bytes left.
    fn bounded(mut self, ceiling: u64, free: u64) -> Self {
        self.free.store(free, Ordering::SeqCst);
        self.images = self.images.with_page_bound(ceiling, Arc::clone(&self.free));
        self
    }

    /// Another cache over the same directory and database, whose client is on `server`.
    fn reopen_at(&self, server: &str) -> Images {
        Images::build(
            directories(self.root.path()),
            Arc::clone(&self.database),
            client(server),
        )
    }

    fn pages(&self) -> PathBuf {
        self.root.path().join("pages")
    }

    fn files(&self) -> Vec<PathBuf> {
        std::fs::read_dir(self.pages()).map_or_else(
            |_| Vec::new(),
            |entries| entries.flatten().map(|entry| entry.path()).collect(),
        )
    }

    fn rows(&self) -> i64 {
        self.database
            .connection()
            .query_row("SELECT COUNT(*) FROM page_files", [], |row| row.get(0))
            .expect("count")
    }

    /// The keys of the cached pages.
    fn keys(&self) -> Vec<String> {
        keys_of(&self.database.connection())
    }

    async fn fetch(&self, name: &str) -> PathBuf {
        self.images.page(page(name)).await.expect("page")
    }
}

fn keys_of(connection: &Connection) -> Vec<String> {
    let mut statement = connection
        .prepare("SELECT key FROM page_files ORDER BY id")
        .expect("statement");
    let keys = statement.query_map([], |row| row.get(0)).expect("keys");
    keys.collect::<Result<_, _>>().expect("rows")
}

macro_rules! scenario {
    (|$api:ident| $body:block) => {
        block_on(async {
            let $api = HttpMock::start().await;
            $body
        })
        .expect("runtime")
    };
}

#[test]
fn the_ceiling_is_the_decided_bytes() {
    assert_eq!(PAGE_CAP_BYTES, 536_870_912);
    assert_eq!(u64::try_from(PNG.len()), Ok(ONE));
}

#[test]
fn a_miss_downloads_into_the_page_cache_directory_and_a_hit_asks_nothing() {
    scenario!(|api| {
        serve_images(&api, &["/p1"]).await;
        let rig = Rig::new(&api);
        let first = rig.fetch("p1").await;
        assert!(first.starts_with(rig.pages()));
        assert_eq!(std::fs::read(&first).expect("file"), PNG);
        assert_eq!(rig.images.page(page("p1")).await, Ok(first));
        assert_eq!(requests(&api, "/p1").await, 1);
    });
}

#[test]
fn a_page_is_kept_by_its_id_whatever_its_source() {
    scenario!(|api| {
        serve_images(&api, &["/p1"]).await;
        let rig = Rig::new(&api);
        let first = rig.fetch("p1").await;
        let moved = PageResource {
            resource_id: "p1".to_owned(),
            source: "/signed/p1?token=2".to_owned(),
            credentials: Credentials::Session,
        };
        assert_eq!(rig.images.page(moved).await, Ok(first));
    });
}

#[test]
fn nothing_is_written_outside_the_page_cache_directory() {
    scenario!(|api| {
        serve_images(&api, &["/p1"]).await;
        let rig = Rig::new(&api);
        rig.fetch("p1").await;
        let entries: Vec<_> = std::fs::read_dir(rig.root.path())
            .expect("root")
            .flatten()
            .map(|entry| entry.path())
            .collect();
        assert_eq!(entries, vec![rig.pages()]);
        assert_eq!(rig.files().len(), 1);
    });
}

fn hexadecimal(key: &str) -> bool {
    key.len() == 64 && key.chars().all(|digit| digit.is_ascii_hexdigit())
}

#[test]
fn the_key_is_a_hash_and_one_id_on_two_origins_is_two_entries() {
    scenario!(|api| {
        let other = HttpMock::start().await;
        serve_images(&api, &["/p1"]).await;
        serve_images(&other, &["/p1"]).await;
        let rig = Rig::new(&api);
        let here = rig.fetch("p1").await;
        let elsewhere = rig.reopen_at(&other.uri());
        let there = elsewhere.page(page("p1")).await.expect("other origin");
        assert_ne!(here, there);
        assert!(here.exists() && there.exists());
        assert_eq!(requests(&other, "/p1").await, 1);
        let keys = rig.keys();
        assert!(matches!(keys.as_slice(), [one, two] if one != two));
        assert!(keys.iter().all(|key| hexadecimal(key)));
        assert_eq!(rig.images.page(page("p1")).await, Ok(here));
        assert_eq!(requests(&api, "/p1").await, 1);
    });
}

#[test]
fn the_key_is_the_same_after_a_restart_and_differs_by_id() {
    scenario!(|api| {
        serve_images(&api, &["/p1", "/p2"]).await;
        let rig = Rig::new(&api);
        let first = rig.fetch("p1").await;
        let second = rig.fetch("p2").await;
        assert_ne!(first, second);
        let reopened = rig.reopen_at(&api.uri());
        assert_eq!(reopened.page(page("p1")).await, Ok(first));
        assert_eq!(requests(&api, "/p1").await, 1);
    });
}

/// How many of two pages stay under a bound.
async fn kept_of_two(ceiling: u64, free: u64) -> usize {
    let api = HttpMock::start().await;
    serve_images(&api, &["/p1", "/p2"]).await;
    let rig = Rig::new(&api).bounded(ceiling, free);
    rig.fetch("p1").await;
    rig.fetch("p2").await;
    rig.files().len()
}

#[test]
fn the_ceiling_bounds_the_cache_when_much_space_is_free() {
    block_on(async {
        assert_eq!(kept_of_two(TWO, PLENTY).await, 2);
        assert_eq!(kept_of_two(TWO - 1, PLENTY).await, 1);
    })
    .expect("runtime");
}

#[test]
fn a_tenth_of_the_free_space_bounds_the_cache_when_it_is_the_smaller() {
    block_on(async {
        assert_eq!(kept_of_two(PAGE_CAP_BYTES, TWO * 10).await, 2);
        // Integer bytes: 289 / 10 is 28, and 279 / 10 is 27.
        assert_eq!(kept_of_two(PAGE_CAP_BYTES, TWO * 10 + 9).await, 2);
        assert_eq!(kept_of_two(PAGE_CAP_BYTES, TWO * 10 - 1).await, 1);
    })
    .expect("runtime");
}

#[test]
fn the_bound_is_evaluated_on_each_write() {
    scenario!(|api| {
        serve_images(&api, &["/p1", "/p2", "/p3"]).await;
        let rig = Rig::new(&api).bounded(PAGE_CAP_BYTES, PLENTY);
        let first = rig.fetch("p1").await;
        let second = rig.fetch("p2").await;
        assert!(first.exists() && second.exists());
        rig.free.store(ONE * 10, Ordering::SeqCst);
        let third = rig.fetch("p3").await;
        assert_eq!(rig.files(), vec![third]);
        assert_eq!(rig.rows(), 1);
    });
}

#[test]
fn the_real_filesystem_says_how_much_is_free() {
    let root = TempDir::new().expect("directory");
    let bound = Bound::TenthOfFree {
        ceiling: u64::MAX,
        free: FreeSpace::Filesystem,
    };
    let bytes = bound.bytes(root.path());
    assert!(bytes > 0 && bytes < u64::MAX, "{bytes}");
    let unknown = bound.bytes(&root.path().join("absent"));
    assert_eq!(unknown, u64::MAX, "the ceiling alone when nothing is known");
}

#[test]
fn the_least_recently_used_page_leaves_first() {
    scenario!(|api| {
        serve_images(&api, &["/p1", "/p2", "/p3"]).await;
        let rig = Rig::new(&api).bounded(TWO, PLENTY);
        let first = rig.fetch("p1").await;
        let second = rig.fetch("p2").await;
        assert_eq!(rig.fetch("p1").await, first, "used again");
        let third = rig.fetch("p3").await;
        assert!(first.exists() && third.exists() && !second.exists());
        assert_eq!(rig.rows(), 2);
    });
}

#[test]
fn a_page_larger_than_the_bound_is_kept_and_the_older_pages_leave() {
    scenario!(|api| {
        serve_images(&api, &["/p1", "/p2", "/p3", "/p4"]).await;
        let rig = Rig::new(&api).bounded(PAGE_CAP_BYTES, TWO * 10);
        let first = rig.fetch("p1").await;
        let second = rig.fetch("p2").await;
        assert!(first.exists() && second.exists());
        // From here the bound is one byte short of a page.
        rig.free.store((ONE - 1) * 10, Ordering::SeqCst);
        let large = rig.fetch("p3").await;
        assert_eq!(std::fs::read(&large).expect("the file answered"), PNG);
        assert_eq!(rig.files(), vec![large.clone()], "the older pages left");
        assert_eq!(
            rig.images.page(page("p3")).await,
            Ok(large),
            "and it is a hit"
        );
        assert_eq!(requests(&api, "/p3").await, 1);
        let next = rig.fetch("p4").await;
        assert_eq!(rig.files(), vec![next], "the next page evicts it");
        assert_eq!(rig.rows(), 1);
    });
}

const BOOK: &str = "123e4567-e89b-12d3-a456-426614174000";
const OTHER_BOOK: &str = "223e4567-e89b-12d3-a456-426614174000";

fn cover(uuid: &str, source: &str) -> ImageResource {
    ImageResource::Cover {
        book_id: BookId::new(uuid).expect("id"),
        source: source.to_owned(),
    }
}

#[test]
fn pages_and_covers_do_not_count_against_each_other() {
    scenario!(|api| {
        serve_images(&api, &["/a", "/b", "/p1", "/p2"]).await;
        let mut rig = Rig::new(&api).bounded(TWO, PLENTY);
        rig.images = rig.images.with_cap(TWO);
        let covers = [
            rig.images.path(cover(BOOK, "/a")).await.expect("a"),
            rig.images.path(cover(OTHER_BOOK, "/b")).await.expect("b"),
        ];
        let pages = [rig.fetch("p1").await, rig.fetch("p2").await];
        assert!(covers.iter().chain(&pages).all(|file| file.exists()));
        assert!(covers.iter().all(|file| !file.starts_with(rig.pages())));
    });
}

async fn refused(template: ResponseTemplate) -> ImageError {
    let api = HttpMock::start().await;
    serve(&api, "/p1", template).await;
    let rig = Rig::new(&api);
    let error = rig.images.page(page("p1")).await.expect_err("refused");
    assert!(rig.files().is_empty());
    assert_eq!(rig.rows(), 0);
    error
}

#[test]
fn an_over_size_page_is_too_large_and_not_cached() {
    block_on(async {
        let size = usize::try_from(gatuno_images::MAX_FILE_BYTES).expect("usize");
        let big = typed("image/png", &vec![0; size.saturating_add(1)]);
        assert_eq!(refused(big).await, ImageError::TooLarge);
    })
    .expect("runtime");
}

#[test]
fn a_page_that_is_not_an_image_is_refused_and_not_cached() {
    block_on(async {
        assert_eq!(
            refused(typed("text/html", PNG)).await,
            ImageError::NotAnImage
        );
        let untyped = typed("application/octet-stream", b"<html>");
        assert_eq!(refused(untyped).await, ImageError::NotAnImage);
    })
    .expect("runtime");
}

#[test]
fn a_file_reported_missing_is_a_miss_and_is_fetched_again_once() {
    scenario!(|api| {
        serve_images(&api, &["/p1"]).await;
        let rig = Rig::new(&api);
        let first = rig.fetch("p1").await;
        std::fs::remove_file(&first).expect("removed");
        rig.images.page_missing(&page("p1"));
        assert_eq!(rig.rows(), 0, "the report made it a miss");
        let again = rig.fetch("p1").await;
        assert_eq!(rig.files(), vec![again.clone()]);
        assert_eq!(requests(&api, "/p1").await, 2);
        rig.images.page_missing(&page("p1"));
        assert_eq!(rig.images.page(page("p1")).await, Ok(again));
        assert_eq!(
            requests(&api, "/p1").await,
            2,
            "a late report fetches nothing"
        );
    });
}

async fn asked_again(api: &HttpMock, rig: &Rig) -> Recovered {
    let again = rig.fetch("p1").await;
    let others = rig.files().iter().filter(|file| **file != again).count();
    let bytes = std::fs::read(&again).expect("file");
    (bytes, others, rig.rows(), requests(api, "/p1").await)
}

/// Caches `p1`, leaves `left` in its file, and asks again with no report.
async fn asked_again_with(left: &[u8]) -> Recovered {
    let api = HttpMock::start().await;
    serve_images(&api, &["/p1"]).await;
    let rig = Rig::new(&api);
    leave(&rig.fetch("p1").await, left);
    asked_again(&api, &rig).await
}

#[test]
fn a_page_that_has_not_the_bytes_of_its_row_is_fetched_again() {
    block_on(async {
        let (cut, _) = PNG.split_at(PNG.len() / 2);
        let longer = [PNG, b"more"].concat();
        assert_eq!(asked_again_with(cut).await, downloaded_again(), "cut");
        assert_eq!(asked_again_with(b"").await, downloaded_again(), "empty");
        assert_eq!(
            asked_again_with(&longer).await,
            downloaded_again(),
            "longer"
        );
    })
    .expect("runtime");
}

/// Caches `p1`, leaves `left` in its file, and reports it as the decoder would. Answers the
/// rows and the files the report left, then what asking again gives.
async fn reported_with(left: &[u8]) -> ((i64, usize), Recovered) {
    let api = HttpMock::start().await;
    serve_images(&api, &["/p1"]).await;
    let rig = Rig::new(&api);
    leave(&rig.fetch("p1").await, left);
    rig.images.page_missing(&page("p1"));
    let after_report = (rig.rows(), rig.files().len());
    (after_report, asked_again(&api, &rig).await)
}

#[test]
fn a_truncated_file_reported_missing_is_dropped_and_fetched_again() {
    block_on(async {
        let (cut, _) = PNG.split_at(PNG.len() / 2);
        let dropped = ((0, 0), downloaded_again());
        assert_eq!(reported_with(cut).await, dropped, "cut");
        assert_eq!(reported_with(b"").await, dropped, "empty");
    })
    .expect("runtime");
}

#[test]
fn a_truncated_page_is_fetched_again_after_a_restart() {
    scenario!(|api| {
        serve_images(&api, &["/p1"]).await;
        let rig = Rig::new(&api);
        let first = rig.fetch("p1").await;
        leave(&first, b"");
        let reopened = rig.reopen_at(&api.uri());
        let again = reopened.page(page("p1")).await.expect("again");
        assert_eq!(std::fs::read(&again).expect("file"), PNG);
        assert_eq!(requests(&api, "/p1").await, 2);
    });
}

#[test]
fn a_file_with_no_row_is_removed_at_build() {
    scenario!(|api| {
        let rig = Rig::new(&api);
        std::fs::create_dir_all(rig.pages()).expect("directory");
        std::fs::write(rig.pages().join("9.part"), b"half").expect("orphan");
        let _reopened = rig.reopen_at(&api.uri());
        assert!(rig.files().is_empty());
    });
}

fn png() -> ReplyFuture {
    let typed = (CONTENT_TYPE, HeaderValue::from_static("image/png"));
    let reply = Ok(WireResponse {
        status: StatusCode::OK,
        headers: HeaderMap::from_iter([typed]),
        body: PNG.into(),
    });
    Box::pin(async move { reply })
}

/// The real client over a scripted transport that answers every request with an image.
fn scripted(server: Option<ServerAddress>, start: Reachability) -> Arc<Http> {
    let origin = ServerOrigin::new("https://gatuno.example").expect("origin");
    let session = signed_in_session(&origin).expect("session");
    let config = Config::new(session, server, "device-1");
    Arc::new(Http::with_reachability(config, start, |_: SentRequest| {
        png()
    }))
}

fn server() -> ServerAddress {
    ServerAddress::new("https://gatuno.example").expect("address")
}

/// The requests for a page that reached the transport. The probes of the client are not pages.
fn asked(http: &Http) -> usize {
    let sent = http.recorded();
    sent.iter()
        .filter(|request| request.url.path().starts_with("/p"))
        .count()
}

#[test]
fn an_unreachable_server_gives_the_offline_error_and_no_cached_file() {
    block_on_paused(async {
        let http = scripted(Some(server()), Reachability::Reachable);
        let rig = Rig::over(Arc::clone(&http));
        let cached = rig.fetch("p1").await;
        http.set_reachability(Reachability::Unreachable);
        let offline = Err(ImageError::Unreachable);
        assert_eq!(rig.images.page(page("p1")).await, offline, "cached");
        assert_eq!(rig.images.page(page("p2")).await, offline, "not cached");
        assert_eq!(asked(&http), 1, "nothing is asked either");
        assert_eq!(rig.files(), vec![cached.clone()], "and the cache is kept");
        http.set_reachability(Reachability::Reachable);
        assert_eq!(rig.images.page(page("p1")).await, Ok(cached));
        assert_eq!(asked(&http), 1);
    })
    .expect("runtime");
}

#[test]
fn a_client_that_starts_unreachable_reads_no_page() {
    block_on_paused(async {
        let http = scripted(Some(server()), Reachability::Unreachable);
        let rig = Rig::over(Arc::clone(&http));
        let offline = Err(ImageError::Unreachable);
        assert_eq!(rig.images.page(page("p1")).await, offline);
        assert_eq!((asked(&http), rig.rows()), (0, 0));
    })
    .expect("runtime");
}

#[test]
fn with_no_server_there_is_no_page() {
    block_on_paused(async {
        let http = scripted(None, Reachability::Reachable);
        let rig = Rig::over(Arc::clone(&http));
        assert_eq!(rig.images.page(page("p1")).await, Err(ImageError::Miss));
        rig.images.page_missing(&page("p1"));
        assert_eq!((asked(&http), rig.rows()), (0, 0));
    })
    .expect("runtime");
}

/// A scripted server that counts the downloads it starts and answers none until released.
#[derive(Default)]
struct Slow {
    started: AtomicUsize,
    release: Notify,
}

fn slow_png(server: Arc<Slow>) -> ReplyFuture {
    server.started.fetch_add(1, Ordering::SeqCst);
    Box::pin(async move {
        server.release.notified().await;
        png().await
    })
}

/// The real client, reachable, over `server`.
fn slow_client(server: &Arc<Slow>) -> Arc<Http> {
    let origin = ServerOrigin::new("https://gatuno.example").expect("origin");
    let session = signed_in_session(&origin).expect("session");
    let config = Config::new(session, Some(origin.into()), "device-1");
    let seen = Arc::clone(server);
    let script = move |_: SentRequest| slow_png(Arc::clone(&seen));
    Arc::new(Http::with_reachability(
        config,
        Reachability::Reachable,
        script,
    ))
}

/// Lets every ready task run, then says how many downloads started and releases them.
async fn started_then_released(server: &Slow) -> usize {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
    let started = server.started.load(Ordering::SeqCst);
    server.release.notify_waiters();
    started
}

#[test]
fn two_sources_of_one_page_asked_at_once_share_one_download() {
    block_on_paused(async {
        let server = Arc::<Slow>::default();
        let rig = Rig::over(slow_client(&server));
        let mirror = PageResource {
            resource_id: "p1".to_owned(),
            source: "/mirror/p1".to_owned(),
            credentials: Credentials::Session,
        };
        let (first, second, started) = tokio::join!(
            rig.images.page(page("p1")),
            rig.images.page(mirror),
            started_then_released(&server),
        );
        assert_eq!(started, 1, "one download for one page");
        let file = first.expect("first caller");
        assert_eq!(second, Ok(file.clone()), "both get the same path");
        assert_eq!(rig.files(), vec![file], "of a file that is there");
    })
    .expect("runtime");
}

/// `printf 'https://gatuno.example\0p1' | sha256sum`: the origin, a NUL, the resource id.
const KEY_OF_P1: &str = "f4cab04f295ad445e4e321af470526b2443e0ca3fa84a1d484e1c81fc9b4d376";

#[test]
fn the_key_of_a_page_is_the_same_in_every_release() {
    block_on_paused(async {
        let rig = Rig::over(scripted(Some(server()), Reachability::Reachable));
        rig.fetch("p1").await;
        assert_eq!(rig.keys(), vec![KEY_OF_P1.to_owned()]);
    })
    .expect("runtime");
}

/// Same-length bytes that are not an image, with a PNG head so only a decoder sees it.
fn bad_blocks() -> Vec<u8> {
    let mut bytes = PNG.to_vec();
    let head = 8;
    bytes[head..].fill(0xA5);
    bytes
}

#[test]
fn a_zeroed_page_of_the_right_length_is_fetched_again() {
    block_on(async {
        let zeros = vec![0; PNG.len()];
        assert_eq!(asked_again_with(&zeros).await, downloaded_again());
    })
    .expect("runtime");
}

#[test]
fn a_page_that_does_not_decode_is_fetched_again_once() {
    scenario!(|api| {
        serve_images(&api, &["/p1"]).await;
        let rig = Rig::new(&api);
        let first = rig.fetch("p1").await;
        leave(&first, &bad_blocks());
        assert_eq!(rig.fetch("p1").await, first, "the length cannot tell");
        rig.images.page_undecodable(&page("p1"), &first);
        let again = rig.fetch("p1").await;
        assert_eq!(std::fs::read(&again).expect("file"), PNG);
        assert_eq!(requests(&api, "/p1").await, 2);
        leave(&again, &bad_blocks());
        rig.images.page_undecodable(&page("p1"), &again);
        assert_eq!(rig.fetch("p1").await, again);
        assert_eq!(requests(&api, "/p1").await, 2, "never in a loop");
    });
}

#[test]
fn a_report_for_a_replaced_page_file_keeps_the_good_file_and_the_chance() {
    scenario!(|api| {
        serve_images(&api, &["/p1"]).await;
        let rig = Rig::new(&api);
        let first = rig.fetch("p1").await;
        leave(&first, &bad_blocks());
        let other = first.with_file_name("other");
        rig.images.page_undecodable(&page("p1"), &other);
        assert_eq!(rig.fetch("p1").await, first, "not the stored file");
        assert_eq!(requests(&api, "/p1").await, 1);
        rig.images.page_undecodable(&page("p1"), &first);
        assert_eq!(std::fs::read(rig.fetch("p1").await).expect("file"), PNG);
        assert_eq!(requests(&api, "/p1").await, 2, "the chance was not spent");
    });
}

/// The page `name` asked with no credentials.
fn bare(name: &str) -> PageResource {
    PageResource {
        credentials: Credentials::Bare,
        ..page(name)
    }
}

async fn ask_one(images: Arc<Images>, number: usize) -> Result<PathBuf, ImageError> {
    images.page(bare(&format!("b{number}"))).await
}

/// Lets every ready task run.
async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

/// What every asked page ended with.
async fn ends(
    asked: Vec<JoinHandle<Result<PathBuf, ImageError>>>,
) -> Vec<Result<PathBuf, ImageError>> {
    let mut found = Vec::new();
    for each in asked {
        found.push(each.await.expect("task"));
    }
    found
}

/// Asks for `count` bare pages at once, each on its own task.
fn ask_bare(images: &Arc<Images>, count: usize) -> Vec<JoinHandle<Result<PathBuf, ImageError>>> {
    (0..count)
        .map(|number| tokio::spawn(ask_one(Arc::clone(images), number)))
        .collect()
}

#[test]
fn at_most_a_few_bare_pages_download_at_once_and_the_rest_follow() {
    block_on_paused(async {
        let server = Arc::<Slow>::default();
        let rig = Rig::over(slow_client(&server));
        let images = Arc::new(rig.images);
        let asked = ask_bare(&images, MAX_BARE_DOWNLOADS * 2);
        assert_eq!(started_then_released(&server).await, MAX_BARE_DOWNLOADS);
        let after = started_then_released(&server).await;
        assert_eq!(after, MAX_BARE_DOWNLOADS * 2);
        assert!(ends(asked).await.iter().all(Result::is_ok));
    })
    .expect("runtime");
}

#[test]
fn dropped_callers_give_their_places_back() {
    block_on_paused(async {
        let server = Arc::<Slow>::default();
        let rig = Rig::over(slow_client(&server));
        let images = Arc::new(rig.images);
        let left = ask_bare(&images, MAX_BARE_DOWNLOADS * 3);
        settle().await;
        left.iter().for_each(JoinHandle::abort);
        let next = images.page(bare("next"));
        let (answer, started) = tokio::join!(next, started_then_released(&server));
        answer.expect("page");
        assert_eq!(started, MAX_BARE_DOWNLOADS + 1, "no waiting one started");
    })
    .expect("runtime");
}

#[test]
fn a_page_of_the_session_does_not_wait_for_the_bare_ones() {
    block_on_paused(async {
        let server = Arc::<Slow>::default();
        let rig = Rig::over(slow_client(&server));
        let images = Arc::new(rig.images);
        let held = ask_bare(&images, MAX_BARE_DOWNLOADS);
        settle().await;
        let own = images.page(page("p1"));
        let (answer, started) = tokio::join!(own, started_then_released(&server));
        answer.expect("page");
        assert_eq!(started, MAX_BARE_DOWNLOADS + 1);
        drop(held);
    })
    .expect("runtime");
}

#[test]
fn a_host_that_never_ends_its_answer_loses_its_place_at_the_deadline() {
    block_on_paused(async {
        let server = Arc::<Slow>::default();
        let rig = Rig::over(slow_client(&server));
        let images = Arc::new(rig.images);
        let started = tokio::time::Instant::now();
        // Nothing is released: only the deadline ends them.
        let ends = ends(ask_bare(&images, MAX_BARE_DOWNLOADS + 1)).await;
        assert_eq!(
            ends,
            [const { Err(ImageError::Miss) }; MAX_BARE_DOWNLOADS + 1]
        );
        assert_eq!(started.elapsed().as_secs(), 2 * BARE_DEADLINE.as_secs());
    })
    .expect("runtime");
}

#[test]
fn a_bare_page_carries_nothing_and_is_not_the_file_of_the_session() {
    block_on_paused(async {
        let http = scripted(Some(server()), Reachability::Reachable);
        let rig = Rig::over(Arc::clone(&http));
        let own = rig.fetch("p1").await;
        let anonymous = rig.images.page(bare("p1")).await.expect("page");
        assert_ne!(own, anonymous);
        let sent = http.recorded();
        let tokens = sent.iter().filter(|each| each.url.path() == "/p1");
        let tokens: Vec<bool> = tokens
            .map(|each| each.headers.contains_key("authorization"))
            .collect();
        assert_eq!(tokens, [true, false]);
        rig.images.page_undecodable(&bare("p1"), &anonymous);
        assert!(!anonymous.exists() && own.exists());
    })
    .expect("runtime");
}
