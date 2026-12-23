//! What a hit and an eviction read (#668): the plans `SQLite` gives the statements of the
//! index, the running total the eviction trusts, and the upgrade of a store of the schema
//! before them.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicU64;

use gatuno_core::{BookId, ServerAddress, ServerOrigin};
use gatuno_http::{Config, Http, Reachability, ReplyFuture, SentRequest, WireResponse};
use gatuno_images::index::statements;
use gatuno_images::{Directories, ImageResource, Images, PageResource};
use gatuno_store::rusqlite::Connection;
use gatuno_store::{DATABASE_FILE, Database, MigrationSet, Migrations, Tier, snapshot};
use gatuno_testkit::{TempSqlite, block_on, in_memory_store, signed_in_session};
use http::header::CONTENT_TYPE;
use http::{HeaderMap, HeaderValue, StatusCode};
use tempfile::TempDir;

use common::PNG;

const BOOK: &str = "123e4567-e89b-12d3-a456-426614174000";
const OTHER_BOOK: &str = "223e4567-e89b-12d3-a456-426614174000";
const THIRD_BOOK: &str = "323e4567-e89b-12d3-a456-426614174000";

/// The tables of the two stores.
const TABLES: [&str; 2] = ["image_files", "page_files"];

/// Room for two images.
const TWO: u64 = 28;

/// The plan of each statement of `table`, as `SQLite` words it. Every line that reads the
/// table is a `SEARCH`, but the eviction, which is a `SCAN` in the order of the recency index
/// that the index stops at the first file to keep. No line sorts, and none is a `SCAN` of the
/// table itself. `image_pins` alone is read whole, by the sum of the pinned files.
fn expected(table: &str) -> Plans {
    [by_key(table), recency(table), eviction(table)].concat()
}

type Plans = Vec<(&'static str, Vec<String>)>;

fn by_key(table: &str) -> Plans {
    let index = format!("sqlite_autoindex_{table}_1 (key=?)");
    let row = format!("SEARCH {table} USING INDEX {index}");
    let covered = format!("SEARCH {table} USING COVERING INDEX {index}");
    vec![
        ("row of a key", vec![row.clone()]),
        ("entry of a key", vec![row.clone()]),
        ("id of a key", vec![covered]),
        ("delete by key", vec![row]),
    ]
}

fn by_id(table: &str) -> String {
    format!("SEARCH {table} USING INTEGER PRIMARY KEY (rowid=?)")
}

fn recency(table: &str) -> Plans {
    let subquery = "SCALAR SUBQUERY 1".to_owned();
    let newest = format!("SEARCH {table} USING COVERING INDEX {table}_used");
    let constant = "SCAN CONSTANT ROW".to_owned();
    vec![
        (
            "touch",
            vec![by_id(table), subquery.clone(), newest.clone()],
        ),
        ("next use", vec![constant, subquery, newest]),
    ]
}

fn eviction(table: &str) -> Plans {
    let pinned = [
        format!("SEARCH {table} USING INDEX sqlite_autoindex_{table}_1 (key=?)"),
        "LIST SUBQUERY 1".to_owned(),
        "SCAN image_pins".to_owned(),
    ];
    let oldest = [
        format!("SCAN {table} USING INDEX {table}_used"),
        "CORRELATED SCALAR SUBQUERY 1".to_owned(),
        "SEARCH image_pins USING COVERING INDEX sqlite_autoindex_image_pins_1 (key=?)".to_owned(),
    ];
    vec![
        (
            "total",
            vec!["SEARCH image_totals USING PRIMARY KEY (store=?)".to_owned()],
        ),
        ("pinned bytes", pinned.to_vec()),
        ("oldest unpinned", oldest.to_vec()),
        ("delete by id", vec![by_id(table)]),
    ]
}

/// The lines of the plan of `sql`, whose parameters need no value to be planned.
fn plan(connection: &Connection, sql: &str) -> Vec<String> {
    let mut statement = connection
        .prepare(&format!("EXPLAIN QUERY PLAN {sql}"))
        .expect("planned");
    let mut rows = statement.raw_query();
    let mut lines = Vec::new();
    while let Some(row) = rows.next().expect("step") {
        lines.push(row.get(3).expect("detail"));
    }
    lines
}

fn plans(connection: &Connection, table: &str) -> Plans {
    statements(table)
        .into_iter()
        .map(|(name, sql)| (name, plan(connection, &sql)))
        .collect()
}

#[test]
fn no_statement_of_a_hit_or_of_an_eviction_reads_the_whole_table() {
    let database = in_memory_store(&[Images::set()]).expect("store");
    assert_plans(&database.connection());
}

fn assert_plans(connection: &Connection) {
    for table in TABLES {
        assert_eq!(plans(connection, table), expected(table));
    }
}

/// With the recency index gone, the plans are those of the schema before it: the test above
/// fails when a statement falls back to them.
#[test]
fn without_the_recency_index_the_maximum_and_the_eviction_read_the_whole_table() {
    let database = in_memory_store(&[Images::set()]).expect("store");
    let found = plans_without_the_index(&database.connection());
    let lines = |name: &str| {
        let plan = found.iter().find(|(statement, _)| *statement == name);
        plan.expect("statement").1.clone()
    };
    // `SQLite` words the maximum of a column with no index as a `SEARCH` that names none: it
    // reads every row. That is why the test above compares whole lines.
    assert!(lines("touch").contains(&"SEARCH image_files".to_owned()));
    assert!(lines("oldest unpinned").contains(&"USE TEMP B-TREE FOR ORDER BY".to_owned()));
}

fn plans_without_the_index(connection: &Connection) -> Plans {
    connection
        .execute_batch("DROP INDEX image_files_used")
        .expect("dropped");
    plans(connection, "image_files")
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
fn scripted() -> Arc<Http> {
    let origin = ServerOrigin::new("https://gatuno.example").expect("origin");
    let session = signed_in_session(&origin).expect("session");
    let server = ServerAddress::new("https://gatuno.example").expect("address");
    let config = Config::new(session, Some(server), "device-1");
    let reachable = Reachability::Reachable;
    Arc::new(Http::with_reachability(
        config,
        reachable,
        |_: SentRequest| png(),
    ))
}

fn directories(root: &Path) -> Directories {
    Directories {
        covers: root.join("covers"),
        pages: root.join("pages"),
    }
}

/// A cover store and a page cache that each have room for two images. It needs a runtime.
fn room_for_two(root: &Path, database: Arc<Database>) -> Images {
    // More free space than the ceiling, so the ceiling is the bound of the page cache.
    let free = Arc::new(AtomicU64::new(u64::MAX));
    Images::build(directories(root), database, scripted())
        .with_cap(TWO)
        .with_page_bound(TWO, free)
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

fn page(name: &str) -> PageResource {
    PageResource {
        resource_id: name.to_owned(),
        source: format!("/p/{name}"),
    }
}

async fn fetch_pages(images: &Images, names: &[&str]) {
    for name in names {
        images.page(page(name)).await.expect("page");
    }
}

/// Pins the cover of a book, then stores it.
async fn fetch_pinned(images: &Images, uuid: &str, source: &str) {
    images.pin(&book(uuid), "download").expect("pin");
    images.path(cover(uuid, source)).await.expect("pinned");
}

/// Stores images that are no covers, so nothing pins them.
async fn fetch_urls(images: &Images, sources: &[&str]) {
    for source in sources {
        let unpinned = ImageResource::Url {
            source: (*source).to_owned(),
        };
        images.path(unpinned).await.expect("unpinned");
    }
}

fn number(connection: &Connection, sql: &str) -> i64 {
    connection
        .query_row(sql, [], |row| row.get(0))
        .expect("number")
}

/// The running total of `table`, and the bytes its rows have together.
fn total_and_sum(database: &Database, table: &str) -> (i64, i64) {
    let connection = database.connection();
    let total = format!("SELECT bytes FROM image_totals WHERE store = '{table}'");
    let sum = format!("SELECT COALESCE(SUM(bytes), 0) FROM {table}");
    (number(&connection, &total), number(&connection, &sum))
}

fn sources(database: &Database, table: &str) -> Vec<String> {
    sources_of(&database.connection(), table)
}

fn sources_of(connection: &Connection, table: &str) -> Vec<String> {
    let mut statement = connection
        .prepare(&format!("SELECT source FROM {table} ORDER BY source"))
        .expect("prepared");
    let rows = statement.query_map([], |row| row.get(0)).expect("query");
    rows.collect::<Result<_, _>>().expect("sources")
}

fn one() -> i64 {
    i64::try_from(PNG.len()).expect("small")
}

#[test]
fn the_total_follows_every_write_replacement_eviction_and_removal() {
    block_on(async {
        let root = TempDir::new().expect("directory");
        let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
        let images = room_for_two(root.path(), Arc::clone(&database));
        let covers = || total_and_sum(&database, "image_files");
        assert_eq!(covers(), (0, 0));

        images.path(cover(BOOK, "/a")).await.expect("a");
        assert_eq!(covers(), (one(), one()));
        images.path(cover(BOOK, "/b")).await.expect("replaced");
        assert_eq!(covers(), (one(), one()));
        images.path(cover(OTHER_BOOK, "/c")).await.expect("c");
        images.path(cover(THIRD_BOOK, "/d")).await.expect("evicts");
        assert_eq!(covers(), (2 * one(), 2 * one()));
        images.remove(&book(THIRD_BOOK)).expect("removed");
        assert_eq!(covers(), (one(), one()));

        fetch_pages(&images, &["1", "2", "3"]).await;
        let pages = total_and_sum(&database, "page_files");
        assert_eq!(pages, (2 * one(), 2 * one()));
        assert_eq!(covers(), (one(), one()));
    })
    .expect("runtime");
}

#[test]
fn a_hit_changes_no_total() {
    block_on(async {
        let root = TempDir::new().expect("directory");
        let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
        let images = room_for_two(root.path(), Arc::clone(&database));
        images.path(cover(BOOK, "/a")).await.expect("a");
        images.path(cover(BOOK, "/a")).await.expect("hit");
        assert_eq!(total_and_sum(&database, "image_files"), (one(), one()));
    })
    .expect("runtime");
}

#[test]
fn an_unpin_evicts_the_oldest_of_what_the_bound_no_longer_holds() {
    block_on(async {
        let root = TempDir::new().expect("directory");
        let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
        let images = room_for_two(root.path(), Arc::clone(&database));
        images.pin(&book(BOOK), "download").expect("pin");
        let pinned = images.path(cover(BOOK, "/a")).await.expect("a");
        let second = images.path(cover(OTHER_BOOK, "/b")).await.expect("b");
        let third = images.path(cover(THIRD_BOOK, "/c")).await.expect("c");
        assert!(pinned.exists() && second.exists() && third.exists());

        images.unpin(&book(BOOK), "download").expect("unpin");

        assert!(!pinned.exists() && second.exists() && third.exists());
        assert_eq!(sources(&database, "image_files"), ["/b", "/c"]);
    })
    .expect("runtime");
}

#[test]
fn pinned_files_older_than_every_other_are_passed_over() {
    block_on(async {
        let root = TempDir::new().expect("directory");
        let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
        let images = room_for_two(root.path(), Arc::clone(&database));
        fetch_pinned(&images, BOOK, "/a").await;
        fetch_pinned(&images, OTHER_BOOK, "/b").await;
        fetch_urls(&images, &["/c", "/d", "/e"]).await;
        assert_eq!(sources(&database, "image_files"), ["/a", "/b", "/d", "/e"]);
    })
    .expect("runtime");
}

/// The schema of the set at version 2, the one before the recency index and the totals, as
/// `snapshot::render` writes it.
const VERSION_TWO: &str = "-- set gatuno-images 2\n\
    CREATE TABLE image_files (\
    id INTEGER PRIMARY KEY AUTOINCREMENT, \
    key TEXT NOT NULL UNIQUE, \
    source TEXT NOT NULL, \
    bytes INTEGER NOT NULL, \
    used INTEGER NOT NULL);\n\
    CREATE TABLE image_pins (\
    key TEXT NOT NULL, \
    owner TEXT NOT NULL, \
    PRIMARY KEY (key, owner));\n\
    CREATE TABLE page_files (\
    id INTEGER PRIMARY KEY AUTOINCREMENT, \
    key TEXT NOT NULL UNIQUE, \
    source TEXT NOT NULL, \
    bytes INTEGER NOT NULL, \
    used INTEGER NOT NULL);\n";

/// The rows of a store of version 2. The oldest cover is pinned, and the pages were used in
/// the reverse of the order of their ids.
const VERSION_TWO_ROWS: &str = "\
    INSERT INTO image_files (id, key, source, bytes, used) VALUES \
        (1, 'cover:123e4567-e89b-12d3-a456-426614174000', '/a', 14, 2), \
        (2, 'cover:223e4567-e89b-12d3-a456-426614174000', '/b', 14, 1), \
        (3, 'url:/old', '/old', 14, 3); \
    INSERT INTO image_pins (key, owner) VALUES \
        ('cover:223e4567-e89b-12d3-a456-426614174000', 'download'); \
    INSERT INTO page_files (id, key, source, bytes, used) VALUES \
        (1, 'first', '/p/first', 14, 5), \
        (2, 'second', '/p/second', 14, 4);";

/// The steps of the set up to version 2.
fn released() -> MigrationSet {
    let steps = Images::set().migrations();
    let count = steps.iter().filter(|step| step.version <= 2).count();
    let steps = steps.get(..count).expect("the first steps");
    MigrationSet::new("gatuno-images", Tier::Capability, steps)
}

#[test]
fn the_schema_of_version_two_is_what_its_steps_produce() {
    assert_eq!(
        snapshot::render(&[released()]).expect("render"),
        VERSION_TWO
    );
}

/// A store file as version 2 left it, with rows and their files.
fn version_two_store(store: &Path, root: &Path) {
    snapshot::restore(store, VERSION_TWO).expect("restored");
    let old = Connection::open(store.join(DATABASE_FILE)).expect("opened");
    old.execute_batch(VERSION_TWO_ROWS).expect("rows");
    let Directories { covers, pages } = directories(root);
    write_files(&covers, &["1", "2", "3"]);
    write_files(&pages, &["1", "2"]);
}

fn write_files(directory: &Path, names: &[&str]) {
    std::fs::create_dir_all(directory).expect("directory");
    for name in names {
        std::fs::write(directory.join(name), PNG).expect("file");
    }
}

#[test]
fn a_store_of_version_two_gets_its_totals_and_keeps_its_recency_order() {
    block_on(async {
        let temp = TempSqlite::new().expect("directory");
        let (store, root) = (temp.dir().join("store"), temp.dir().join("files"));
        version_two_store(&store, &root);

        let database = Arc::new(Database::open(&store, &[Images::set()]).expect("migrated"));

        assert_eq!(database.version("gatuno-images").expect("version"), Some(3));
        assert_eq!(total_and_sum(&database, "image_files"), (42, 42));
        assert_eq!(total_and_sum(&database, "page_files"), (28, 28));
        assert_plans(&database.connection());

        let images = room_for_two(&root, Arc::clone(&database));
        let kept = images.path(cover(BOOK, "/a")).await.expect("hit");
        assert_eq!(kept, root.join("covers").join("1"));
        // `/b` is the oldest and pinned; `/old` is the oldest of the others since the hit.
        images.path(cover(THIRD_BOOK, "/c")).await.expect("c");
        assert_eq!(sources(&database, "image_files"), ["/a", "/b", "/c"]);
        assert_eq!(total_and_sum(&database, "image_files"), (42, 42));

        images.page(page("third")).await.expect("page");
        assert_eq!(sources(&database, "page_files"), ["/p/first", "/p/third"]);
        assert_eq!(total_and_sum(&database, "page_files"), (28, 28));
    })
    .expect("runtime");
}
