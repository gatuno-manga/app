//! Whose rows a cache read answers with (#804): only those the user of the session stored, from
//! the moment the session changes and whatever the wipe of the sign-out did or did not do yet.
//!
//! The real `gatuno-session` and a store on disk. No test here waits for a wipe: each one looks
//! at the reads while the rows of somebody else are still stored.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::path::Path;
use std::sync::Arc;

use gatuno_content::{
    ChapterQuery, Content, ContentError, ListQuery, Origin, ScrapingStatus, Wiring,
};
use gatuno_core::{ChapterId, ServerAddress};
use gatuno_http::{Config, Http};
use gatuno_preferences::SensitiveContent;
use gatuno_session::{Credentials, SecretStore, Session, TestAuth, Token};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on, recorded_first, recorded_with};
use serde_json::{Value, json};

use common::{AKIRA, book_id, closed_port, get, page_json, serve, server, taken};

/// Access tokens that name two users and expire far ahead, and a second one of the first user.
const ANA: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
const ANA_RENEWED: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.renewed";
const BRUNO: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";

const CHAPTER: &str = "c0000000-0000-4000-8000-000000000001";

/// Every read of the crate that can answer from the cache: the ones that ask the server first,
/// then the ones that ask the cache alone.
const EVERY_READ: [&str; 11] = [
    "books",
    "book_details",
    "chapters",
    "chapter_manifest",
    "tags",
    "authors",
    "book",
    "faces",
    "chapter",
    "book_chapters",
    "stored_manifest",
];

/// The chapter list of the book: `BookChaptersCursorPageDto` with one item.
fn chapter_list(title: &str) -> Value {
    let item = recorded_first(
        "chapters",
        &json!({"id": CHAPTER, "title": title, "index": 1, "languageCode": "pt-BR",
                      "contentType": "text", "scrapingStatus": "ready"}),
    )
    .expect("recorded");
    recorded_with(
        "chapters",
        &json!({"data": [item], "nextCursor": null, "hasNextPage": false,
           "availableLanguages": ["pt-BR"]}),
    )
    .expect("recorded")
}

fn chapter_json(title: &str) -> Value {
    recorded_with(
        "chapter-text",
        &json!({"id": CHAPTER, "bookId": AKIRA, "title": title, "index": "1.00000",
                         "languageCode": "pt-BR", "contentType": "text", "content": title,
                         "contentFormat": "markdown", "scrapingStatus": "ready"}),
    )
    .expect("recorded")
}

/// A server with one book of the title, its one chapter, and the two lists.
async fn serving(title: &str) -> HttpMock {
    let api = server().await;
    let book = common::fixture(AKIRA, title, ("manga", 1988, &[]));
    let chapter = chapter_json(title);
    let names = json!([{"id": common::ACTION, "name": title}]);
    for (route, body) in [
        (
            "/books".to_owned(),
            page_json(std::slice::from_ref(&book), 1),
        ),
        (format!("/books/{AKIRA}"), book),
        (format!("/books/{AKIRA}/chapters"), chapter_list(title)),
        (format!("/chapters/{CHAPTER}"), chapter),
        ("/tags".to_owned(), names.clone()),
        ("/authors".to_owned(), names),
    ] {
        serve(&api, get(&route), taken(&body)).await;
    }
    api
}

/// One run of the app: the store on disk and the session, restored from the secret store.
struct Run {
    database: Arc<Database>,
    session: Arc<Session>,
}

impl Run {
    fn start(root: &Path, secrets: &Arc<FakeSecretStore>) -> Self {
        let database = Database::open(root, &[Content::set()]).expect("store");
        let secrets: Arc<dyn SecretStore> = Arc::<FakeSecretStore>::clone(secrets);
        let session = Session::with_auth_state(secrets, origin(), &TestAuth::SignedOut);
        Self {
            database: Arc::new(database),
            session: Arc::new(session.expect("session")),
        }
    }

    fn sign_in(&self, token: &str) {
        let saved = self.session.store_sign_in(credentials(token));
        saved.expect("sign in");
    }

    /// The content object of this run, with a client of `server`.
    fn content(&self, server: &str) -> Content {
        let address = ServerAddress::new(server).expect("address");
        let config = Config::new(Arc::clone(&self.session), Some(address), "device-1");
        Content::build(Wiring {
            database: Arc::clone(&self.database),
            session: Arc::clone(&self.session),
            http: Arc::new(Http::build(config).expect("client")),
            settings: common::settings(SensitiveContent::Shown),
        })
    }

    /// Everything [`EVERY_READ`] answers with, stored by the user of the session.
    async fn load_all(&self, title: &str) {
        let api = serving(title).await;
        let loaded = titles(&self.content(&api.uri()), Origin::Server).await;
        let expected = EVERY_READ.map(|read| (read, title.to_owned()));
        assert_eq!(loaded, expected);
    }

    /// What each read answers with while the server cannot be reached.
    async fn offline(&self) -> Vec<(&'static str, String)> {
        titles(&self.content(&closed_port()), Origin::Cache).await
    }

    /// Makes every delete of a book fail, as a store that cannot be written.
    fn break_wipes(&self) {
        let sql = "CREATE TRIGGER keep BEFORE DELETE ON content_books \
                   BEGIN SELECT RAISE(ABORT, 'no'); END;";
        let broken = self.database.connection().execute_batch(sql);
        broken.expect("trigger");
        let wiped = self.database.connection();
        wiped
            .execute("DELETE FROM content_books", [])
            .expect_err("the wipe fails");
    }
}

fn origin() -> gatuno_core::ServerOrigin {
    let address = ServerAddress::new("http://127.0.0.1:1").expect("address");
    address.origin().clone()
}

fn credentials(token: &str) -> Credentials {
    Credentials::new(origin(), Token::new(token), Token::new("refresh"))
}

/// The value of an answer, which says it came from `origin`; nothing for the offline miss.
fn value_of<T>(
    answer: Result<gatuno_content::Loaded<T>, ContentError>,
    origin: Origin,
) -> Option<T> {
    match answer {
        Ok(loaded) => {
            assert_eq!(loaded.origin, origin);
            Some(loaded.value)
        }
        Err(error) => {
            assert_eq!(error, ContentError::Offline);
            None
        }
    }
}

fn first_title(found: &[gatuno_content::Chapter]) -> Option<String> {
    found.first().and_then(|each| each.title.clone())
}

fn first_name(found: Option<Vec<gatuno_content::Named>>) -> Option<String> {
    found?.first().map(|each| each.name.clone())
}

/// The titles of the reads that ask the server first, in the order of [`EVERY_READ`].
async fn read_through(content: &Content, origin: Origin) -> [Option<String>; 6] {
    let (book, chapter) = (book_id(AKIRA), ChapterId::new(CHAPTER).expect("id"));
    let query = ChapterQuery::new(book.clone());
    let books = value_of(content.books(&ListQuery::default()).await, origin);
    let details = value_of(content.book_details(&book).await, origin);
    let chapters = value_of(content.chapters(&query).await, origin);
    let manifest = value_of(content.chapter_manifest(&chapter).await, origin);
    [
        books.and_then(|page| page.books.first().map(|each| each.title.clone())),
        details.map(|each| each.title),
        chapters.and_then(|page| first_title(&page.chapters)),
        manifest.and_then(|each| each.chapter.title),
        first_name(value_of(content.tags().await, origin)),
        first_name(value_of(content.authors().await, origin)),
    ]
}

/// The titles of the reads that ask the cache alone, in the order of [`EVERY_READ`].
fn read_cache(content: &Content) -> [Option<String>; 5] {
    let (book, chapter) = (book_id(AKIRA), ChapterId::new(CHAPTER).expect("id"));
    let found = content.chapter(&chapter).expect("chapter");
    let faces = content.faces(std::slice::from_ref(&book)).expect("faces");
    let manifest = content.stored_manifest(&chapter).expect("manifest");
    [
        content.book(&book).expect("book").map(|each| each.title),
        faces.into_iter().next().map(|each| each.title),
        found.and_then(|each| each.title),
        first_title(&content.book_chapters(&book).expect("chapters")),
        manifest.and_then(|each| each.chapter.title),
    ]
}

/// The title each read answers with, without the reads that answer with nothing.
async fn titles(content: &Content, origin: Origin) -> Vec<(&'static str, String)> {
    let through = read_through(content, origin).await;
    let found = through.into_iter().chain(read_cache(content));
    EVERY_READ
        .into_iter()
        .zip(found)
        .filter_map(|(read, title)| title.map(|title| (read, title)))
        .collect()
}

/// Every read answers with `title`.
fn everything(title: &str) -> Vec<(&'static str, String)> {
    EVERY_READ.map(|read| (read, title.to_owned())).to_vec()
}

/// A store directory and a secret store that outlive a run.
fn device() -> (tempfile::TempDir, Arc<FakeSecretStore>) {
    let root = tempfile::tempdir().expect("dir");
    (root, Arc::new(FakeSecretStore::new()))
}

#[test]
fn a_guest_reads_nothing_of_the_user_who_signed_out_before_the_wipe_ran() {
    block_on(async {
        let (root, secrets) = device();
        let run = Run::start(root.path(), &secrets);
        run.sign_in(ANA);
        run.load_all("Of Ana").await;
        assert_eq!(run.offline().await, everything("Of Ana"));

        // Steps 1 and 2 of the sign-out; the wipe of step 3 has not run.
        run.session.detach().cleared().expect("cleared");

        assert_eq!(run.offline().await, []);
    })
    .expect("runtime");
}

#[test]
fn a_guest_reads_nothing_after_a_wipe_that_failed_nor_after_the_next_start() {
    block_on(async {
        let (root, secrets) = device();
        let run = Run::start(root.path(), &secrets);
        run.sign_in(ANA);
        run.load_all("Of Ana").await;
        run.session.detach().cleared().expect("cleared");
        run.break_wipes();
        assert_eq!(run.offline().await, []);
        drop(run);

        let next = Run::start(root.path(), &secrets);
        assert_eq!(next.offline().await, []);
    })
    .expect("runtime");
}

#[test]
fn a_user_who_replaces_another_reads_nothing_of_theirs_before_the_wipe_ran() {
    block_on(async {
        let (root, secrets) = device();
        let run = Run::start(root.path(), &secrets);
        run.sign_in(ANA);
        run.load_all("Of Ana").await;

        run.sign_in(BRUNO);
        assert_eq!(run.offline().await, []);

        // The same book and chapter stored by the second user do not change the copy of the first.
        run.load_all("Of Bruno").await;
        assert_eq!(run.offline().await, everything("Of Bruno"));
        run.sign_in(ANA);
        assert_eq!(run.offline().await, everything("Of Ana"));
    })
    .expect("runtime");
}

#[test]
fn a_guest_has_a_cache_of_their_own() {
    block_on(async {
        let (root, secrets) = device();
        let run = Run::start(root.path(), &secrets);
        run.load_all("Of the guest").await;
        assert_eq!(run.offline().await, everything("Of the guest"));

        run.sign_in(ANA);
        assert_eq!(run.offline().await, []);
        run.load_all("Of Ana").await;
        run.session.detach().cleared().expect("cleared");

        assert_eq!(run.offline().await, everything("Of the guest"));
    })
    .expect("runtime");
}

#[test]
fn the_same_user_reads_offline_after_a_token_refresh_and_after_a_restart() {
    block_on(async {
        let (root, secrets) = device();
        let run = Run::start(root.path(), &secrets);
        run.sign_in(ANA);
        run.load_all("Of Ana").await;

        let renewed = run.session.store_rotated(credentials(ANA_RENEWED));
        renewed.expect("refresh");
        assert_eq!(run.offline().await, everything("Of Ana"));
        drop(run);

        let next = Run::start(root.path(), &secrets);
        assert_eq!(next.offline().await, everything("Of Ana"));
    })
    .expect("runtime");
}

/// What one user's server answers for the shared book and for the list.
struct Copy {
    tag: &'static str,
    author: &'static str,
    classes: &'static [&'static str],
    pages: &'static [&'static str],
    books: &'static [&'static str],
}

const OF_ANA: Copy = Copy {
    tag: "tag-ana",
    author: "author-ana",
    classes: &["violence"],
    pages: &["https://cdn.example/a1.webp", "https://cdn.example/a2.webp"],
    books: &[AKIRA, common::BERSERK, common::CLAYMORE],
};

const OF_BRUNO: Copy = Copy {
    tag: "tag-bruno",
    author: "author-bruno",
    classes: &[],
    pages: &["https://cdn.example/b1.webp"],
    books: &[AKIRA],
};

/// The shared book as `copy` has it; the other books of a list have no tag of the tests.
fn book_of(copy: &Copy, book: &str) -> Value {
    let mut found = common::fixture(book, "T", ("manga", 1988, copy.classes));
    if book == AKIRA {
        found["tags"] = json!([{"id": copy.tag, "name": copy.tag}]);
        found["authors"] = json!([{"id": copy.author, "name": copy.author}]);
    }
    found
}

/// Stores the copy of the user of the session: the list, then the manifest of the chapter.
async fn load_copy(run: &Run, copy: &Copy) {
    let api = server().await;
    let books: Vec<Value> = copy.books.iter().map(|book| book_of(copy, book)).collect();
    let total = u32::try_from(books.len()).expect("total");
    let pages = copy.pages.iter().zip(1_u32..);
    let pages: Vec<Value> = pages
        .map(|(url, number)| json!({"id": number, "index": number, "path": url}))
        .collect();
    let chapter = recorded_with(
        "chapter-images",
        &json!({"id": CHAPTER, "bookId": AKIRA, "title": "T", "index": "1.00000",
                         "languageCode": "pt-BR", "contentType": "image",
                         "scrapingStatus": "ready", "pages": pages}),
    )
    .expect("recorded");
    serve(&api, get("/books"), taken(&page_json(&books, total))).await;
    let route = format!("/chapters/{CHAPTER}");
    serve(&api, get(&route), taken(&chapter)).await;
    let content = run.content(&api.uri());
    let listed = content.books(&ListQuery::default()).await;
    listed.expect("books");
    let chapter = ChapterId::new(CHAPTER).expect("id");
    content.chapter_manifest(&chapter).await.expect("manifest");
}

/// How many cached books a query finds, by its total and by its rows.
async fn found(content: &Content, query: ListQuery) -> (u32, usize) {
    let page = value_of(content.books(&query).await, Origin::Cache).expect("page");
    (page.total, page.books.len())
}

fn ids(text: &str) -> gatuno_content::IdFilter {
    gatuno_content::IdFilter {
        ids: vec![text.to_owned()],
        logic: gatuno_content::Logic::Any,
    }
}

/// The user of the session reads `own` and nothing of `other`.
async fn assert_reads(run: &Run, own: &Copy, other: &Copy) {
    let content = run.content(&closed_port());
    let all = own.books.len();
    assert_eq!(found(&content, ListQuery::default()).await, count(all));
    // Only the shared book has the tag and the author of its copy.
    let rest = all.saturating_sub(1);
    assert_eq!(by_relations(&content, own).await, [1, rest, 1].map(count));
    assert_eq!(by_relations(&content, other).await, [0, all, 0].map(count));
    assert_classes(&content, own).await;
    assert_copy(&content, own);
}

/// A total and as many rows.
fn count(total: usize) -> (u32, usize) {
    (u32::try_from(total).expect("total"), total)
}

/// What the filters on the tag, on the lack of the tag and on the author of `copy` find.
async fn by_relations(content: &Content, copy: &Copy) -> [(u32, usize); 3] {
    let tagged = ListQuery {
        tags: ids(copy.tag),
        ..ListQuery::default()
    };
    let untagged = ListQuery {
        exclude_tags: ids(copy.tag),
        ..ListQuery::default()
    };
    let authored = ListQuery {
        authors: ids(copy.author),
        ..ListQuery::default()
    };
    [
        found(content, tagged).await,
        found(content, untagged).await,
        found(content, authored).await,
    ]
}

/// The two sides of the sensitive-content filter, whose clauses are apart.
async fn assert_classes(content: &Content, own: &Copy) {
    let classed = |name: &str| ListQuery {
        sensitive_content: vec![name.to_owned()],
        ..ListQuery::default()
    };
    let (all, violent) = (own.books.len(), !own.classes.is_empty());
    let (safe, unsafe_ones) = if violent { (0, all) } else { (all, 0) };
    assert_eq!(found(content, classed("Safe")).await.1, safe);
    assert_eq!(found(content, classed("violence")).await.1, unsafe_ones);
}

/// The relations of the shared book and the pages of its chapter.
fn assert_copy(content: &Content, own: &Copy) {
    let book = content.book(&book_id(AKIRA)).expect("read").expect("book");
    let relations = book.relations.expect("relations");
    let names = |found: &[gatuno_content::Named]| -> Vec<String> {
        found.iter().map(|each| each.name.clone()).collect()
    };
    assert_eq!(names(&relations.tags), [own.tag]);
    assert_eq!(names(&relations.authors), [own.author]);
    assert_eq!(relations.sensitive_content, own.classes);
    let chapter = ChapterId::new(CHAPTER).expect("id");
    let manifest = content.stored_manifest(&chapter).expect("read");
    let gatuno_content::ChapterContent::Images { pages } = manifest.expect("stored").content else {
        panic!("not images");
    };
    let urls: Vec<&str> = pages.iter().map(|page| page.url.as_str()).collect();
    assert_eq!(urls, own.pages);
}

#[test]
fn two_users_with_different_copies_of_a_book_each_read_their_own() {
    block_on(async {
        let (root, secrets) = device();
        let run = Run::start(root.path(), &secrets);
        run.sign_in(ANA);
        load_copy(&run, &OF_ANA).await;
        run.sign_in(BRUNO);
        load_copy(&run, &OF_BRUNO).await;
        assert_reads(&run, &OF_BRUNO, &OF_ANA).await;
        // The writes of the second user took nothing from the copy of the first.
        run.sign_in(ANA);
        assert_reads(&run, &OF_ANA, &OF_BRUNO).await;
    })
    .expect("runtime");
}

impl Run {
    /// How many rows of the table were read since they were aged, for each owner.
    fn read_since(&self, table: &str) -> Vec<i64> {
        let sql =
            format!("SELECT SUM(last_accessed_at > 0) FROM {table} GROUP BY owner ORDER BY owner");
        let connection = self.database.connection();
        let mut statement = connection.prepare(&sql).expect("statement");
        let rows = statement.query_map([], |row| row.get(0)).expect("rows");
        let counts = rows.map(|row| row.expect("count")).collect();
        drop(statement);
        drop(connection);
        counts
    }
}

#[test]
fn a_read_does_not_mark_the_copy_of_another_user_as_read() {
    block_on(async {
        let (root, secrets) = device();
        let run = Run::start(root.path(), &secrets);
        run.sign_in(ANA);
        load_copy(&run, &OF_ANA).await;
        run.sign_in(BRUNO);
        load_copy(&run, &OF_BRUNO).await;
        let aged = run.database.connection().execute_batch(
            "UPDATE content_books SET last_accessed_at = 0; \
             UPDATE content_chapters SET last_accessed_at = 0;",
        );
        aged.expect("aged");

        assert_copy(&run.content(&closed_port()), &OF_BRUNO);

        // Ana's id sorts before Bruno's.
        assert_eq!(run.read_since("content_books"), [0, 1]);
        assert_eq!(run.read_since("content_chapters"), [0, 1]);
    })
    .expect("runtime");
}

/// The list of the book while the server scrapes its chapter again.
async fn scraping_again() -> HttpMock {
    let api = server().await;
    let book = common::fixture(AKIRA, "Akira", ("manga", 1988, &[]));
    let mut list = chapter_list("Akira");
    list["data"][0]["scrapingStatus"] = json!("process");
    serve(&api, get(&format!("/books/{AKIRA}")), taken(&book)).await;
    serve(&api, get(&format!("/books/{AKIRA}/chapters")), taken(&list)).await;
    api
}

/// The status of the chapter in a fetched list, then in the cached one.
async fn statuses(content: &Content) -> [Option<ScrapingStatus>; 2] {
    content.book_details(&book_id(AKIRA)).await.expect("book");
    let list = content.chapters(&ChapterQuery::new(book_id(AKIRA))).await;
    let listed = list.expect("list").value.chapters[0].status;
    let cached = content.book_chapters(&book_id(AKIRA)).expect("read")[0].status;
    [listed, cached]
}

#[test]
fn a_chapter_one_user_read_is_not_kept_ready_for_another() {
    let (ana, bruno) = block_on(async {
        let (root, secrets) = device();
        let run = Run::start(root.path(), &secrets);
        run.sign_in(ANA);
        run.load_all("Ana's").await;
        let api = scraping_again().await;
        let content = run.content(&api.uri());
        let ana = statuses(&content).await;
        run.sign_in(BRUNO);
        (ana, statuses(&content).await)
    })
    .expect("runtime");
    assert_eq!(ana, [Some(ScrapingStatus::Ready); 2]);
    assert_eq!(bruno, [Some(ScrapingStatus::Processing); 2]);
}
