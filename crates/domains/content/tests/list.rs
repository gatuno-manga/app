//! The book list: network first and cached, the cache when offline (`BOOK-O1`), with the year,
//! type and sensitive-content filters, and the typed offline miss.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use gatuno_content::BookType::{Manga, Manhwa, Other};
use gatuno_content::{
    BookPage, ContentError, IdFilter, ListQuery, Loaded, Logic, Order, OrderBy, Origin,
    Publication, PublicationOperator,
};
use gatuno_core::ErrorCode;
use gatuno_testkit::block_on;
use gatuno_testkit::wiremock::ResponseTemplate;

use common::{
    ACTION, OTOMO, books, closed_port, get, page_json, requests, serve, server_with_books, started,
    store, taken,
};

type Answer = Result<Loaded<BookPage>, ContentError>;

fn titles(answer: &Answer) -> Vec<&str> {
    answer.as_ref().map_or_else(
        |_| Vec::new(),
        |loaded| {
            loaded
                .value
                .books
                .iter()
                .map(|book| book.title.as_str())
                .collect()
        },
    )
}

fn origin(answer: &Answer) -> Option<Origin> {
    answer.as_ref().ok().map(|loaded| loaded.origin)
}

/// The query, the server's answer, and the same query with the server gone.
async fn online_then_offline(query: &ListQuery) -> (Answer, Answer) {
    let api = server_with_books().await;
    let database = store();
    let online = started(&api.uri(), &database).books(query).await;
    let offline = started(&closed_port(), &database).books(query).await;
    (online, offline)
}

#[test]
fn a_page_is_fetched_and_the_answer_says_it_came_from_the_server() {
    let (online, _offline) = block_on(online_then_offline(&ListQuery::default())).expect("runtime");
    assert_eq!(origin(&online), Some(Origin::Server));
    assert_eq!(titles(&online), ["Akira", "Berserk", "Claymore"]);
    let page = online.expect("page").value;
    assert_eq!(
        (page.total, page.page, page.limit, page.total_pages),
        (3, 1, 20, 1)
    );
}

/// The query string the server got for `query`.
async fn sent(query: &ListQuery) -> String {
    let api = server_with_books().await;
    started(&api.uri(), &store())
        .books(query)
        .await
        .expect("page");
    let seen = requests(&api, "/books").await;
    seen.first()
        .and_then(|request| request.url.query())
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn the_request_carries_the_page_the_order_and_the_filters() {
    let query = ListQuery {
        page: 2,
        limit: 5,
        order_by: OrderBy::Title,
        order: Order::Asc,
        publication: Some(Publication {
            year: 1990,
            operator: PublicationOperator::Before,
        }),
        sensitive_content: vec!["Safe".to_owned()],
        ..ListQuery::default()
    };
    assert_eq!(
        block_on(sent(&query)).expect("runtime"),
        "page=2&limit=5&orderBy=title&order=ASC&publication=1990&publicationOperator=lt\
         &sensitiveContent=Safe"
    );
}

#[test]
fn offline_the_list_is_what_the_device_has_seen_marked_as_the_cache() {
    let (_online, offline) = block_on(online_then_offline(&ListQuery::default())).expect("runtime");
    assert_eq!(origin(&offline), Some(Origin::Cache));
    assert_eq!(titles(&offline), ["Akira", "Berserk", "Claymore"]);
    let page = offline.expect("page").value;
    assert_eq!((page.total, page.total_pages), (3, 1));
}

#[test]
fn offline_the_cached_books_keep_every_field_the_server_sent() {
    let (online, offline) = block_on(online_then_offline(&ListQuery::default())).expect("runtime");
    let fresh = online.expect("online").value.books;
    let cached = offline.expect("offline").value.books;
    assert_eq!(cached.len(), fresh.len());
    // The cache answers newest first with the id as the tie-break; the server's own order is
    // the order of its answer.
    let mut sorted = fresh;
    sorted.sort_by(|left, right| left.book_id.cmp(&right.book_id));
    assert_eq!(cached, sorted);
}

#[test]
fn offline_with_nothing_cached_the_list_is_the_typed_offline_miss() {
    let answer = block_on(async {
        started(&closed_port(), &store())
            .books(&ListQuery::default())
            .await
    })
    .expect("runtime");
    assert_eq!(answer.err(), Some(ContentError::Offline));
}

/// The titles the cache answers for `query`, after one online read of the three books.
fn cached_titles(query: &ListQuery) -> Vec<String> {
    let (_online, offline) = block_on(online_then_offline(query)).expect("runtime");
    titles(&offline).into_iter().map(str::to_owned).collect()
}

#[test]
fn offline_the_year_filter_applies_each_operator() {
    let year = |operator| ListQuery {
        publication: Some(Publication {
            year: 1989,
            operator,
        }),
        ..ListQuery::default()
    };
    assert_eq!(
        cached_titles(&year(PublicationOperator::Equal)),
        ["Berserk"]
    );
    assert_eq!(cached_titles(&year(PublicationOperator::Before)), ["Akira"]);
    assert_eq!(
        cached_titles(&year(PublicationOperator::After)),
        ["Claymore"]
    );
    assert_eq!(
        cached_titles(&year(PublicationOperator::AtLeast)),
        ["Berserk", "Claymore"]
    );
    assert_eq!(
        cached_titles(&year(PublicationOperator::AtMost)),
        ["Akira", "Berserk"]
    );
}

#[test]
fn offline_the_type_filter_keeps_the_types_asked_for() {
    let only = |kinds| ListQuery {
        types: kinds,
        ..ListQuery::default()
    };
    assert_eq!(cached_titles(&only(vec![Manhwa])), ["Claymore"]);
    assert_eq!(cached_titles(&only(vec![Manga, Manhwa])).len(), 3);
    assert!(cached_titles(&only(vec![Other])).is_empty());
}

#[test]
fn offline_the_sensitive_filter_names_classes_or_asks_for_safe() {
    let asking = |names: &[&str]| ListQuery {
        sensitive_content: names.iter().map(|name| (*name).to_owned()).collect(),
        ..ListQuery::default()
    };
    assert_eq!(cached_titles(&asking(&["Safe"])), ["Akira", "Claymore"]);
    assert_eq!(cached_titles(&asking(&["0"])), ["Akira", "Claymore"]);
    assert_eq!(cached_titles(&asking(&["Violence"])), ["Berserk"]);
    assert_eq!(cached_titles(&asking(&["safe", "violence"])).len(), 3);
    assert!(cached_titles(&asking(&["gore"])).is_empty());
}

fn tagged(ids: &[&str], logic: Logic) -> ListQuery {
    ListQuery {
        tags: IdFilter {
            ids: ids.iter().map(|each| (*each).to_owned()).collect(),
            logic,
        },
        ..ListQuery::default()
    }
}

#[test]
fn offline_the_tag_filters_combine_all_or_any() {
    assert_eq!(cached_titles(&tagged(&[ACTION], Logic::All)).len(), 3);
    assert!(cached_titles(&tagged(&["unknown"], Logic::All)).is_empty());
    assert_eq!(
        cached_titles(&tagged(&["unknown", ACTION], Logic::Any)).len(),
        3
    );
    assert!(cached_titles(&tagged(&["unknown", ACTION], Logic::All)).is_empty());
    let excluding = ListQuery {
        exclude_tags: IdFilter {
            ids: vec![ACTION.to_owned()],
            logic: Logic::Any,
        },
        ..ListQuery::default()
    };
    assert!(cached_titles(&excluding).is_empty());
}

#[test]
fn offline_the_author_filter_and_the_search_apply_together() {
    let by_author = ListQuery {
        authors: IdFilter {
            ids: vec![OTOMO.to_owned()],
            logic: Logic::All,
        },
        search: Some("BERS".to_owned()),
        ..ListQuery::default()
    };
    assert_eq!(cached_titles(&by_author), ["Berserk"]);
}

#[test]
fn offline_the_order_and_the_page_apply_to_the_cache() {
    let reversed = ListQuery {
        order_by: OrderBy::Title,
        order: Order::Desc,
        limit: 5,
        ..ListQuery::default()
    };
    assert_eq!(cached_titles(&reversed), ["Claymore", "Berserk", "Akira"]);
    let beyond = ListQuery {
        page: 2,
        ..reversed
    };
    assert!(cached_titles(&beyond).is_empty());
}

#[test]
fn a_limit_under_the_servers_minimum_is_raised_to_it_online_and_offline() {
    let small = ListQuery {
        limit: 1,
        ..ListQuery::default()
    };
    let query = block_on(sent(&small)).expect("runtime");
    assert!(query.contains("limit=5"), "{query}");
    let (_online, offline) = block_on(online_then_offline(&small)).expect("runtime");
    let page = offline.expect("page").value;
    assert_eq!((page.books.len(), page.limit, page.total_pages), (3, 5, 1));
}

#[test]
fn offline_a_publication_year_of_zero_is_no_filter_as_on_the_server() {
    let zero = ListQuery {
        publication: Some(Publication {
            year: 0,
            operator: PublicationOperator::Equal,
        }),
        ..ListQuery::default()
    };
    assert_eq!(cached_titles(&zero).len(), 3);
}

/// A server whose books have titles that only a Unicode fold orders and matches.
async fn online_with_accents() -> (
    gatuno_testkit::HttpMock,
    std::sync::Arc<gatuno_store::Database>,
) {
    let api = common::server().await;
    let accented = [
        common::fixture(common::AKIRA, "Épée", ("manga", 1988, &[])),
        common::fixture(common::BERSERK, "Zorro", ("manga", 1989, &[])),
        common::fixture(common::CLAYMORE, "école", ("manga", 1990, &[])),
    ];
    serve(&api, get("/books"), taken(&page_json(&accented, 3))).await;
    let database = store();
    started(&api.uri(), &database)
        .books(&ListQuery::default())
        .await
        .expect("online");
    (api, database)
}

#[test]
fn offline_a_search_and_the_title_order_fold_case_beyond_ascii() {
    let (found, ordered) = block_on(async {
        let (_api, database) = online_with_accents().await;
        let offline = started(&closed_port(), &database);
        let search = ListQuery {
            search: Some("épée".to_owned()),
            ..ListQuery::default()
        };
        let order = ListQuery {
            order_by: OrderBy::Title,
            order: Order::Asc,
            ..ListQuery::default()
        };
        (offline.books(&search).await, offline.books(&order).await)
    })
    .expect("runtime");
    assert_eq!(titles(&found), ["Épée"]);
    // Folded, "Épée" sorts with "école" after "zorro"; ASCII-only `lower()` leaves "É" as is and
    // puts "Épée" first.
    assert_eq!(titles(&ordered), ["Zorro", "école", "Épée"]);
}

fn sql_of(database: &gatuno_store::Database, sql: &str) -> i64 {
    let connection = database.connection();
    let found = connection.query_row(sql, [], |row| row.get::<_, i64>(0));
    drop(connection);
    found.expect("count")
}

#[test]
fn reading_a_page_marks_every_book_of_it_as_read() {
    let marked = block_on(async {
        let api = server_with_books().await;
        let database = store();
        started(&api.uri(), &database)
            .books(&ListQuery::default())
            .await
            .expect("online");
        sql_of(
            &database,
            "UPDATE content_books SET last_accessed_at = 0 RETURNING 0",
        );
        started(&closed_port(), &database)
            .books(&ListQuery::default())
            .await
            .expect("offline");
        sql_of(
            &database,
            "SELECT COUNT(*) FROM content_books WHERE last_accessed_at > 0",
        )
    })
    .expect("runtime");
    assert_eq!(marked, 3);
}

#[test]
fn offline_a_search_treats_percent_and_underscore_as_text() {
    let search = |text: &str| ListQuery {
        search: Some(text.to_owned()),
        ..ListQuery::default()
    };
    assert!(cached_titles(&search("%")).is_empty());
    assert!(cached_titles(&search("_kira")).is_empty());
}

#[test]
fn offline_a_filter_with_no_match_is_an_empty_cached_page_not_a_miss() {
    let query = ListQuery {
        search: Some("zzz".to_owned()),
        ..ListQuery::default()
    };
    let (_online, offline) = block_on(online_then_offline(&query)).expect("runtime");
    let page = offline.expect("page");
    assert_eq!(page.origin, Origin::Cache);
    assert_eq!(
        (
            page.value.books.len(),
            page.value.total,
            page.value.total_pages
        ),
        (0, 0, 0)
    );
}

#[test]
fn a_book_without_relations_in_the_list_never_passes_a_relation_filter() {
    let bare = common::without_relations();
    let query = ListQuery {
        sensitive_content: vec!["Safe".to_owned()],
        ..ListQuery::default()
    };
    let (online, offline) = block_on(async {
        let api = common::server().await;
        serve(&api, get("/books"), taken(&page_json(&[bare], 1))).await;
        let database = store();
        let online = started(&api.uri(), &database)
            .books(&ListQuery::default())
            .await;
        let offline = started(&closed_port(), &database).books(&query).await;
        (online, offline)
    })
    .expect("runtime");
    assert_eq!(titles(&online), ["Akira"]);
    assert_eq!(offline.expect("page").value.books.len(), 0);
}

/// The cache of a device that saw the three books, then a page of Akira with no relations.
async fn after_a_bare_page() -> Answer {
    let api = server_with_books().await;
    let database = store();
    let all = ListQuery::default();
    started(&api.uri(), &database)
        .books(&all)
        .await
        .expect("first");
    api.reset().await.expect("reset");
    let bare = page_json(&[common::without_relations()], 1);
    serve(&api, get("/books"), taken(&bare)).await;
    started(&api.uri(), &database)
        .books(&all)
        .await
        .expect("second");
    let by_author = ListQuery {
        authors: IdFilter {
            ids: vec![OTOMO.to_owned()],
            logic: Logic::All,
        },
        ..all
    };
    started(&closed_port(), &database).books(&by_author).await
}

#[test]
fn a_later_page_without_relations_keeps_the_relations_already_cached() {
    let offline = block_on(after_a_bare_page()).expect("runtime");
    assert_eq!(titles(&offline), ["Akira", "Berserk", "Claymore"]);
}

#[test]
fn a_failure_other_than_offline_is_returned_and_never_replaced_by_the_cache() {
    let answer = block_on(async {
        let api = server_with_books().await;
        let database = store();
        started(&api.uri(), &database)
            .books(&ListQuery::default())
            .await
            .expect("first");
        api.reset().await.expect("reset");
        serve(&api, get("/books"), ResponseTemplate::new(500)).await;
        started(&api.uri(), &database)
            .books(&ListQuery::default())
            .await
    })
    .expect("runtime");
    assert_eq!(
        answer.err(),
        Some(ContentError::Failed(ErrorCode::ServerError))
    );
}

#[test]
fn a_body_that_is_not_a_page_is_a_malformed_answer_and_caches_nothing() {
    let (answer, after) = block_on(async {
        let api = common::server().await;
        serve(
            &api,
            get("/books"),
            taken(&serde_json::json!({"data": "nope"})),
        )
        .await;
        let database = store();
        let answer = started(&api.uri(), &database)
            .books(&ListQuery::default())
            .await;
        let after = started(&closed_port(), &database)
            .books(&ListQuery::default())
            .await;
        (answer, after)
    })
    .expect("runtime");
    assert_eq!(
        answer.err(),
        Some(ContentError::Failed(ErrorCode::ServerError))
    );
    assert_eq!(after.err(), Some(ContentError::Offline));
}

#[test]
fn a_list_without_metadata_counts_its_own_books() {
    let page = block_on(async {
        let api = common::server().await;
        let body = serde_json::json!({"data": books()});
        serve(&api, get("/books"), taken(&body)).await;
        started(&api.uri(), &store())
            .books(&ListQuery::default())
            .await
    })
    .expect("runtime");
    let page = page.expect("page").value;
    assert_eq!((page.total, page.total_pages), (3, 1));
}
