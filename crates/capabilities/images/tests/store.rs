//! The cover store over the in-memory store, a temporary directory and `HttpMock`.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gatuno_core::{BookId, ServerAddress};
use gatuno_http::{Config, Http};
use gatuno_images::{
    CoverError, Directories, ImageError, ImageResource, Images, Pace, PageResource,
};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::matchers::path;
use gatuno_testkit::wiremock::{Mock, ResponseTemplate};
use gatuno_testkit::{HttpMock, block_on, in_memory_store, signed_in_session};
use tempfile::TempDir;

use common::{PNG, Recovered, downloaded_again, leave};

const OTHER_BOOK: &str = "223e4567-e89b-12d3-a456-426614174000";
const THIRD_BOOK: &str = "323e4567-e89b-12d3-a456-426614174000";
const BOOK: &str = "123e4567-e89b-12d3-a456-426614174000";

fn image() -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(PNG.to_vec(), "image/png")
}

async fn serve(api: &HttpMock, route: &str, template: ResponseTemplate) {
    Mock::given(path(route))
        .respond_with(template)
        .mount(api.server())
        .await;
}

async fn requests(api: &HttpMock, route: &str) -> usize {
    api.request_count(route).await
}

fn book(uuid: &str) -> BookId {
    BookId::new(uuid).expect("id")
}

fn cover(uuid: &str, source: &str) -> ImageResource {
    ImageResource::Cover {
        book_id: book(uuid),
        source: source.to_owned(),
    }
}

fn url(source: &str) -> ImageResource {
    ImageResource::Url {
        source: source.to_owned(),
    }
}

/// A client signed in on `server`, so a request that carries the session would show.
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
}

impl Rig {
    /// A store over an empty directory. It needs a runtime.
    fn new(api: &HttpMock) -> Self {
        let root = TempDir::new().expect("directory");
        let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
        let images = Images::build(
            directories(root.path()),
            Arc::clone(&database),
            client(&api.uri()),
        );
        Self {
            images,
            database,
            root,
        }
    }

    fn with_cap(mut self, cap: u64) -> Self {
        self.images = self.images.with_cap(cap);
        self
    }

    /// Another store over the same directory and database, as after a restart.
    fn reopen(&self, api: &HttpMock) -> Images {
        self.reopen_at(&api.uri())
    }

    /// Another store whose client is on `server`.
    fn reopen_at(&self, server: &str) -> Images {
        Images::build(
            directories(self.root()),
            Arc::clone(&self.database),
            client(server),
        )
    }

    fn root(&self) -> &Path {
        self.root.path()
    }

    fn covers(&self) -> PathBuf {
        self.root.path().join("covers")
    }

    fn files(&self) -> Vec<PathBuf> {
        std::fs::read_dir(self.covers()).map_or_else(
            |_| Vec::new(),
            |entries| entries.flatten().map(|entry| entry.path()).collect(),
        )
    }

    fn rows(&self) -> i64 {
        self.database
            .connection()
            .query_row("SELECT COUNT(*) FROM image_files", [], |row| row.get(0))
            .expect("count")
    }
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
fn the_cap_and_the_size_limit_are_the_decided_bytes() {
    assert_eq!(gatuno_images::COVER_CAP_BYTES, 209_715_200);
    assert_eq!(gatuno_images::MAX_FILE_BYTES, 20_971_520);
    assert_eq!(Images::set().name(), "gatuno-images");
}

#[test]
fn a_miss_downloads_into_the_directory_and_a_hit_asks_nothing() {
    scenario!(|api| {
        serve(&api, "/a.png", image()).await;
        let rig = Rig::new(&api);
        let first = rig.images.path(url("/a.png")).await.expect("miss");
        assert!(first.starts_with(rig.covers()));
        assert_eq!(std::fs::read(&first).expect("file"), PNG);
        assert_eq!(rig.images.path(url("/a.png")).await, Ok(first));
        assert_eq!(requests(&api, "/a.png").await, 1);
    });
}

#[test]
fn a_relative_source_is_a_path_of_the_server() {
    scenario!(|api| {
        serve(&api, "/s3/a.png", image()).await;
        let rig = Rig::new(&api);
        rig.images.path(url("s3/a.png")).await.expect("joined");
    });
}

#[test]
fn a_relative_source_goes_under_the_base_path() {
    scenario!(|api| {
        serve(&api, "/api/data/a.png", image()).await;
        serve(&api, "/api/s3/b.png", image()).await;
        let mut rig = Rig::new(&api);
        rig.images = rig.reopen_at(&format!("{}/api", api.uri()));
        rig.images.path(url("/data/a.png")).await.expect("rooted");
        rig.images.path(url("s3/b.png")).await.expect("bare");
    });
}

#[test]
fn a_new_cover_source_replaces_the_file() {
    scenario!(|api| {
        serve(&api, "/a.png", image()).await;
        serve(&api, "/b.png", image()).await;
        let rig = Rig::new(&api);
        let old = rig.images.path(cover(BOOK, "/a.png")).await.expect("a");
        let new = rig.images.path(cover(BOOK, "/b.png")).await.expect("b");
        assert_ne!(old, new);
        assert!(!old.exists());
        assert_eq!(rig.files(), vec![new]);
    });
}

#[test]
fn a_new_cover_source_that_fails_answers_the_old_file() {
    scenario!(|api| {
        serve(&api, "/a.png", image()).await;
        let rig = Rig::new(&api);
        let old = rig.images.path(cover(BOOK, "/a.png")).await.expect("a");
        assert_eq!(rig.images.path(cover(BOOK, "/gone.png")).await, Ok(old));
    });
}

#[test]
fn a_missing_file_is_fetched_again() {
    scenario!(|api| {
        serve(&api, "/a.png", image()).await;
        let rig = Rig::new(&api);
        let first = rig.images.path(url("/a.png")).await.expect("miss");
        std::fs::remove_file(&first).expect("removed");
        let again = rig.images.path(url("/a.png")).await.expect("again");
        assert!(again.exists());
        assert_eq!(rig.files(), vec![again]);
        assert_eq!(requests(&api, "/a.png").await, 2);
    });
}

/// Stores `/a.png`, leaves `left` in its file, and asks again.
async fn asked_again_with(left: &[u8]) -> Recovered {
    let api = HttpMock::start().await;
    serve(&api, "/a.png", image()).await;
    let rig = Rig::new(&api);
    let first = rig.images.path(url("/a.png")).await.expect("miss");
    leave(&first, left);
    let again = rig.images.path(url("/a.png")).await.expect("again");
    let others = rig.files().iter().filter(|file| **file != again).count();
    let bytes = std::fs::read(&again).expect("file");
    (bytes, others, rig.rows(), requests(&api, "/a.png").await)
}

#[test]
fn a_file_that_has_not_the_bytes_of_its_row_is_fetched_again() {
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

#[test]
fn a_truncated_file_is_fetched_again_after_a_restart() {
    scenario!(|api| {
        serve(&api, "/a.png", image()).await;
        let rig = Rig::new(&api);
        let first = rig.images.path(url("/a.png")).await.expect("miss");
        leave(&first, b"");
        let reopened = rig.reopen(&api);
        let again = reopened.path(url("/a.png")).await.expect("again");
        assert_eq!(std::fs::read(&again).expect("file"), PNG);
        assert_eq!(requests(&api, "/a.png").await, 2);
    });
}

#[test]
fn a_truncated_pinned_cover_is_fetched_again_and_stays_pinned() {
    scenario!(|api| {
        serve(&api, "/a.png", image()).await;
        let rig = Rig::new(&api);
        let owned = book(BOOK);
        rig.images.pin(&owned, "download").expect("pin");
        let first = rig.images.path(cover(BOOK, "/a.png")).await.expect("a");
        leave(&first, b"\x89PNG");
        let again = rig.images.path(cover(BOOK, "/a.png")).await.expect("again");
        assert_eq!(std::fs::read(&again).expect("file"), PNG);
        assert_eq!(rig.files(), vec![again.clone()]);
        assert_eq!(requests(&api, "/a.png").await, 2);
        assert_eq!(rig.images.remove(&owned), Err(CoverError::Pinned));
        assert_eq!(rig.images.path(cover(BOOK, "/a.png")).await, Ok(again));
        assert_eq!(requests(&api, "/a.png").await, 2, "and it is a hit again");
    });
}

#[test]
fn a_truncated_file_is_never_the_answer_when_the_download_fails() {
    scenario!(|api| {
        serve(&api, "/a.png", image()).await;
        let rig = Rig::new(&api);
        let first = rig.images.path(cover(BOOK, "/a.png")).await.expect("a");
        leave(&first, b"");
        api.reset().await.expect("reset");
        let failed = rig.images.path(cover(BOOK, "/a.png")).await;
        assert_eq!(failed, Err(ImageError::Miss));
        assert!(rig.files().is_empty());
        assert_eq!(rig.rows(), 0);
    });
}

#[test]
fn a_file_with_no_row_is_removed_at_build() {
    scenario!(|api| {
        let rig = Rig::new(&api);
        std::fs::create_dir_all(rig.covers()).expect("directory");
        std::fs::write(rig.covers().join("9.part"), b"half").expect("orphan");
        let _reopened = rig.reopen(&api);
        assert!(rig.files().is_empty());
    });
}

async fn refused(template: ResponseTemplate) -> ImageError {
    let api = HttpMock::start().await;
    serve(&api, "/a", template).await;
    let rig = Rig::new(&api);
    let error = rig.images.path(url("/a")).await.expect_err("refused");
    assert!(rig.files().is_empty());
    assert_eq!(rig.rows(), 0);
    error
}

fn typed(content_type: &str, body: &[u8]) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_raw(body.to_vec(), content_type)
}

#[test]
fn what_is_not_an_image_is_refused_and_not_stored() {
    block_on(async {
        let page = typed("text/html", PNG);
        assert_eq!(refused(page).await, ImageError::NotAnImage);
        let untyped = typed("application/octet-stream", b"<html>");
        assert_eq!(refused(untyped).await, ImageError::NotAnImage);
    })
    .expect("runtime");
}

#[test]
fn an_untyped_image_is_stored_by_its_signature() {
    scenario!(|api| {
        serve(&api, "/raw", typed("application/octet-stream", PNG)).await;
        let rig = Rig::new(&api);
        rig.images.path(url("/raw")).await.expect("stored");
    });
}

#[test]
fn an_over_size_response_is_too_large_and_not_stored() {
    block_on(async {
        let size = usize::try_from(gatuno_images::MAX_FILE_BYTES).expect("usize");
        let big = typed("image/png", &vec![0; size.saturating_add(1)]);
        assert_eq!(refused(big).await, ImageError::TooLarge);
    })
    .expect("runtime");
}

#[test]
fn a_failed_status_is_a_miss_and_a_closed_port_is_unreachable() {
    scenario!(|api| {
        let rig = Rig::new(&api);
        assert_eq!(rig.images.path(url("/none")).await, Err(ImageError::Miss));
        let closed = "http://127.0.0.1:1/a.png";
        assert_eq!(
            rig.images.path(url(closed)).await,
            Err(ImageError::Unreachable)
        );
    });
}

/// Asks for a cover, another image and a page at `source`, and gives the store.
async fn all_kinds(api: &HttpMock, source: &str) -> Rig {
    let rig = Rig::new(api);
    rig.images.path(cover(BOOK, source)).await.expect("cover");
    rig.images.path(url(source)).await.expect("image");
    for (pace, name) in [(Pace::Free, "free"), (Pace::Limited, "limited")] {
        let page = PageResource {
            resource_id: name.to_owned(),
            source: source.to_owned(),
            pace,
        };
        rig.images.page(page).await.expect("page");
    }
    rig
}

/// `api` got `count` requests for `route`, and none names the user or the device.
async fn plain_requests(api: &HttpMock, (route, count): (&str, usize)) {
    let seen = api.requests_to(route).await;
    assert_eq!(seen.len(), count, "{route}");
    let names = seen.iter().flat_map(|request| request.headers.keys());
    let names: Vec<String> = names.map(ToString::to_string).collect();
    assert!(names.iter().any(|name| name == "referer"));
    for secret in ["authorization", "cookie", "x-device-id"] {
        assert!(!names.iter().any(|name| name == secret), "{secret} sent");
    }
}

#[test]
fn an_image_of_the_server_is_fetched_without_the_session() {
    scenario!(|api| {
        serve(&api, "/a.png", image()).await;
        all_kinds(&api, "/a.png").await;
        plain_requests(&api, ("/a.png", 4)).await;
        all_kinds(&api, &format!("{}/a.png", api.uri())).await;
        plain_requests(&api, ("/a.png", 8)).await;
    });
}

#[test]
fn an_image_of_another_host_is_fetched_without_the_session() {
    scenario!(|api| {
        let other = HttpMock::start().await;
        serve(&other, "/a.png", image()).await;
        all_kinds(&api, &format!("{}/a.png", other.uri())).await;
        plain_requests(&other, ("/a.png", 4)).await;
    });
}

#[test]
fn every_hop_of_a_redirect_is_without_the_session() {
    scenario!(|api| {
        let other = HttpMock::start().await;
        let moved = |target: String| ResponseTemplate::new(302).insert_header("location", target);
        serve(&api, "/first", moved(format!("{}/second", other.uri()))).await;
        serve(&other, "/second", moved(format!("{}/a.png", api.uri()))).await;
        serve(&api, "/a.png", image()).await;
        all_kinds(&api, "/first").await;
        plain_requests(&api, ("/first", 4)).await;
        plain_requests(&other, ("/second", 4)).await;
        plain_requests(&api, ("/a.png", 4)).await;
    });
}

#[test]
fn a_401_for_an_image_is_a_miss_after_one_request() {
    scenario!(|api| {
        serve(&api, "/a.png", ResponseTemplate::new(401)).await;
        let rig = Rig::new(&api);
        let answer = rig.images.path(cover(BOOK, "/a.png")).await;
        assert_eq!(answer, Err(ImageError::Miss));
        assert_eq!(api.requests_without_probe().await.len(), 1);
    });
}

/// Room for two images.
const TWO: u64 = 28;

#[test]
fn the_least_recently_used_unpinned_file_leaves_first() {
    scenario!(|api| {
        assert_eq!(u64::try_from(PNG.len()), Ok(TWO / 2));
        for route in ["/a", "/b", "/c"] {
            serve(&api, route, image()).await;
        }
        let rig = Rig::new(&api).with_cap(TWO);
        let first = rig.images.path(cover(BOOK, "/a")).await.expect("a");
        let second = rig.images.path(cover(OTHER_BOOK, "/b")).await.expect("b");
        rig.images
            .path(cover(BOOK, "/a"))
            .await
            .expect("used again");
        let third = rig.images.path(cover(THIRD_BOOK, "/c")).await.expect("c");
        assert!(first.exists() && third.exists() && !second.exists());
    });
}

#[test]
fn a_pinned_cover_is_neither_evicted_nor_counted() {
    scenario!(|api| {
        for route in ["/a", "/b", "/c"] {
            serve(&api, route, image()).await;
        }
        let rig = Rig::new(&api).with_cap(TWO);
        rig.images
            .pin(&book(BOOK), "download")
            .expect("before the file");
        let pinned = rig.images.path(cover(BOOK, "/a")).await.expect("a");
        let second = rig.images.path(cover(OTHER_BOOK, "/b")).await.expect("b");
        let third = rig.images.path(cover(THIRD_BOOK, "/c")).await.expect("c");
        assert!(pinned.exists() && second.exists() && third.exists());
    });
}

#[test]
fn a_cover_stays_pinned_until_every_owner_unpins_it_also_after_a_restart() {
    scenario!(|api| {
        serve(&api, "/a", image()).await;
        let rig = Rig::new(&api);
        let owned = book(BOOK);
        let file = rig.images.path(cover(BOOK, "/a")).await.expect("a");
        rig.images.pin(&owned, "download").expect("pin");
        rig.images.pin(&owned, "library").expect("pin");
        let images = rig.reopen(&api);
        images.unpin(&owned, "download").expect("unpin");
        assert_eq!(images.remove(&owned), Err(CoverError::Pinned));
        assert!(file.exists());
        images.unpin(&owned, "library").expect("unpin");
        images.remove(&owned).expect("removed");
        images.remove(&owned).expect("nothing left");
        assert!(!file.exists());
        assert_eq!(rig.rows(), 0);
    });
}

#[test]
fn nothing_is_written_outside_the_cover_and_store_directories() {
    scenario!(|api| {
        serve(&api, "/a", image()).await;
        let rig = Rig::new(&api);
        rig.images.path(url("/a")).await.expect("a");
        let entries: Vec<_> = std::fs::read_dir(rig.root())
            .expect("root")
            .flatten()
            .collect();
        assert!(entries.iter().all(|entry| entry.path() == rig.covers()));
        let resource = ImageResource::Url {
            source: "/a".to_owned(),
        };
        assert!(
            rig.images
                .path(resource)
                .await
                .expect("hit")
                .starts_with(rig.covers())
        );
    });
}

fn bad_blocks() -> Vec<u8> {
    let mut bytes = PNG.to_vec();
    bytes[8..].fill(0xA5);
    bytes
}

#[test]
fn a_zeroed_cover_of_the_right_length_is_fetched_again() {
    block_on(async {
        let zeros = vec![0; PNG.len()];
        assert_eq!(asked_again_with(&zeros).await, downloaded_again());
    })
    .expect("runtime");
}

#[test]
fn a_cover_that_does_not_decode_is_fetched_again_once() {
    scenario!(|api| {
        serve(&api, "/c.png", image()).await;
        let rig = Rig::new(&api);
        let wanted = cover(BOOK, "/c.png");
        let first = rig.images.path(wanted.clone()).await.expect("miss");
        leave(&first, &bad_blocks());
        assert_eq!(rig.images.path(wanted.clone()).await, Ok(first.clone()));
        rig.images.image_undecodable(&wanted, &first);
        let again = rig.images.path(wanted.clone()).await.expect("again");
        assert_eq!(std::fs::read(&again).expect("file"), PNG);
        assert_eq!(requests(&api, "/c.png").await, 2);
        leave(&again, &bad_blocks());
        rig.images.image_undecodable(&wanted, &again);
        assert_eq!(rig.images.path(wanted).await, Ok(again));
        assert_eq!(requests(&api, "/c.png").await, 2, "never in a loop");
    });
}

#[test]
fn a_report_for_a_file_that_is_not_the_stored_one_is_ignored() {
    scenario!(|api| {
        serve(&api, "/c.png", image()).await;
        let rig = Rig::new(&api);
        let wanted = cover(BOOK, "/c.png");
        let first = rig.images.path(wanted.clone()).await.expect("miss");
        let stale = first.with_file_name("gone");
        rig.images.image_undecodable(&wanted, &stale);
        assert_eq!(rig.images.path(wanted.clone()).await, Ok(first.clone()));
        assert_eq!(requests(&api, "/c.png").await, 1);
        rig.images.image_undecodable(&wanted, &first);
        rig.images.path(wanted).await.expect("again");
        assert_eq!(requests(&api, "/c.png").await, 2, "the chance was kept");
    });
}

#[test]
fn a_report_for_a_key_with_no_row_does_not_spend_the_chance() {
    scenario!(|api| {
        serve(&api, "/c.png", image()).await;
        let rig = Rig::new(&api);
        let wanted = cover(BOOK, "/c.png");
        let first = rig.images.path(wanted.clone()).await.expect("miss");
        rig.images.remove(&book(BOOK)).expect("remove");
        rig.images.image_undecodable(&wanted, &first);
        let second = rig.images.path(wanted.clone()).await.expect("again");
        leave(&second, &bad_blocks());
        rig.images.image_undecodable(&wanted, &second);
        rig.images.path(wanted).await.expect("third");
        assert_eq!(requests(&api, "/c.png").await, 3);
    });
}

#[test]
fn a_pinned_cover_that_does_not_decode_stays_pinned_and_is_fetched_again() {
    scenario!(|api| {
        serve(&api, "/c.png", image()).await;
        let rig = Rig::new(&api);
        let owned = book(BOOK);
        rig.images.pin(&owned, "download").expect("pin");
        let wanted = cover(BOOK, "/c.png");
        let first = rig.images.path(wanted.clone()).await.expect("miss");
        leave(&first, &bad_blocks());
        rig.images.image_undecodable(&wanted, &first);
        assert_eq!(rig.rows(), 0, "the bad file is gone at once");
        let again = rig.images.path(wanted).await.expect("again");
        assert_eq!(std::fs::read(&again).expect("file"), PNG);
        assert_eq!(rig.files(), vec![again]);
        assert_eq!(rig.images.remove(&owned), Err(CoverError::Pinned));
    });
}

#[test]
fn the_total_follows_a_cover_dropped_as_undecodable() {
    scenario!(|api| {
        serve(&api, "/c.png", image()).await;
        let rig = Rig::new(&api);
        let wanted = cover(BOOK, "/c.png");
        let first = rig.images.path(wanted.clone()).await.expect("miss");
        rig.images.image_undecodable(&wanted, &first);
        let total: i64 = rig
            .database
            .connection()
            .query_row(
                "SELECT bytes FROM image_totals WHERE store = 'image_files'",
                [],
                |row| row.get(0),
            )
            .expect("total");
        assert_eq!(total, 0);
        assert_eq!(rig.rows(), 0);
    });
}

#[test]
fn a_short_file_of_zeros_is_fetched_again() {
    scenario!(|api| {
        serve(&api, "/c.png", image()).await;
        let rig = Rig::new(&api);
        let wanted = cover(BOOK, "/c.png");
        let first = rig.images.path(wanted.clone()).await.expect("miss");
        leave(&first, &[0; 5]);
        rig.database
            .connection()
            .execute("UPDATE image_files SET bytes = 5", [])
            .expect("row");
        let again = rig.images.path(wanted).await.expect("again");
        assert_eq!(std::fs::read(&again).expect("file"), PNG);
    });
}
