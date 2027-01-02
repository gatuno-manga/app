//! The groups a chapter is credited to (#956): read from `GET /chapters/:id`, stored with the
//! manifest, and none in a manifest stored before.
//!
//! The groups are shaped like the `ScanGroup` entity of the api v2.7.0, which
//! `ChapterService.getChapter` joins: `{id, name, url}` with a null `url` for none.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::path::Path;
use std::sync::Arc;

use gatuno_content::adapters::MIGRATIONS;
use gatuno_content::{ChapterContent, Content, Manifest, SCAN_GROUP_NAME_LIMIT, ScanGroup};
use gatuno_core::{Ask, ChapterId};
use gatuno_store::{Database, MigrationSet, Migrations, Tier};
use gatuno_testkit::{HttpMock, block_on, recorded_with};
use serde_json::{Value, json};

use common::{AKIRA, book_id, closed_port, get, serve, server, started, store, taken};

const CHAPTER: &str = "c0000000-0000-4000-8000-000000000001";

fn chapter_id() -> ChapterId {
    ChapterId::new(CHAPTER).expect("id")
}

/// The recorded text chapter with the given `scanGroups`; without the field for `None`, as an api
/// before v2.7.0 sends it.
fn body(groups: Option<&Value>) -> Value {
    let changes = json!({"id": CHAPTER, "bookId": AKIRA, "scanGroups": groups});
    let mut body = recorded_with("chapter-text", &changes).expect("recorded");
    if groups.is_none() {
        body.as_object_mut().expect("object").remove("scanGroups");
    }
    body
}

/// The content object over `database` with the book cached, so that its chapters are.
async fn opened(api: &HttpMock, database: &Arc<Database>) -> Content {
    let akira = common::fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    let route = format!("/books/{AKIRA}");
    serve(api, get(&route), taken(&common::details_json(&akira))).await;
    let content = started(&api.uri(), database);
    content.book_details(&book_id(AKIRA)).await.expect("book");
    content
}

/// The manifest of a chapter answered with `body`, and the copy a start without the server has.
async fn read_and_stored(body: &Value) -> (Manifest, Manifest) {
    let (api, database) = (server().await, store());
    let content = opened(&api, &database).await;
    serve(&api, get(&format!("/chapters/{CHAPTER}")), taken(body)).await;
    let read = content.chapter_manifest(&chapter_id()).await;
    let stored = started(&closed_port(), &database).stored_manifest(&chapter_id());
    let stored = stored.expect("cache").expect("a stored manifest");
    (read.expect("chapter").value, stored)
}

fn group(name: &str, link: Option<&str>) -> ScanGroup {
    ScanGroup::new(name, link).expect("a named group")
}

/// Checks that the groups are `expected` in the answer and in the stored copy.
fn has_groups(groups: Option<&Value>, expected: &[ScanGroup]) {
    let (read, stored) = block_on(read_and_stored(&body(groups))).expect("runtime");
    assert_eq!(read.scan_groups, expected, "read from {groups:?}");
    assert_eq!(stored, read, "stored from {groups:?}");
}

#[test]
fn an_answer_that_names_no_group_has_none() {
    has_groups(None, &[]);
    has_groups(Some(&json!([])), &[]);
    has_groups(Some(&Value::Null), &[]);
}

#[test]
fn the_groups_keep_the_order_of_the_answer() {
    let groups = json!([
        {"id": "0199cccc-0000-7000-8000-000000000002", "name": "Zeta", "url": "https://zeta.example/"},
        {"id": "0199cccc-0000-7000-8000-000000000001", "name": "Alpha", "url": null},
    ]);
    let expected = [
        group("Zeta", Some("https://zeta.example/")),
        group("Alpha", None),
    ];
    has_groups(Some(&groups), &expected);
}

#[test]
fn only_a_web_address_is_a_link() {
    let groups = json!([
        {"id": "1", "name": "Missing"},
        {"id": "2", "name": "Script", "url": "javascript:alert(1)"},
        {"id": "3", "name": "Intent", "url": "intent://scan.example#Intent;scheme=https;end"},
        {"id": "4", "name": "Plain", "url": "http://scan.example"},
    ]);
    let expected = [
        group("Missing", None),
        group("Script", None),
        group("Intent", None),
        group("Plain", Some("http://scan.example")),
    ];
    has_groups(Some(&groups), &expected);
}

#[test]
fn a_long_name_is_cut_and_a_group_with_no_name_is_left_out() {
    let groups = json!([
        {"id": "1", "name": "  "},
        {"id": "2", "name": format!(" {}", "é".repeat(255)), "url": null},
    ]);
    let (read, _) = block_on(read_and_stored(&body(Some(&groups)))).expect("runtime");
    let names: Vec<_> = read.scan_groups.iter().map(ScanGroup::name).collect();
    assert_eq!(names, ["é".repeat(SCAN_GROUP_NAME_LIMIT)]);
}

#[test]
fn a_malformed_credit_does_not_keep_the_chapter_from_opening() {
    let groups = json!([null, 7, {"id": "1"}, {"name": 1}, {"name": "Good", "url": 5}]);
    has_groups(Some(&groups), &[group("Good", None)]);
    has_groups(Some(&json!("Alpha")), &[]);
}

async fn stored_after_an_answer(content: &Content) -> Vec<ScanGroup> {
    let chapter = chapter_id();
    let asked = content.chapter_manifest_asking(&chapter, Ask::ServerOnly);
    asked.await.expect("chapter");
    let stored = content.stored_manifest(&chapter).expect("cache");
    stored.expect("manifest").scan_groups
}

#[test]
fn a_new_answer_replaces_the_stored_groups() {
    let replaced = async {
        let (api, database) = (server().await, store());
        let content = opened(&api, &database).await;
        let route = format!("/chapters/{CHAPTER}");
        let before = json!([{"id": "1", "name": "Old", "url": null}]);
        let once = get(&route).respond_with(taken(&body(Some(&before))));
        once.up_to_n_times(1).mount(api.server()).await;
        serve(&api, get(&route), taken(&body(Some(&json!([]))))).await;
        [
            stored_after_an_answer(&content).await,
            stored_after_an_answer(&content).await,
        ]
    };
    let stored = block_on(replaced).expect("runtime");
    assert_eq!(stored, [vec![group("Old", None)], Vec::new()]);
}

/// A store at the version before the groups, with one text chapter in it.
fn store_of_before(root: &Path) {
    let added = MIGRATIONS.iter().position(|step| step.version == 7);
    let before = &MIGRATIONS[..added.expect("the migration of the groups")];
    let set = MigrationSet::new("gatuno-content", Tier::Domain, before);
    let database = Database::open(root, &[set]).expect("store");
    let seeded = database.connection().execute_batch(&format!(
        "INSERT INTO content_books (owner, id, title, title_folded, cached_at, last_accessed_at) \
             VALUES ('guest', '{AKIRA}', 'Akira', 'akira', 0, 0); \
         INSERT INTO content_chapters (owner, id, book_id, chapter_index, language_code, \
             content_type, cached_at, last_accessed_at) \
             VALUES ('guest', '{CHAPTER}', '{AKIRA}', 1, 'en', 'text', 0, 0); \
         INSERT INTO content_manifests (owner, chapter_id, kind, text_format, text_content, \
             cached_at) VALUES ('guest', '{CHAPTER}', 'text', 'plain', 'Hello', 0);"
    ));
    seeded.expect("rows");
}

#[test]
fn a_manifest_stored_before_the_groups_is_read_with_none() {
    let root = tempfile::tempdir().expect("dir");
    store_of_before(root.path());
    let found = async {
        let database = Database::open(root.path(), &[Content::set()]).expect("store");
        let content = started(&closed_port(), &Arc::new(database));
        content.stored_manifest(&chapter_id())
    };
    let manifest = block_on(found).expect("runtime").expect("cache");
    let manifest = manifest.expect("the manifest is kept");
    assert!(matches!(manifest.content, ChapterContent::Text { .. }));
    assert_eq!(manifest.scan_groups, []);
}
