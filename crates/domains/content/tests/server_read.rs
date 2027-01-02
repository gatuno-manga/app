//! The read mark of the server in the chapter list (#950, `BOOK-C25`): it is stored with the
//! chapter row of the user who asked, a list that does not say it is "not known" and takes
//! nothing back, and nobody reads the mark of another user.
//!
//! The lists start from the recorded answers of api v2.7.0: `chapters-read` is a user's, where each
//! item has `read`, and `chapters` a guest's, where none has.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::path::Path;
use std::sync::Arc;

use gatuno_content::{ChapterQuery, Content, Origin, ServerRead, Wiring, adapters::MIGRATIONS};
use gatuno_core::{ChapterId, ServerAddress};
use gatuno_http::{Config, Http};
use gatuno_preferences::SensitiveContent;
use gatuno_session::{Credentials, Session, TestAuth, Token};
use gatuno_store::{Database, Migration, MigrationSet, Tier};
use gatuno_testkit::{
    FakeSecretStore, HttpMock, block_on, recorded, recorded_first, recorded_with,
};
use serde_json::{Value, json};

use ServerRead::{Read, Unknown, Unread};
use common::{AKIRA, book_id, closed_port, details_json, get, serve, server, store, taken};

/// Access tokens that name two users and expire far ahead.
const ANA: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
const BRUNO: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIyMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";

const CHAPTERS: [&str; 3] = [
    "c0000000-0000-4000-8000-000000000001",
    "c0000000-0000-4000-8000-000000000002",
    "c0000000-0000-4000-8000-000000000003",
];

/// What a list says of the three chapters: `read` of each for a user, of none for a guest.
type Says = [Option<bool>; 3];

const GUEST: Says = [None; 3];

/// A chapter of the list as a user gets it with `read`, and as a guest gets it without.
fn item((chapter, read): (&str, Option<bool>)) -> Value {
    let guest = json!({"id": chapter, "contentType": "text"});
    let user = json!({"id": chapter, "contentType": "text", "read": read});
    let (name, own) = read.map_or(("chapters", guest), |_| ("chapters-read", user));
    recorded_first(name, &own).expect("recorded")
}

/// A device and a server whose list changes.
struct Device {
    api: HttpMock,
    database: Arc<Database>,
    session: Arc<Session>,
}

impl Device {
    async fn new() -> Self {
        let api = server().await;
        let address = ServerAddress::new("http://127.0.0.1:1").expect("address");
        let secrets = Arc::new(FakeSecretStore::new());
        let origin = address.origin().clone();
        let session = Session::with_auth_state(secrets, origin, &TestAuth::SignedOut);
        Self {
            api,
            database: store(),
            session: Arc::new(session.expect("session")),
        }
    }

    async fn of(token: &str) -> Self {
        let device = Self::new().await;
        device.sign_in(token);
        device
    }

    fn sign_in(&self, token: &str) {
        let address = ServerAddress::new("http://127.0.0.1:1").expect("address");
        let (access, refresh) = (Token::new(token), Token::new("refresh"));
        let held = Credentials::new(address.origin().clone(), access, refresh);
        self.session.store_sign_in(held).expect("sign in");
    }

    fn sign_out(&self) {
        self.session.detach().cleared().expect("cleared");
    }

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

    /// Opens the book while the list says `says`, and gives what the answer has.
    async fn lists(&self, says: Says) -> Vec<ServerRead> {
        self.api.reset().await.expect("reset");
        let akira = common::fixture(AKIRA, "Akira", ("manga", 1988, &[]));
        let route = format!("/books/{AKIRA}");
        serve(&self.api, get(&route), taken(&details_json(&akira))).await;
        let items: Vec<Value> = CHAPTERS.into_iter().zip(says).map(item).collect();
        let all = json!({"data": items, "nextCursor": null, "hasNextPage": false});
        let page = recorded_with("chapters", &all).expect("recorded");
        let route = format!("/books/{AKIRA}/chapters");
        serve(&self.api, get(&route), taken(&page)).await;
        let content = self.content(&self.api.uri());
        content.book_details(&book_id(AKIRA)).await.expect("book");
        reads(&content, Origin::Server).await
    }

    /// What the list has while the server cannot be reached.
    async fn offline(&self) -> Vec<ServerRead> {
        reads(&self.content(&closed_port()), Origin::Cache).await
    }

    /// Opens the first chapter by itself, whose answer never has the mark.
    async fn opens_the_first(&self) {
        let own = json!({"id": CHAPTERS[0], "bookId": AKIRA});
        let body = recorded_with("chapter-text", &own).expect("recorded");
        let route = format!("/chapters/{}", CHAPTERS[0]);
        serve(&self.api, get(&route), taken(&details_json(&body))).await;
        let content = self.content(&self.api.uri());
        let opened = content.chapter_manifest(&first()).await.expect("manifest");
        assert_eq!(opened.value.chapter.server_read, Unknown);
    }
}

fn first() -> ChapterId {
    ChapterId::new(CHAPTERS[0]).expect("id")
}

async fn reads(content: &Content, origin: Origin) -> Vec<ServerRead> {
    let listed = content.chapters(&ChapterQuery::new(book_id(AKIRA))).await;
    let listed = listed.expect("list");
    assert_eq!(listed.origin, origin);
    let mut chapters = listed.value.chapters;
    chapters.sort_by(|one, other| one.chapter_id.as_str().cmp(other.chapter_id.as_str()));
    chapters.iter().map(|each| each.server_read).collect()
}

fn run(scenario: impl Future<Output = ()>) {
    block_on(scenario).expect("runtime");
}

/// The chapters of a recorded list, whose book is given the id of the fixtures.
async fn recorded_reads(device: &Device, name: &str) -> Vec<ServerRead> {
    device.lists(GUEST).await;
    device.api.reset().await.expect("reset");
    let route = format!("/books/{AKIRA}/chapters");
    let body = recorded(name).expect("recorded");
    serve(&device.api, get(&route), taken(&body)).await;
    reads(&device.content(&device.api.uri()), Origin::Server).await
}

#[test]
fn the_recorded_list_of_a_user_has_the_marks_and_the_one_of_a_guest_has_none() {
    run(async {
        let device = Device::of(ANA).await;
        let listed = recorded_reads(&device, "chapters-read").await;
        assert_eq!(listed, [Read, Unread]);
        let guest = recorded_reads(&Device::new().await, "chapters-first").await;
        assert_eq!(guest, [Unknown; 2]);
    });
}

#[test]
fn the_mark_comes_with_the_list_and_is_the_last_known_one_offline() {
    run(async {
        let device = Device::of(ANA).await;
        let says = [Some(true), Some(false), Some(true)];
        assert_eq!(device.lists(says).await, [Read, Unread, Read]);
        assert_eq!(device.offline().await, [Read, Unread, Read]);
        let alone = device.content(&closed_port()).chapter(&first());
        assert_eq!(alone.expect("read").expect("row").server_read, Read);
    });
}

#[test]
fn a_later_list_replaces_the_mark_in_both_directions() {
    run(async {
        let device = Device::of(ANA).await;
        device.lists([Some(true), Some(false), Some(true)]).await;
        let next = [Some(false), Some(true), Some(true)];
        assert_eq!(device.lists(next).await, [Unread, Read, Read]);
        assert_eq!(device.offline().await, [Unread, Read, Read]);
    });
}

#[test]
fn a_list_that_does_not_say_it_takes_nothing_back_and_is_no_unread() {
    run(async {
        let device = Device::of(ANA).await;
        device.lists([Some(true), Some(false), Some(false)]).await;
        // The server took the token for none: what it says is a guest's list.
        assert_eq!(device.lists(GUEST).await, [Read, Unknown, Unknown]);
        assert_eq!(device.offline().await, [Read, Unread, Unread]);
    });
}

#[test]
fn the_answer_of_the_chapter_itself_keeps_the_mark_of_the_list() {
    run(async {
        let device = Device::of(ANA).await;
        device.lists([Some(true), Some(false), Some(false)]).await;
        device.opens_the_first().await;
        assert_eq!(device.offline().await, [Read, Unread, Unread]);
    });
}

#[test]
fn a_guest_has_no_mark() {
    run(async {
        let device = Device::new().await;
        assert_eq!(device.lists(GUEST).await, [Unknown; 3]);
        assert_eq!(device.offline().await, [Unknown; 3]);
    });
}

#[test]
fn the_marks_of_a_user_are_not_those_of_the_next_one_or_of_a_guest() {
    run(async {
        let device = Device::of(ANA).await;
        device.lists([Some(true); 3]).await;

        device.sign_out();
        assert_eq!(device.lists(GUEST).await, [Unknown; 3]);
        assert_eq!(device.offline().await, [Unknown; 3]);

        device.sign_in(BRUNO);
        assert_eq!(device.lists(GUEST).await, [Unknown; 3]);
        device.lists([Some(false); 3]).await;
        assert_eq!(device.offline().await, [Unread; 3]);

        device.sign_in(ANA);
        assert_eq!(device.offline().await, [Read; 3]);
    });
}

fn opened(root: &Path, migrations: &'static [Migration]) -> Database {
    let set = MigrationSet::new("gatuno-content", Tier::Domain, migrations);
    Database::open(root, &[set]).expect("store")
}

#[test]
fn a_chapter_stored_before_the_migration_stays_and_its_mark_is_not_known() {
    let root = tempfile::tempdir().expect("dir");
    let before = opened(root.path(), MIGRATIONS.get(..5).expect("five"));
    let seeded = before.connection().execute_batch(&format!(
        "INSERT INTO content_books (owner, id, title, title_folded, cached_at, last_accessed_at) \
             VALUES ('guest', '{AKIRA}', 'Akira', 'akira', 0, 0); \
         INSERT INTO content_chapters (owner, id, book_id, chapter_index, language_code, \
             content_type, cached_at, last_accessed_at) \
             VALUES ('guest', '{}', '{AKIRA}', 1, 'en', 'text', 0, 0);",
        CHAPTERS[0]
    ));
    seeded.expect("rows");
    drop(before);
    let database = Arc::new(opened(root.path(), MIGRATIONS));
    run(async {
        let content = common::started(&closed_port(), &database);
        let row = content.chapter(&first()).expect("read").expect("row");
        assert_eq!(row.server_read, Unknown);
    });
}
