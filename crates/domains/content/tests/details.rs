//! A book's details: network first and cached, the cache when offline, the typed offline miss
//! for a book never opened (the book half of `BOOK-O7`), the read API with no network call, and
//! what the crate keeps in the store.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use gatuno_content::{Book, BookType, Content, ContentError, ListQuery, Loaded, Origin};
use gatuno_core::ErrorCode;
use gatuno_store::{Database, Migrations};
use gatuno_testkit::block_on;
use gatuno_testkit::wiremock::ResponseTemplate;

use common::{
    AKIRA, BERSERK, CLAYMORE, OTOMO, book_id, closed_port, details_json, fixture, get, received,
    requests, serve, server, server_with_books, started, store, taken,
};

type Answer = Result<Loaded<Book>, ContentError>;

/// A server that has `AKIRA` and answers 404 for `CLAYMORE`.
async fn server_with_details() -> gatuno_testkit::HttpMock {
    let api = server().await;
    let akira = fixture(AKIRA, "Akira", ("manga", 1988, &["violence"]));
    serve(
        &api,
        get(&format!("/books/{AKIRA}")),
        taken(&details_json(&akira)),
    )
    .await;
    serve(
        &api,
        get(&format!("/books/{CLAYMORE}")),
        ResponseTemplate::new(404),
    )
    .await;
    api
}

/// The details of `AKIRA` from the server, then with the server gone.
async fn online_then_offline() -> (Answer, Answer) {
    let api = server_with_details().await;
    let database = store();
    let online = started(&api.uri(), &database)
        .book_details(&book_id(AKIRA))
        .await;
    let offline = started(&closed_port(), &database)
        .book_details(&book_id(AKIRA))
        .await;
    (online, offline)
}

#[test]
fn details_are_fetched_and_stored_and_say_they_came_from_the_server() {
    let (online, _offline) = block_on(online_then_offline()).expect("runtime");
    let loaded = online.expect("book");
    assert_eq!(loaded.origin, Origin::Server);
    let book = loaded.value;
    assert_eq!(book.book_id, book_id(AKIRA));
    assert_eq!(book.book_type, Some(BookType::Manga));
    assert_eq!(
        (book.publication, book.total_chapters),
        (Some(1988), Some(12))
    );
}

#[test]
fn details_carry_the_authors_the_tags_and_the_sensitive_classes() {
    let (online, _offline) = block_on(online_then_offline()).expect("runtime");
    let relations = online.expect("book").value.relations.expect("relations");
    assert_eq!(relations.authors[0].identifier, OTOMO);
    assert_eq!(relations.tags[0].name, "Action");
    assert_eq!(relations.sensitive_content, ["violence"]);
}

#[test]
fn offline_the_copy_of_a_book_opened_before_is_returned_as_the_cache() {
    let (online, offline) = block_on(online_then_offline()).expect("runtime");
    let cached = offline.expect("cached");
    assert_eq!(cached.origin, Origin::Cache);
    assert_eq!(cached.value, online.expect("online").value);
}

#[test]
fn offline_a_book_never_opened_is_the_typed_offline_miss_not_an_empty_result() {
    let answer = block_on(async {
        let api = server_with_details().await;
        let database = store();
        started(&api.uri(), &database)
            .book_details(&book_id(AKIRA))
            .await
            .expect("first");
        started(&closed_port(), &database)
            .book_details(&book_id(BERSERK))
            .await
    })
    .expect("runtime");
    assert_eq!(answer.err(), Some(ContentError::Offline));
}

#[test]
fn a_book_the_server_does_not_have_is_not_found_and_not_answered_from_the_cache() {
    let answer = block_on(async {
        let api = server_with_details().await;
        started(&api.uri(), &store())
            .book_details(&book_id(CLAYMORE))
            .await
    })
    .expect("runtime");
    assert_eq!(
        answer.err(),
        Some(ContentError::Failed(ErrorCode::NotFound))
    );
}

#[test]
fn an_answer_for_another_book_is_malformed_and_cached_under_no_id() {
    let (answer, cached) = block_on(async {
        let api = server().await;
        let other = fixture(BERSERK, "Berserk", ("manga", 1989, &[]));
        serve(
            &api,
            get(&format!("/books/{AKIRA}")),
            taken(&details_json(&other)),
        )
        .await;
        let database = store();
        let content = started(&api.uri(), &database);
        (
            content.book_details(&book_id(AKIRA)).await,
            content.book(&book_id(BERSERK)),
        )
    })
    .expect("runtime");
    assert_eq!(
        answer.err(),
        Some(ContentError::Failed(ErrorCode::ServerError))
    );
    assert_eq!(cached, Ok(None));
}

#[test]
fn the_read_api_gives_a_cached_book_with_no_network_call() {
    let (book, before, after, unseen) = block_on(async {
        let api = server_with_details().await;
        let content = started(&api.uri(), &store());
        content
            .book_details(&book_id(AKIRA))
            .await
            .expect("details");
        let before = received(&api).await;
        let book = content.book(&book_id(AKIRA));
        let unseen = content.book(&book_id(BERSERK));
        (book, before, received(&api).await, unseen)
    })
    .expect("runtime");
    assert_eq!(
        book.expect("read").map(|found| found.title),
        Some("Akira".to_owned())
    );
    assert_eq!(unseen, Ok(None));
    assert_eq!(before, after);
}

#[test]
fn a_book_seen_in_the_list_is_readable_from_the_cache() {
    let found = block_on(async {
        let api = server_with_books().await;
        let content = started(&api.uri(), &store());
        content.books(&ListQuery::default()).await.expect("list");
        let seen = requests(&api, &format!("/books/{BERSERK}")).await.len();
        (content.book(&book_id(BERSERK)), seen)
    })
    .expect("runtime");
    assert_eq!(
        found.0.expect("read").map(|book| book.title),
        Some("Berserk".to_owned())
    );
    assert_eq!(found.1, 0);
}

#[test]
fn details_replace_the_relations_the_list_gave() {
    let relations = block_on(async {
        let api = server_with_details().await;
        let database = store();
        let list = common::page_json(&[fixture(AKIRA, "Akira", ("manga", 1988, &[]))], 1);
        serve(&api, get("/books"), taken(&list)).await;
        let content = started(&api.uri(), &database);
        content.books(&ListQuery::default()).await.expect("list");
        content
            .book_details(&book_id(AKIRA))
            .await
            .expect("details");
        content.book(&book_id(AKIRA))
    })
    .expect("runtime");
    let relations = relations
        .expect("read")
        .expect("book")
        .relations
        .expect("relations");
    assert_eq!(relations.sensitive_content, ["violence"]);
}

/// The names of the tables of the store that are not the store's own.
fn table_names(database: &Database) -> Vec<String> {
    let connection = database.connection();
    let mut statement = connection
        .prepare(
            "SELECT name FROM sqlite_master WHERE type = 'table' \
             AND name NOT LIKE '\\_gatuno%' ESCAPE '\\' AND name NOT LIKE 'sqlite_%'",
        )
        .expect("statement");
    let rows = statement.query_map([], |row| row.get(0)).expect("rows");
    let names = rows.map(|row| row.expect("name")).collect();
    drop(statement);
    drop(connection);
    names
}

#[test]
fn the_set_is_the_crates_own_and_every_table_is_named_for_it() {
    assert_eq!(Content::set().name(), "gatuno-content");
    let names = table_names(&store());
    assert!(names.len() >= 6);
    assert!(names.iter().all(|name| name.starts_with("content_")));
}

/// The language of `AKIRA` from the server that says `code`, then from the copy of the device.
async fn language_online_and_cached(code: serde_json::Value) -> [Option<String>; 2] {
    let api = server().await;
    let mut akira = fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    akira["originalLanguageCode"] = code;
    serve(
        &api,
        get(&format!("/books/{AKIRA}")),
        taken(&details_json(&akira)),
    )
    .await;
    let database = store();
    let online = started(&api.uri(), &database)
        .book_details(&book_id(AKIRA))
        .await;
    let offline = started(&closed_port(), &database)
        .book_details(&book_id(AKIRA))
        .await;
    [online, offline].map(|answer| answer.expect("book").value.original_language)
}

#[test]
fn the_original_language_is_the_tag_of_the_server_and_is_kept_with_the_book() {
    let read = |code| block_on(language_online_and_cached(code)).expect("runtime");
    let kept = Some("zh-Hant".to_owned());
    assert_eq!(read("zh-Hant".into()), [kept.clone(), kept]);
    assert_eq!(read(serde_json::Value::Null), [None, None]);
    assert_eq!(read(" ".into()), [None, None]);
}
