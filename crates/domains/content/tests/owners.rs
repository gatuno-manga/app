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

use gatuno_content::{ChapterQuery, Content, ContentError, ListQuery, Origin, Wiring};
use gatuno_core::{ChapterId, ServerAddress};
use gatuno_http::{Config, Http};
use gatuno_preferences::SensitiveContent;
use gatuno_session::{Credentials, SecretStore, Session, TestAuth, Token};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::{FakeSecretStore, HttpMock, block_on};
use serde_json::{Value, json};

use common::{AKIRA, book_id, closed_port, get, page_json, serve, server, taken};

/// Access tokens that name two users and expire far ahead, and a second one of the first user.
const ANA: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
const ANA_RENEWED: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.renewed";
const BRUNO: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";

const CHAPTER: &str = "c0000000-0000-4000-8000-000000000001";

/// Every read of the crate that can answer from the cache: the ones that ask the server first,
/// then the ones that ask the cache alone.
const EVERY_READ: [&str; 10] = [
    "books",
    "book_details",
    "chapters",
    "chapter_manifest",
    "tags",
    "authors",
    "book",
    "chapter",
    "book_chapters",
    "stored_manifest",
];

fn enveloped(data: &Value) -> Value {
    json!({"data": data, "meta": null, "links": null})
}

/// The chapter list of the book: `BookChaptersCursorPageDto` with one item.
fn chapter_list(title: &str) -> Value {
    let item = json!({"id": CHAPTER, "title": title, "index": 1, "languageCode": "pt-BR",
                      "contentType": "text", "scrapingStatus": "ready"});
    json!({"data": [item], "nextCursor": null, "hasNextPage": false,
           "availableLanguages": ["pt-BR"]})
}

/// A server with one book of the title, its one chapter, and the two lists.
async fn serving(title: &str) -> HttpMock {
    let api = server().await;
    let book = common::fixture(AKIRA, title, ("manga", 1988, &[]));
    let chapter = json!({"id": CHAPTER, "bookId": AKIRA, "title": title, "index": 1,
                         "languageCode": "pt-BR", "contentType": "text", "content": title,
                         "contentFormat": "markdown", "scrapingStatus": "ready"});
    let names = enveloped(&json!([{"id": common::ACTION, "name": title}]));
    for (route, body) in [
        (
            "/books".to_owned(),
            page_json(std::slice::from_ref(&book), 1),
        ),
        (format!("/books/{AKIRA}"), enveloped(&book)),
        (format!("/books/{AKIRA}/chapters"), chapter_list(title)),
        (format!("/chapters/{CHAPTER}"), enveloped(&chapter)),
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
fn read_cache(content: &Content) -> [Option<String>; 4] {
    let (book, chapter) = (book_id(AKIRA), ChapterId::new(CHAPTER).expect("id"));
    let found = content.chapter(&chapter).expect("chapter");
    let manifest = content.stored_manifest(&chapter).expect("manifest");
    [
        content.book(&book).expect("book").map(|each| each.title),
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
