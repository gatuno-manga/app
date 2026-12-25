//! Cover pinning and the eviction of the start: a book of 89 days stays, one of 90 days leaves
//! with its cover, a pinned cover keeps its book whatever its age until every owner has
//! unpinned it, and the pins survive a restart. The real `gatuno-images` runs on a temporary
//! directory, over the store of the books; the test gives the current time.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use gatuno_content::{Content, Covers};
use gatuno_core::{BookId, UserId};
use gatuno_images::{Directories, ImageResource, Images};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, block_on};

use common::{AKIRA, BERSERK, book_id, details_json, fixture, get, parts, serve, server, taken};

/// The first bytes of a PNG file.
const PNG: [u8; 16] = [
    0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
];

/// One start of the app over a directory: the store, the images and the two objects.
struct Start {
    database: Arc<Database>,
    images: Arc<Images>,
    content: Content,
    covers: Covers,
}

/// The seconds since the epoch of `days` before `now`.
fn ago(now: SystemTime, days: u32) -> i64 {
    let since = now.duration_since(UNIX_EPOCH).unwrap_or_default();
    let aged = since.saturating_sub(Duration::from_hours(24).saturating_mul(days));
    i64::try_from(aged.as_secs()).unwrap_or(i64::MAX)
}

/// A server with `AKIRA` and `BERSERK` and their covers.
async fn api() -> HttpMock {
    let api = server().await;
    for (book, title) in [(AKIRA, "Akira"), (BERSERK, "Berserk")] {
        let json = fixture(book, title, ("manga", 1988, &[]));
        serve(
            &api,
            get(&format!("/books/{book}")),
            taken(&details_json(&json)),
        )
        .await;
        let cover = ResponseTemplate::new(200)
            .insert_header("content-type", "image/png")
            .set_body_bytes(PNG.to_vec());
        serve(&api, get(&format!("/cover/{book}.png")), cover).await;
    }
    api
}

/// Opens the store of `root` and builds the objects over it, as a start of the app does.
fn start(root: &Path, server: &str) -> Start {
    let sets = [Images::set(), Content::set()];
    let database = Arc::new(Database::open(&root.join("store"), &sets).expect("store"));
    let (session, http) = parts(server);
    let directories = Directories {
        covers: root.join("covers"),
        pages: root.join("pages"),
    };
    let images = Arc::new(Images::build(
        directories,
        Arc::clone(&database),
        Arc::clone(&http),
    ));
    let content = Content::build(gatuno_content::Wiring {
        database: Arc::clone(&database),
        session,
        http,
        settings: common::settings(gatuno_preferences::SensitiveContent::Shown),
    });
    let covers = Covers::build(Arc::clone(&database), Arc::clone(&images));
    Start {
        database,
        images,
        content,
        covers,
    }
}

impl Start {
    /// Caches the book and its cover; the path of the cover file.
    async fn fetch(&self, api: &HttpMock, book: &str) -> PathBuf {
        self.content
            .book_details(&book_id(book))
            .await
            .expect("book");
        let source = format!("{}/cover/{book}.png", api.uri());
        let cover = ImageResource::Cover {
            book_id: book_id(book),
            source,
        };
        self.images.path(cover).await.expect("cover")
    }

    /// Makes the row of the book last read or written at `moment`, in seconds.
    fn age(&self, book: &str, moment: i64) {
        let connection = self.database.connection();
        let changed = connection.execute(
            "UPDATE content_books SET last_accessed_at = ?1 WHERE id = ?2 AND owner = 'guest'",
            (moment, book),
        );
        drop(connection);
        assert_eq!(changed.expect("update"), 1);
    }

    /// Whether the store holds the row of the book. It does not read it, which would count.
    fn has_row(&self, book: &str) -> bool {
        let connection = self.database.connection();
        let count = connection.query_row(
            "SELECT COUNT(*) FROM content_books WHERE id = ?1",
            [book],
            |found| found.get::<_, i64>(0),
        );
        drop(connection);
        count.expect("count") == 1
    }

    fn pin(&self, book: &str, owner: &str) {
        self.covers.pin(&book_id(book), owner).expect("pin");
    }

    fn unpin(&self, book: &str, owner: &str) {
        self.covers.unpin(&book_id(book), owner).expect("unpin");
    }
}

#[test]
fn a_book_of_89_days_stays_and_one_of_90_days_leaves_with_its_cover() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let start = start(root.path(), &api.uri());
        let young = start.fetch(&api, AKIRA).await;
        let old = start.fetch(&api, BERSERK).await;
        let now = SystemTime::now();
        start.age(AKIRA, ago(now, 89));
        start.age(BERSERK, ago(now, 90));

        assert_eq!(start.covers.evict_stale(now).expect("evict"), 1);

        assert!(start.has_row(AKIRA) && young.exists());
        assert!(!start.has_row(BERSERK) && !old.exists());
    })
    .expect("runtime");
}

#[test]
fn a_pinned_book_of_90_days_stays_until_it_is_unpinned() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let start = start(root.path(), &api.uri());
        let cover = start.fetch(&api, AKIRA).await;
        let now = SystemTime::now();
        start.age(AKIRA, ago(now, 400));
        start.pin(AKIRA, "download");

        assert_eq!(start.covers.evict_stale(now).expect("evict"), 0);
        assert!(start.has_row(AKIRA) && cover.exists());

        start.unpin(AKIRA, "download");
        assert_eq!(start.covers.evict_stale(now).expect("evict"), 1);
        assert!(!start.has_row(AKIRA) && !cover.exists());
    })
    .expect("runtime");
}

#[test]
fn a_cover_stays_pinned_until_every_owner_has_unpinned_it() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let start = start(root.path(), &api.uri());
        let cover = start.fetch(&api, AKIRA).await;
        let now = SystemTime::now();
        start.age(AKIRA, ago(now, 90));
        start.pin(AKIRA, "download");
        start.pin(AKIRA, "library");

        start.unpin(AKIRA, "download");
        assert_eq!(start.covers.evict_stale(now).expect("evict"), 0);
        assert!(start.has_row(AKIRA) && cover.exists());

        start.unpin(AKIRA, "library");
        assert_eq!(start.covers.evict_stale(now).expect("evict"), 1);
        assert!(!start.has_row(AKIRA) && !cover.exists());
    })
    .expect("runtime");
}

#[test]
fn a_pin_survives_a_restart() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let first = start(root.path(), &api.uri());
        let cover = first.fetch(&api, AKIRA).await;
        let now = SystemTime::now();
        first.age(AKIRA, ago(now, 120));
        first.pin(AKIRA, "download");
        drop(first);

        let second = start(root.path(), &api.uri());
        assert_eq!(second.covers.evict_stale(now).expect("evict"), 0);
        assert!(second.has_row(AKIRA) && cover.exists());
    })
    .expect("runtime");
}

#[test]
fn a_book_fetched_again_after_its_eviction_keeps_its_row_and_cover() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let start = start(root.path(), &api.uri());
        start.fetch(&api, AKIRA).await;
        let now = SystemTime::now();
        start.age(AKIRA, ago(now, 91));
        assert_eq!(start.covers.evict_stale(now).expect("evict"), 1);

        let cover = start.fetch(&api, AKIRA).await;
        assert_eq!(start.covers.evict_stale(now).expect("evict"), 0);

        assert!(start.has_row(AKIRA) && cover.exists());
        let again: BookId = book_id(AKIRA);
        assert!(start.content.book(&again).expect("read").is_some());
    })
    .expect("runtime");
}

impl Start {
    /// Gives the book a chapter with a manifest and one page, written straight into the tables.
    fn add_chapter(&self, book: &str, chapter: &str) {
        let connection = self.database.connection();
        let sql = "INSERT INTO content_chapters (owner, id, book_id, chapter_index, language_code, \
                       content_type, cached_at, last_accessed_at) VALUES ('guest', ?1, ?2, 1, 'en', 'image', 0, 0); \
                   INSERT INTO content_manifests (owner, chapter_id, kind, cached_at) VALUES ('guest', ?1, 'image', 0); \
                   INSERT INTO content_manifest_pages (owner, chapter_id, position, page_index, url) \
                       VALUES ('guest', ?1, 0, 0, 'https://cdn.example/p.webp');";
        let added = connection.execute_batch(
            &sql.replace("?1", &format!("'{chapter}'"))
                .replace("?2", &format!("'{book}'")),
        );
        drop(connection);
        added.expect("chapter");
    }

    /// The rows of the chapter in its table, its manifest and its manifest pages.
    fn rows(&self, chapter: &str) -> [i64; 3] {
        let sqls = [
            "SELECT COUNT(*) FROM content_chapters WHERE id = ?1",
            "SELECT COUNT(*) FROM content_manifests WHERE chapter_id = ?1",
            "SELECT COUNT(*) FROM content_manifest_pages WHERE chapter_id = ?1",
        ];
        let connection = self.database.connection();
        let count = |sql: &str| connection.query_row(sql, [chapter], |row| row.get::<_, i64>(0));
        let found = sqls.map(|sql| count(sql).expect("count"));
        drop(connection);
        found
    }
}

#[test]
fn an_evicted_book_takes_its_chapters_manifests_and_pages_with_it() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let start = start(root.path(), &api.uri());
        start.fetch(&api, AKIRA).await;
        start.fetch(&api, BERSERK).await;
        start.add_chapter(AKIRA, "chapter-old");
        start.add_chapter(BERSERK, "chapter-new");
        let now = SystemTime::now();
        start.age(AKIRA, ago(now, 90));
        start.age(BERSERK, ago(now, 89));

        assert_eq!(start.covers.evict_stale(now).expect("evict"), 1);

        assert_eq!(start.rows("chapter-old"), [0, 0, 0]);
        assert_eq!(start.rows("chapter-new"), [1, 1, 1]);
    })
    .expect("runtime");
}

/// Adds a chapter row to the book; it goes with the book through its foreign key.
fn add_chapter(start: &Start, book: &str, chapter: &str) {
    let connection = start.database.connection();
    let added = connection.execute(
        "INSERT INTO content_chapters (owner, id, book_id, chapter_index, language_code, \
         content_type, cached_at, last_accessed_at) VALUES ('guest', ?1, ?2, 1, 'en', 'image', 0, 0)",
        (chapter, book),
    );
    drop(connection);
    assert_eq!(added.expect("chapter"), 1);
}

fn chapter_rows(start: &Start) -> i64 {
    let connection = start.database.connection();
    let count = connection.query_row("SELECT COUNT(*) FROM content_chapters", [], |found| {
        found.get::<_, i64>(0)
    });
    drop(connection);
    count.expect("count")
}

/// A user who signed in after the guest whose books the tests cache.
fn someone() -> UserId {
    UserId::new("223e4567-e89b-12d3-a456-426614174000").expect("id")
}

#[test]
fn clearing_the_unreferenced_removes_the_books_nothing_pins_with_their_chapters() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let start = start(root.path(), &api.uri());
        let saved = start.fetch(&api, AKIRA).await;
        let private = start.fetch(&api, BERSERK).await;
        add_chapter(&start, AKIRA, "c1");
        add_chapter(&start, BERSERK, "c2");
        start.pin(AKIRA, "download");

        assert_eq!(
            start
                .covers
                .clear_unreferenced(Some(&someone()))
                .expect("clear"),
            1
        );

        assert!(start.has_row(AKIRA) && saved.exists());
        assert!(!start.has_row(BERSERK) && !private.exists());
        assert_eq!(chapter_rows(&start), 1);
    })
    .expect("runtime");
}

#[test]
fn a_book_that_cannot_be_removed_makes_the_clearing_fail_and_the_others_leave() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let start = start(root.path(), &api.uri());
        start.fetch(&api, AKIRA).await;
        start.fetch(&api, BERSERK).await;
        let guard = format!(
            "CREATE TRIGGER keep BEFORE DELETE ON content_books WHEN OLD.id = '{AKIRA}' \
             BEGIN SELECT RAISE(ABORT, 'no'); END;"
        );
        let guarded = start.database.connection().execute_batch(&guard);
        guarded.expect("trigger");

        assert!(start.covers.clear_unreferenced(Some(&someone())).is_err());

        assert!(start.has_row(AKIRA) && !start.has_row(BERSERK));
        // The eviction of the start goes on: the book is tried again at the next one.
        assert_eq!(start.covers.evict_stale(SystemTime::now()), Ok(0));
    })
    .expect("runtime");
}

#[test]
fn a_book_one_user_left_and_another_reads_stays_with_its_cover() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let start = start(root.path(), &api.uri());
        let cover = start.fetch(&api, AKIRA).await;
        let now = SystemTime::now();
        let other = start.database.connection().execute(
            "INSERT INTO content_books (owner, id, title, title_folded, cached_at, \
             last_accessed_at) VALUES ('another', ?1, 'Akira', 'akira', 0, ?2)",
            (AKIRA, ago(now, 100)),
        );
        assert_eq!(other.expect("row"), 1);

        assert_eq!(start.covers.evict_stale(now).expect("evict"), 0);
        assert!(cover.exists());

        start.age(AKIRA, ago(now, 90));
        assert_eq!(start.covers.evict_stale(now).expect("evict"), 1);
        assert!(!start.has_row(AKIRA) && !cover.exists());
    })
    .expect("runtime");
}

#[test]
fn clearing_the_unreferenced_spares_the_books_of_the_user_of_the_session() {
    block_on(async {
        let (api, root) = (api().await, tempfile::tempdir().expect("dir"));
        let start = start(root.path(), &api.uri());
        let shared = start.fetch(&api, AKIRA).await;
        let own = start.fetch(&api, BERSERK).await;
        let left = start.database.connection().execute(
            "INSERT INTO content_books (owner, id, title, title_folded, cached_at, \
             last_accessed_at) VALUES ('left', ?1, 'Akira', 'akira', 0, 0)",
            [AKIRA],
        );
        assert_eq!(left.expect("row"), 1);

        assert_eq!(start.covers.clear_unreferenced(None).expect("clear"), 1);

        let connection = start.database.connection();
        let count = "SELECT COUNT(*) FROM content_books WHERE owner = 'left'";
        let of_left: i64 = connection
            .query_row(count, [], |row| row.get(0))
            .expect("count");
        drop(connection);
        assert_eq!(of_left, 0);
        assert!(start.has_row(AKIRA) && start.has_row(BERSERK) && own.exists());
        // The cover was of both; the one who stays downloads it again.
        assert!(!shared.exists());
    })
    .expect("runtime");
}
