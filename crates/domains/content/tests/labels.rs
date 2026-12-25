//! The tag list and the author list: network first and stored, the stored copy when offline,
//! and the typed offline miss for a list never loaded (`BOOK-G4`).

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use gatuno_content::{Content, ContentError, Loaded, Named, Origin};
use gatuno_store::Database;
use gatuno_testkit::wiremock::ResponseTemplate;
use gatuno_testkit::{HttpMock, block_on};
use serde_json::{Value, json};

use common::{ACTION, OTOMO, closed_port, get, serve, server, started, store, taken};

type Answer = Result<Loaded<Vec<Named>>, ContentError>;

/// The `Tag` entities of the api, in the envelope of `DataEnvelopeInterceptor`.
fn tags_json() -> Value {
    json!({"data": [
        {"id": ACTION, "name": "Action", "altNames": null, "aliases": null, "description": null},
        {"id": "5f1c1c52-0000-4000-8000-0000000000a2", "name": "Drama", "altNames": [],
         "aliases": ["Dramatic"], "description": "Serious"}
    ], "meta": null, "links": null})
}

/// The `Author` entities of the api, in the same envelope.
fn authors_json() -> Value {
    json!({"data": [
        {"id": OTOMO, "name": "Otomo", "biography": null, "createdAt": "2024-05-06T07:08:09.000Z"}
    ], "meta": null, "links": null})
}

async fn server_with_lists(tags: &Value) -> HttpMock {
    let api = server().await;
    serve(&api, get("/tags"), taken(tags)).await;
    serve(&api, get("/authors"), taken(&authors_json())).await;
    api
}

fn names(answer: &Answer) -> Vec<&str> {
    answer.as_ref().map_or_else(
        |_| Vec::new(),
        |loaded| loaded.value.iter().map(|each| each.name.as_str()).collect(),
    )
}

fn origin(answer: &Answer) -> Option<Origin> {
    answer.as_ref().ok().map(|loaded| loaded.origin)
}

async fn tags(server: &str, database: &std::sync::Arc<Database>) -> Answer {
    let content: Content = started(server, database);
    content.tags().await
}

async fn authors(server: &str, database: &std::sync::Arc<Database>) -> Answer {
    started(server, database).authors().await
}

#[test]
fn online_the_tag_list_comes_from_the_server_in_the_server_order() {
    let answer = block_on(async {
        let api = server_with_lists(&tags_json()).await;
        tags(&api.uri(), &store()).await
    })
    .expect("runtime");
    assert_eq!(origin(&answer), Some(Origin::Server));
    assert_eq!(names(&answer), ["Action", "Drama"]);
    assert_eq!(answer.expect("list").value[0].identifier, ACTION);
}

#[test]
fn online_the_author_list_comes_from_the_server() {
    let answer = block_on(async {
        let api = server_with_lists(&tags_json()).await;
        authors(&api.uri(), &store()).await
    })
    .expect("runtime");
    assert_eq!(origin(&answer), Some(Origin::Server));
    assert_eq!(names(&answer), ["Otomo"]);
}

#[test]
fn offline_a_list_loaded_once_is_returned_from_the_cache() {
    let (tags_answer, authors_answer) = block_on(async {
        let api = server_with_lists(&tags_json()).await;
        let database = store();
        tags(&api.uri(), &database).await.expect("online tags");
        authors(&api.uri(), &database)
            .await
            .expect("online authors");
        let offline = closed_port();
        (
            tags(&offline, &database).await,
            authors(&offline, &database).await,
        )
    })
    .expect("runtime");
    assert_eq!(origin(&tags_answer), Some(Origin::Cache));
    assert_eq!(names(&tags_answer), ["Action", "Drama"]);
    assert_eq!(origin(&authors_answer), Some(Origin::Cache));
    assert_eq!(names(&authors_answer), ["Otomo"]);
}

#[test]
fn offline_a_list_never_loaded_is_the_typed_offline_miss() {
    let (tags_answer, authors_answer) = block_on(async {
        let database = store();
        let offline = closed_port();
        (
            tags(&offline, &database).await,
            authors(&offline, &database).await,
        )
    })
    .expect("runtime");
    assert_eq!(tags_answer.err(), Some(ContentError::Offline));
    assert_eq!(authors_answer.err(), Some(ContentError::Offline));
}

#[test]
fn the_two_lists_are_cached_apart() {
    let (tags_answer, authors_answer) = block_on(async {
        let api = server_with_lists(&tags_json()).await;
        let database = store();
        tags(&api.uri(), &database).await.expect("online tags");
        let offline = closed_port();
        (
            tags(&offline, &database).await,
            authors(&offline, &database).await,
        )
    })
    .expect("runtime");
    assert!(tags_answer.is_ok());
    assert_eq!(authors_answer.err(), Some(ContentError::Offline));
}

#[test]
fn a_list_loaded_empty_is_an_empty_cache_hit_and_not_a_miss() {
    let answer = block_on(async {
        let api = server_with_lists(&json!({"data": [], "meta": null, "links": null})).await;
        let database = store();
        tags(&api.uri(), &database).await.expect("online");
        tags(&closed_port(), &database).await
    })
    .expect("runtime");
    assert_eq!(origin(&answer), Some(Origin::Cache));
    assert!(names(&answer).is_empty());
}

#[test]
fn a_fresh_fetch_replaces_the_stored_list() {
    let answer = block_on(async {
        let database = store();
        let first = server_with_lists(&tags_json()).await;
        tags(&first.uri(), &database).await.expect("first");
        let one = json!({"data": [{"id": ACTION, "name": "Action"}], "meta": null, "links": null});
        let second = server_with_lists(&one).await;
        tags(&second.uri(), &database).await.expect("second");
        tags(&closed_port(), &database).await
    })
    .expect("runtime");
    assert_eq!(names(&answer), ["Action"]);
}

#[test]
fn a_server_error_is_returned_and_never_replaced_by_the_cache() {
    let answer = block_on(async {
        let database = store();
        let api = server_with_lists(&tags_json()).await;
        tags(&api.uri(), &database).await.expect("online");
        let broken = server().await;
        serve(&broken, get("/tags"), ResponseTemplate::new(500)).await;
        tags(&broken.uri(), &database).await
    })
    .expect("runtime");
    assert!(matches!(answer, Err(ContentError::Failed(_))));
}

#[test]
fn a_body_that_is_not_a_list_is_malformed() {
    let answer = block_on(async {
        let api = server().await;
        serve(&api, get("/tags"), taken(&json!({"data": "nope"}))).await;
        tags(&api.uri(), &store()).await
    })
    .expect("runtime");
    assert!(matches!(answer, Err(ContentError::Failed(_))));
}

/// The rows of the three list tables.
fn list_rows(database: &Database) -> i64 {
    let connection = database.connection();
    let count = |table: &str| -> i64 {
        let sql = format!("SELECT COUNT(*) FROM {table}");
        connection
            .query_row(&sql, [], |row| row.get(0))
            .expect("count")
    };
    [
        "content_tag_list",
        "content_author_list",
        "content_list_loads",
    ]
    .into_iter()
    .map(count)
    .sum()
}

/// Gives every stored list to a user who is not the one of the session.
fn hand_over(database: &Database) {
    let handed = database.connection().execute_batch(
        "UPDATE content_tag_list SET owner = 'left'; \
         UPDATE content_author_list SET owner = 'left'; \
         UPDATE content_list_loads SET owner = 'left';",
    );
    handed.expect("owners");
}

#[test]
fn clearing_the_lists_removes_those_of_a_user_who_left_and_spares_the_others() {
    let (kept, rows) = block_on(async {
        let api = server_with_lists(&tags_json()).await;
        let database = store();
        let content: Content = started(&api.uri(), &database);
        content.tags().await.expect("online tags");
        content.authors().await.expect("online authors");
        content.clear_lists().expect("cleared");
        let kept = tags(&closed_port(), &database).await;
        hand_over(&database);
        content.clear_lists().expect("cleared");
        (kept, list_rows(&database))
    })
    .expect("runtime");
    assert_eq!(names(&kept), ["Action", "Drama"]);
    assert_eq!(rows, 0);
}

#[test]
fn clearing_the_lists_keeps_the_cached_books() {
    let kept = block_on(async {
        let api = common::server_with_books().await;
        let database = store();
        let content: Content = started(&api.uri(), &database);
        let query = gatuno_content::ListQuery::default();
        content.books(&query).await.expect("books online");
        content.clear_lists().expect("cleared");
        content
            .book(&common::book_id(common::AKIRA))
            .expect("cache")
            .is_some()
    })
    .expect("runtime");
    assert!(kept);
}
