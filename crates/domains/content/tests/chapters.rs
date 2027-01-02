//! A book's chapter list and a chapter's manifest: network first and cached, the cache when
//! offline, the typed offline miss for a list never opened (the chapter half of `BOOK-O7`), a
//! manifest of each chapter kind, and the read API with no network call.
//!
//! The bodies are what `GET /books/:id/chapters` and `GET /chapters/:id` send, read from
//! gatuno-manga/api at 1bddf0d48a1db8288c8bfcd128ac03ac799d8cee
//! (`book-chapters-cursor-page.dto.ts`, `ChapterService.getChapter`).

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::sync::Arc;

use gatuno_content::{
    ChapterContent, ChapterKind, ChapterPage, ChapterQuery, Content, ContentError, DocumentFormat,
    Loaded, Manifest, Order, Origin, ScrapingStatus, TextFormat, Unfinished,
};
use gatuno_core::{ChapterId, ErrorCode};
use gatuno_store::Database;
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{block_on, recorded_first, recorded_with};
use serde_json::{Value, json};

use common::{
    AKIRA, BERSERK, book_id, closed_port, get, received, requests, serve, server, started, store,
    taken,
};

const ONE: &str = "c0000000-0000-4000-8000-000000000001";
const TWO: &str = "c0000000-0000-4000-8000-000000000002";
const THREE: &str = "c0000000-0000-4000-8000-000000000003";
const DOC: &str = "c0000000-0000-4000-8000-0000000000d0";
const PROCESSING: &str = "c0000000-0000-4000-8000-0000000000e0";
const GONE: &str = "c0000000-0000-4000-8000-0000000000ff";
/// The cursor after the second chapter of the list, as `chapter-list-cursor.ts` writes it:
/// base64url of `{"order":"ASC","languageFilter":null,"index":2,"languageCode":"pt-BR",
/// "id":"c0000000-0000-4000-8000-000000000002"}`.
const AFTER_TWO: &str = "eyJvcmRlciI6IkFTQyIsImxhbmd1YWdlRmlsdGVyIjpudWxsLCJpbmRleCI6Miw\
ibGFuZ3VhZ2VDb2RlIjoicHQtQlIiLCJpZCI6ImMwMDAwMDAwLTAwMDAtNDAwMC04MDAwLTAwMDAwMDAwMDAwMiJ9";

/// The content object over `database` with the book `AKIRA` cached: a chapter is cached with its
/// book, so the book is fetched first.
async fn opened(api: &gatuno_testkit::HttpMock, database: &Arc<Database>) -> Content {
    let akira = common::fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    let route = format!("/books/{AKIRA}");
    serve(api, get(&route), taken(&common::details_json(&akira))).await;
    let content = started(&api.uri(), database);
    content.book_details(&book_id(AKIRA)).await.expect("book");
    content
}

fn chapter_id(text: &str) -> ChapterId {
    ChapterId::new(text).expect("id")
}

/// A chapter of the list, as `BookChapterCursorItemDto` has it.
fn item(chapter: &str, index: f64, kind: &str) -> Value {
    recorded_first(
        "chapters",
        &json!({"id": chapter, "title": format!("Chapter {index}"), "index": index,
           "languageCode": "pt-BR", "contentType": kind, "scrapingStatus": "ready"}),
    )
    .expect("recorded")
}

/// A page of the list: `BookChaptersCursorPageDto`.
fn page_body(data: &[Value], next: Option<&str>) -> Value {
    recorded_with(
        "chapters",
        &json!({"data": data, "nextCursor": next, "hasNextPage": next.is_some(),
           "availableLanguages": ["pt-BR"]}),
    )
    .expect("recorded")
}

/// The list of `AKIRA`: three chapters in two pages of two, cursors as the api writes them.
async fn serve_list(api: &gatuno_testkit::HttpMock) {
    let route = format!("/books/{AKIRA}/chapters");
    let first = page_body(
        &[item(ONE, 1.0, "image"), item(TWO, 2.0, "image")],
        Some(AFTER_TWO),
    );
    let last = page_body(&[item(THREE, 3.0, "text")], None);
    // The one that asks for the cursor goes first: the first mock that matches answers.
    let second = gatuno_testkit::wiremock::matchers::query_param("cursor", AFTER_TWO);
    serve(api, get(&route).and(second), taken(&last)).await;
    serve(api, get(&route), taken(&first)).await;
}

fn first_query() -> ChapterQuery {
    let mut query = ChapterQuery::new(book_id(AKIRA));
    query.limit = 2;
    query
}

/// An image chapter with two pages, sorted the other way in the body to show the order is kept.
fn images_body() -> Value {
    recorded_with("chapter-images", &json!({"id": ONE, "bookId": AKIRA, "bookTitle": "Akira", "title": "Chapter 1", "index": "1.00000",
           "languageCode": "pt-BR", "contentType": "image", "scrapingStatus": "ready",
           "next": TWO, "totalChapters": 3, "pages": [
        {"id": 2, "index": 1, "path": "https://cdn.example/p2.webp",
         "metadata": {"width": 800, "height": 1200, "sizeBytes": 2048, "mimeType": "image/webp"}},
        {"id": 1, "index": 0, "path": "https://cdn.example/p1.webp",
         "metadata": {"width": 800, "height": 1200, "sizeBytes": 1024}},
    ]})).expect("recorded")
}

fn document_body() -> Value {
    recorded_with("chapter-pdf", &json!({"id": DOC, "bookId": AKIRA, "title": "Volume", "index": "4.00000", "languageCode": "pt-BR",
           "contentType": "document", "documentPath": "https://cdn.example/v.epub",
           "documentFormat": "epub", "scrapingStatus": "ready", "previous": THREE})).expect("recorded")
}

fn text_body() -> Value {
    recorded_with(
        "chapter-text",
        &json!({"id": THREE, "bookId": AKIRA, "title": "Chapter 3", "index": "3.00000",
           "languageCode": "pt-BR", "contentType": "text", "content": "# Hello",
           "contentFormat": "markdown", "scrapingStatus": "ready", "previous": TWO}),
    )
    .expect("recorded")
}

fn processing_body() -> Value {
    recorded_with("chapter-processing", &json!({"id": PROCESSING, "bookId": AKIRA, "title": null, "index": "5.00000", "languageCode": "pt-BR",
           "contentType": "image", "scrapingStatus": "process", "previous": DOC})).expect("recorded")
}

async fn serve_chapters(api: &gatuno_testkit::HttpMock) {
    for (chapter, body) in [
        (ONE, images_body()),
        (DOC, document_body()),
        (THREE, text_body()),
        (PROCESSING, processing_body()),
    ] {
        let route = format!("/chapters/{chapter}");
        serve(api, get(&route), taken(&body)).await;
    }
    let route = format!("/chapters/{GONE}");
    serve(api, get(&route), ResponseTemplate::new(404)).await;
}

type Page = Result<Loaded<ChapterPage>, ContentError>;
type Opened = Result<Loaded<Manifest>, ContentError>;

/// The first page online, then offline over the same store.
async fn page_online_then_offline(query: &ChapterQuery) -> (Page, Page) {
    let api = server().await;
    serve_list(&api).await;
    let database = store();
    let online = opened(&api, &database).await;
    // The cache holds what was fetched, so the rest of the list is fetched too.
    let mut rest = first_query();
    rest.cursor = Some(AFTER_TWO.to_owned());
    online.chapters(&rest).await.expect("rest");
    let first = online.chapters(query).await;
    let offline = started(&closed_port(), &database).chapters(query).await;
    (first, offline)
}

/// The first page from the server, and the query string the server got.
async fn page_with_its_request() -> (Page, String) {
    let api = server().await;
    serve_list(&api).await;
    let mut query = first_query();
    query.language_code = Some("pt-BR".to_owned());
    let loaded = opened(&api, &store()).await.chapters(&query).await;
    let seen = requests(&api, &format!("/books/{AKIRA}/chapters")).await;
    (loaded, seen[0].url.query().unwrap_or_default().to_owned())
}

#[test]
fn the_request_carries_the_limit_the_order_and_the_language() {
    let (_page, seen) = block_on(page_with_its_request()).expect("runtime");
    assert_eq!(seen, "limit=2&order=ASC&languageCode=pt-BR");
}

#[test]
fn a_page_is_fetched_and_says_it_came_from_the_server() {
    let (loaded, _seen) = block_on(page_with_its_request()).expect("runtime");
    let loaded = loaded.expect("page");
    assert_eq!(loaded.origin, Origin::Server);
}

#[test]
fn a_page_has_the_chapters_the_cursor_and_the_languages() {
    let (loaded, _seen) = block_on(page_with_its_request()).expect("runtime");
    let page = loaded.expect("page").value;
    assert_eq!(page.next_cursor.as_deref(), Some(AFTER_TWO));
    assert_eq!(page.available_languages, ["pt-BR"]);
    let first = &page.chapters[0];
    assert_eq!(first.chapter_id, chapter_id(ONE));
    assert_eq!(first.book_id, book_id(AKIRA));
    assert_eq!(first.kind, ChapterKind::Image);
    assert_eq!(first.status, Some(ScrapingStatus::Ready));
    assert_eq!(first.neighbours, None);
}

#[test]
fn offline_the_page_opened_before_is_returned_as_the_cache() {
    let (online, offline) = block_on(page_online_then_offline(&first_query())).expect("runtime");
    let cached = offline.expect("cached");
    assert_eq!(cached.origin, Origin::Cache);
    let online = online.expect("online").value;
    assert_eq!(cached.value.chapters, online.chapters);
    assert_eq!(cached.value.available_languages, online.available_languages);
    // The cache writes its own cursor, with the index as `2.0` where the server writes `2`.
    assert!(cached.value.next_cursor.is_some() && online.next_cursor.is_some());
}

#[test]
fn offline_the_cached_list_pages_by_the_cursor_the_server_gave() {
    let second = block_on(async {
        let api = server().await;
        serve_list(&api).await;
        let database = store();
        let online = opened(&api, &database).await;
        let first = online.chapters(&first_query()).await.expect("first");
        let mut query = first_query();
        query.cursor = first.value.next_cursor;
        online.chapters(&query).await.expect("second");
        started(&closed_port(), &database).chapters(&query).await
    })
    .expect("runtime")
    .expect("second");
    assert_eq!(second.origin, Origin::Cache);
    assert_eq!(second.value.chapters.len(), 1);
    assert_eq!(second.value.chapters[0].chapter_id, chapter_id(THREE));
    assert_eq!(second.value.next_cursor, None);
}

/// A store with the whole list of `AKIRA`, and a client that cannot reach the server.
async fn offline_with_the_whole_list() -> Content {
    let api = server().await;
    serve_list(&api).await;
    let database = store();
    let content = opened(&api, &database).await;
    content.chapters(&first_query()).await.expect("first");
    let mut query = first_query();
    query.cursor = Some(AFTER_TWO.to_owned());
    content.chapters(&query).await.expect("second");
    started(&closed_port(), &database)
}

#[test]
fn offline_a_descending_page_is_answered_locally() {
    let desc = block_on(async {
        let mut query = first_query();
        query.order = Order::Desc;
        offline_with_the_whole_list().await.chapters(&query).await
    })
    .expect("runtime")
    .expect("desc")
    .value;
    let ids: Vec<_> = desc
        .chapters
        .iter()
        .map(|each| each.chapter_id.clone())
        .collect();
    assert_eq!(ids, [chapter_id(THREE), chapter_id(TWO)]);
    assert!(desc.next_cursor.is_some());
}

#[test]
fn offline_a_language_filter_is_applied_to_the_cached_list() {
    let other = block_on(async {
        let mut query = first_query();
        query.language_code = Some("en".to_owned());
        offline_with_the_whole_list().await.chapters(&query).await
    })
    .expect("runtime")
    .expect("other");
    assert!(other.value.chapters.is_empty());
}

#[test]
fn offline_the_list_of_a_book_never_opened_is_the_typed_offline_miss_not_an_empty_page() {
    let (never, no_cache) = block_on(async {
        let api = server().await;
        serve_list(&api).await;
        let database = store();
        opened(&api, &database)
            .await
            .chapters(&first_query())
            .await
            .expect("first");
        let offline = started(&closed_port(), &database);
        let other = ChapterQuery::new(book_id(BERSERK));
        (
            offline.chapters(&other).await,
            offline.chapters(&first_query()).await,
        )
    })
    .expect("runtime");
    assert_eq!(never.err(), Some(ContentError::Offline));
    assert!(no_cache.is_ok());
}

#[test]
fn offline_with_an_empty_store_the_list_is_the_typed_offline_miss() {
    let empty = block_on(async {
        started(&closed_port(), &store())
            .chapters(&first_query())
            .await
    })
    .expect("runtime");
    assert_eq!(empty.err(), Some(ContentError::Offline));
}

#[test]
fn a_book_the_server_does_not_have_is_not_found_and_not_answered_from_the_cache() {
    let answer = block_on(async {
        let api = server().await;
        let route = format!("/books/{BERSERK}/chapters");
        serve(&api, get(&route), ResponseTemplate::new(404)).await;
        let query = ChapterQuery::new(book_id(BERSERK));
        started(&api.uri(), &store()).chapters(&query).await
    })
    .expect("runtime");
    assert_eq!(
        answer.err(),
        Some(ContentError::Failed(ErrorCode::NotFound))
    );
}

/// The manifest of `chapter` online, then offline over the same store.
async fn manifest_online_then_offline(chapter: &str) -> (Opened, Opened) {
    let api = server().await;
    serve_chapters(&api).await;
    let database = store();
    let target = chapter_id(chapter);
    let online = opened(&api, &database)
        .await
        .chapter_manifest(&target)
        .await;
    let offline = started(&closed_port(), &database)
        .chapter_manifest(&target)
        .await;
    (online, offline)
}

/// Both answers of a manifest: the server's, then the cache's with the same value.
fn both(chapter: &str) -> Manifest {
    let (online, offline) = block_on(manifest_online_then_offline(chapter)).expect("runtime");
    let online = online.expect("online");
    assert_eq!(online.origin, Origin::Server);
    let cached = offline.expect("offline");
    assert_eq!(cached.origin, Origin::Cache);
    assert_eq!(cached.value, online.value);
    online.value
}

#[test]
fn an_image_manifest_keeps_the_pages_in_order_with_their_sizes_in_bytes() {
    let manifest = both(ONE);
    let ChapterContent::Images { pages } = manifest.content else {
        panic!("not images");
    };
    let urls: Vec<_> = pages.iter().map(|page| page.url.as_str()).collect();
    assert_eq!(
        urls,
        ["https://cdn.example/p1.webp", "https://cdn.example/p2.webp"]
    );
    let sizes: Vec<_> = pages
        .iter()
        .map(|page| page.metadata.as_ref().and_then(|found| found.size_bytes))
        .collect();
    assert_eq!(sizes, [Some(1024), Some(2048)]);
    let neighbours = manifest.chapter.neighbours.expect("neighbours");
    assert_eq!(neighbours.previous, None);
    assert_eq!(neighbours.next, Some(chapter_id(TWO)));
}

#[test]
fn a_document_manifest_has_the_format_and_the_file_and_no_invented_size() {
    let manifest = both(DOC);
    assert_eq!(manifest.chapter.kind, ChapterKind::Document);
    assert_eq!(
        manifest.content,
        ChapterContent::Document {
            format: DocumentFormat::Epub,
            url: "https://cdn.example/v.epub".to_owned(),
            size_bytes: None,
        }
    );
}

#[test]
fn a_text_manifest_has_the_format_and_the_text() {
    let manifest = both(THREE);
    assert_eq!(
        manifest.content,
        ChapterContent::Text {
            format: TextFormat::Markdown,
            content: "# Hello".to_owned(),
        }
    );
}

#[test]
fn a_chapter_not_finished_is_a_distinct_state_with_nothing_to_open() {
    let manifest = both(PROCESSING);
    assert_eq!(manifest.chapter.title, None);
    assert_eq!(manifest.chapter.status, Some(ScrapingStatus::Processing));
    assert_eq!(
        manifest.content,
        ChapterContent::NotReady(Unfinished::Processing)
    );
}

#[test]
fn offline_a_manifest_never_fetched_is_the_typed_offline_miss() {
    let answer = block_on(async {
        let api = server().await;
        serve_chapters(&api).await;
        let database = store();
        opened(&api, &database)
            .await
            .chapter_manifest(&chapter_id(ONE))
            .await
            .expect("first");
        started(&closed_port(), &database)
            .chapter_manifest(&chapter_id(THREE))
            .await
    })
    .expect("runtime");
    assert_eq!(answer.err(), Some(ContentError::Offline));
}

#[test]
fn a_chapter_the_server_does_not_have_is_not_found() {
    let answer = block_on(async {
        let api = server().await;
        serve_chapters(&api).await;
        opened(&api, &store())
            .await
            .chapter_manifest(&chapter_id(GONE))
            .await
    })
    .expect("runtime");
    assert_eq!(
        answer.err(),
        Some(ContentError::Failed(ErrorCode::NotFound))
    );
}

#[test]
fn an_answer_for_another_chapter_is_malformed_and_cached_under_no_id() {
    let (answer, cached) = block_on(async {
        let api = server().await;
        let route = format!("/chapters/{TWO}");
        serve(&api, get(&route), taken(&text_body())).await;
        let content = opened(&api, &store()).await;
        (
            content.chapter_manifest(&chapter_id(TWO)).await,
            content.chapter(&chapter_id(THREE)),
        )
    })
    .expect("runtime");
    assert_eq!(
        answer.err(),
        Some(ContentError::Failed(ErrorCode::ServerError))
    );
    assert_eq!(cached, Ok(None));
}

/// The list of `AKIRA` and the manifest of its first chapter, fetched.
async fn fetched() -> (gatuno_testkit::HttpMock, Content) {
    let api = server().await;
    serve_list(&api).await;
    serve_chapters(&api).await;
    let content = opened(&api, &store()).await;
    content.chapters(&first_query()).await.expect("list");
    let manifest = content.chapter_manifest(&chapter_id(ONE)).await;
    manifest.expect("manifest");
    (api, content)
}

#[test]
fn the_read_api_makes_no_network_call() {
    let (before, after) = block_on(async {
        let (api, content) = fetched().await;
        let before = received(&api).await;
        let _ = content.chapter(&chapter_id(ONE));
        let _ = content.book_chapters(&book_id(AKIRA));
        let _ = content.stored_manifest(&chapter_id(ONE));
        (before, received(&api).await)
    })
    .expect("runtime");
    assert_eq!(before, after);
}

#[test]
fn the_read_api_gives_a_chapter_with_its_neighbours_when_the_chapter_itself_was_fetched() {
    let (one, two, gone) = block_on(async {
        let (_api, content) = fetched().await;
        (
            content.chapter(&chapter_id(ONE)),
            content.chapter(&chapter_id(TWO)),
            content.chapter(&chapter_id(GONE)),
        )
    })
    .expect("runtime");
    let next = one.expect("read").expect("chapter").neighbours;
    assert_eq!(next.expect("neighbours").next, Some(chapter_id(TWO)));
    assert_eq!(two.expect("read").expect("listed").neighbours, None);
    assert_eq!(gone, Ok(None));
}

#[test]
fn the_read_api_gives_the_chapters_of_a_book_and_a_stored_manifest() {
    let (book, stored, unfetched) = block_on(async {
        let (_api, content) = fetched().await;
        (
            content.book_chapters(&book_id(AKIRA)),
            content.stored_manifest(&chapter_id(ONE)),
            content.stored_manifest(&chapter_id(TWO)),
        )
    })
    .expect("runtime");
    let ids: Vec<_> = book
        .expect("read")
        .iter()
        .map(|each| each.chapter_id.clone())
        .collect();
    assert_eq!(ids, [chapter_id(ONE), chapter_id(TWO)]);
    assert!(stored.expect("read").is_some());
    assert_eq!(unfetched, Ok(None));
}

#[test]
fn a_manifest_keeps_the_neighbours_a_later_list_does_not_have() {
    let chapter = block_on(async {
        let (_api, content) = fetched().await;
        content.chapters(&first_query()).await.expect("list");
        content.chapter(&chapter_id(ONE))
    })
    .expect("runtime");
    let neighbours = chapter.expect("read").expect("chapter").neighbours;
    assert_eq!(neighbours.expect("kept").next, Some(chapter_id(TWO)));
}

/// A server whose chapter `ONE` has one page now.
async fn serve_changed(api: &gatuno_testkit::HttpMock) {
    api.reset().await.expect("reset");
    let mut changed = images_body();
    changed["pages"] = json!([{"id": 9, "index": 0, "path": "https://cdn.example/n.webp"}]);
    let route = format!("/chapters/{ONE}");
    serve(api, get(&route), taken(&changed)).await;
}

#[test]
fn a_manifest_fetched_again_replaces_the_stored_one() {
    let stored = block_on(async {
        let (api, content) = fetched().await;
        serve_changed(&api).await;
        content
            .chapter_manifest(&chapter_id(ONE))
            .await
            .expect("again");
        content.stored_manifest(&chapter_id(ONE))
    })
    .expect("runtime");
    let ChapterContent::Images { pages } = stored.expect("read").expect("stored").content else {
        panic!("not images");
    };
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].url, "https://cdn.example/n.webp");
}

/// The names of the crate's tables in the store.
fn table_names(database: &Arc<Database>) -> Vec<String> {
    let connection = database.connection();
    let mut statement = connection
        .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name LIKE 'content_%'")
        .expect("statement");
    let rows = statement.query_map([], |row| row.get(0)).expect("rows");
    let names = rows.map(|row| row.expect("name")).collect();
    drop(statement);
    drop(connection);
    names
}

#[test]
fn the_migration_set_has_the_chapter_and_manifest_tables_and_no_progress_column() {
    let database = store();
    let names = table_names(&database);
    for table in [
        "content_chapters",
        "content_manifests",
        "content_manifest_pages",
    ] {
        assert!(names.iter().any(|name| name == table), "{table}");
    }
    let connection = database.connection();
    let columns: Vec<String> = connection
        .prepare("SELECT name FROM pragma_table_info('content_chapters')")
        .expect("statement")
        .query_map([], |row| row.get(0))
        .expect("rows")
        .map(|row| row.expect("name"))
        .collect();
    drop(connection);
    for progress in ["read", "completed", "last_page"] {
        assert!(!columns.iter().any(|name| name == progress), "{progress}");
    }
}

/// The rows of the chapter tables, of the list marker and of the books.
fn count_rows(database: &Arc<Database>) -> [i64; 5] {
    let connection = database.connection();
    let tables = [
        "content_chapters",
        "content_chapter_lists",
        "content_manifests",
        "content_manifest_pages",
        "content_books",
    ];
    let count = |table: &str| {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        connection
            .query_row(&sql, [], |row| row.get(0))
            .expect("count")
    };
    let counted = tables.map(count);
    drop(connection);
    counted
}

#[test]
fn deleting_a_book_row_removes_its_chapters_and_manifests() {
    let (database, before) = block_on(async {
        let api = server().await;
        serve_list(&api).await;
        serve_chapters(&api).await;
        let database = store();
        let content = opened(&api, &database).await;
        content.chapters(&first_query()).await.expect("list");
        let manifest = content.chapter_manifest(&chapter_id(ONE)).await;
        manifest.expect("one");
        let before = count_rows(&database);
        let evicted = database
            .connection()
            .execute("DELETE FROM content_books WHERE id = ?1", [AKIRA]);
        evicted.expect("evict");
        (database, before)
    })
    .expect("runtime");
    assert!(before.iter().all(|rows| *rows > 0));
    assert_eq!(count_rows(&database), [0, 0, 0, 0, 0]);
}

#[test]
fn a_chapter_of_a_book_that_is_not_cached_is_not_written() {
    let (listed, kept) = block_on(async {
        let api = server().await;
        serve_list(&api).await;
        let content = started(&api.uri(), &store());
        let listed = content.chapters(&first_query()).await;
        (listed, content.book_chapters(&book_id(AKIRA)))
    })
    .expect("runtime");
    assert_eq!(listed.expect("served").origin, Origin::Server);
    assert_eq!(kept, Ok(Vec::new()));
}

#[test]
fn one_item_with_an_unknown_kind_or_status_is_skipped_and_the_others_are_kept() {
    let answer = block_on(async {
        let api = server().await;
        let route = format!("/books/{AKIRA}/chapters");
        let mut odd = item(TWO, 2.0, "hologram");
        odd["scrapingStatus"] = json!("ready");
        let mut strange = item(THREE, 3.0, "image");
        strange["scrapingStatus"] = json!("teleporting");
        let body = page_body(&[item(ONE, 1.0, "image"), odd, strange], None);
        serve(&api, get(&route), taken(&body)).await;
        let database = store();
        opened(&api, &database).await.chapters(&first_query()).await
    })
    .expect("runtime")
    .expect("page");
    let ids: Vec<_> = answer
        .value
        .chapters
        .iter()
        .map(|each| each.chapter_id.clone())
        .collect();
    assert_eq!(answer.origin, Origin::Server);
    assert_eq!(ids, [chapter_id(ONE)]);
}

/// The ids of the first offline page when it is asked for with `cursor`.
async fn offline_ids_after(cursor: &str) -> Vec<ChapterId> {
    let mut query = first_query();
    query.cursor = Some(cursor.to_owned());
    let page = offline_with_the_whole_list().await.chapters(&query).await;
    let chapters = page.expect("page").value.chapters;
    chapters.into_iter().map(|each| each.chapter_id).collect()
}

#[test]
fn offline_a_cursor_that_is_not_one_reads_as_no_cursor() {
    // Not base64, and an index that no number holds.
    let (garbage, infinite) = block_on(async {
        (
            offline_ids_after("!!").await,
            offline_ids_after("eyJpbmRleCI6MWU5OTksImxhbmd1YWdlQ29kZSI6ImVuIiwiaWQiOiJhIn0").await,
        )
    })
    .expect("runtime");
    assert_eq!(garbage, [chapter_id(ONE), chapter_id(TWO)]);
    assert_eq!(infinite, garbage);
}

#[test]
fn offline_a_descending_list_pages_by_the_cursor_it_gave() {
    let (first, second) = block_on(async {
        let content = offline_with_the_whole_list().await;
        let mut query = first_query();
        query.order = Order::Desc;
        let first = content.chapters(&query).await.expect("first").value;
        query.cursor = first.next_cursor.clone();
        let second = content.chapters(&query).await.expect("second").value;
        (first, second)
    })
    .expect("runtime");
    let ids = |page: &ChapterPage| -> Vec<ChapterId> {
        page.chapters
            .iter()
            .map(|each| each.chapter_id.clone())
            .collect()
    };
    assert_eq!(ids(&first), [chapter_id(THREE), chapter_id(TWO)]);
    assert_eq!(ids(&second), [chapter_id(ONE)]);
    assert_eq!(second.next_cursor, None);
}

/// A server whose list of `AKIRA` is `page`.
async fn listing(page: &Value) -> gatuno_testkit::HttpMock {
    let api = server().await;
    let route = format!("/books/{AKIRA}/chapters");
    serve(&api, get(&route), taken(page)).await;
    api
}

/// A device with the list `before`, and the manifest of `open` when one is named.
async fn device_with(before: [(&str, f64); 3], open: Option<&str>) -> Arc<Database> {
    let database = store();
    let listed = before.map(|(chapter, index)| item(chapter, index, "image"));
    let api = listing(&page_body(&listed, None)).await;
    serve_chapters(&api).await;
    let content = opened(&api, &database).await;
    content.chapters(&first_query()).await.expect("before");
    if let Some(open) = open {
        let manifest = content.chapter_manifest(&chapter_id(open)).await;
        manifest.expect("opened");
    }
    database
}

/// The ids the device has after `query` is answered with `after`, by a server asked again.
async fn kept_after(
    (before, after): ([(&str, f64); 3], Value),
    (query, open): (ChapterQuery, Option<&str>),
) -> Vec<ChapterId> {
    let database = device_with(before, open).await;
    let later = listing(&after).await;
    let content = started(&later.uri(), &database);
    let listed = content.chapters(&query).await.expect("after");
    assert_eq!(listed.origin, Origin::Server);
    let kept = content.book_chapters(&book_id(AKIRA)).expect("kept");
    kept.into_iter().map(|each| each.chapter_id).collect()
}

const THREE_CHAPTERS: [(&str, f64); 3] = [(ONE, 1.0), (TWO, 2.0), (THREE, 3.0)];

fn whole() -> ChapterQuery {
    ChapterQuery::new(book_id(AKIRA))
}

#[test]
fn a_chapter_the_server_no_longer_lists_leaves_the_saved_list() {
    for (last, expected) in [
        // Deleted between two others, and deleted at the end of the list.
        ((THREE, 3.0), [ONE, THREE]),
        ((TWO, 2.0), [ONE, TWO]),
    ] {
        let page = page_body(
            &[item(ONE, 1.0, "image"), item(last.0, last.1, "image")],
            None,
        );
        let kept = block_on(kept_after((THREE_CHAPTERS, page), (whole(), None))).expect("runtime");
        assert_eq!(kept, expected.map(chapter_id));
    }
    let empty = page_body(&[], None);
    let kept = block_on(kept_after((THREE_CHAPTERS, empty), (whole(), None))).expect("runtime");
    assert_eq!(kept, Vec::new());
}

#[test]
fn a_chapter_with_stored_content_stays_when_the_server_stops_listing_it() {
    let page = page_body(&[item(ONE, 1.0, "image"), item(THREE, 3.0, "image")], None);
    let kept = block_on(kept_after((THREE_CHAPTERS, page), (whole(), Some(ONE))));
    assert_eq!(kept.expect("runtime"), [ONE, THREE].map(chapter_id));
    let page = page_body(&[item(TWO, 2.0, "image"), item(THREE, 3.0, "image")], None);
    let kept = block_on(kept_after((THREE_CHAPTERS, page), (whole(), Some(ONE))));
    assert_eq!(kept.expect("runtime"), [ONE, TWO, THREE].map(chapter_id));
}

#[test]
fn a_page_removes_nothing_outside_what_it_accounts_for() {
    let every = [ONE, TWO, THREE].map(chapter_id);
    let alone = |chapter, index, next| page_body(&[item(chapter, index, "image")], next);
    let mut second = whole();
    second.cursor = Some(AFTER_TWO.to_owned());
    let mut descending = whole();
    descending.order = Order::Desc;
    let mut english = whole();
    english.language_code = Some("en".to_owned());
    for (page, query) in [
        // A first page that goes on says nothing of what is past it.
        (alone(ONE, 1.0, Some(AFTER_TWO)), whole()),
        // A later page says nothing of what is before it.
        (alone(THREE, 3.0, None), second),
        (alone(THREE, 3.0, Some(AFTER_TWO)), descending),
        // A list of one language says nothing of another.
        (page_body(&[], None), english),
    ] {
        let kept = block_on(kept_after((THREE_CHAPTERS, page), (query, None))).expect("runtime");
        assert_eq!(kept, every);
    }
}

#[test]
fn the_cursor_the_cache_writes_is_one_the_server_takes() {
    let page = block_on(async {
        let content = offline_with_the_whole_list().await;
        let mut query = first_query();
        query.order = Order::Desc;
        content.chapters(&query).await.expect("first").value
    })
    .expect("runtime");
    // base64url of `{"order":"DESC","languageFilter":null,"index":2.0,
    // "languageCode":"pt-BR","id":"c0000000-0000-4000-8000-000000000002"}`.
    let expected = "eyJvcmRlciI6IkRFU0MiLCJsYW5ndWFnZUZpbHRlciI6bnVsbCwiaW5kZXgiOjIuMCwibGFuZ3VhZ2VDb2RlIjoicHQtQlIiLCJpZCI6ImMwMDAwMDAwLTAwMDAtNDAwMC04MDAwLTAwMDAwMDAwMDAwMiJ9";
    assert_eq!(page.next_cursor.as_deref(), Some(expected));
}
