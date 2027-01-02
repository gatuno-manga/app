//! The page over the real `downloads`, `content` and `session`, on an in-memory store: nothing
//! answers at the address of the server.

use std::sync::Arc;

use gatuno_content::{Content, StoredCovers, Wiring as ContentWiring};
use gatuno_core::{ChapterId, ServerAddress, UserId};
use gatuno_downloads::{
    ByteCount, Downloads, Failure, FileName, FileRecord, Owner, Record, Records, Request,
    SessionScopes, State as Download, StoredRecords, Wiring as DownloadsWiring,
};
use gatuno_http::{Config, Http};
use gatuno_images::{Directories, Images};
use gatuno_library::domain::{BookRow, Page, Sort};
use gatuno_library::{Library, Screen, Wiring};
use gatuno_session::{Credentials, Session, TestAuth, Token};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::{FakeSecretStore, in_memory_store};
use tempfile::TempDir;
use tokio::runtime::Handle;

use super::fakes::{book, run, until};

/// The access token of [`ANA_ID`], which expires far ahead.
const ANA: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
const ANA_ID: &str = "123e4567-e89b-12d3-a456-426614174000";

struct Rig {
    library: Library,
    session: Arc<Session>,
    database: Arc<Database>,
    records: StoredRecords,
    root: TempDir,
}

fn chapter(number: u32) -> ChapterId {
    ChapterId::new(&format!("c0000000-0000-4000-8000-{number:012}")).expect("id")
}

fn session() -> Arc<Session> {
    let address = ServerAddress::new("http://127.0.0.1:1").expect("address");
    let (secrets, origin) = (FakeSecretStore::new(), address.origin().clone());
    let session = Session::with_auth_state(Arc::new(secrets), origin, &TestAuth::SignedOut);
    Arc::new(session.expect("session"))
}

#[expect(
    clippy::too_many_lines,
    reason = "the wiring of the parts is one list, as in the start of the app"
)]
fn rig() -> Rig {
    let sets = [Content::set(), Downloads::set(), Images::set()];
    let database = Arc::new(in_memory_store(&sets).expect("store"));
    let root = TempDir::new().expect("dir");
    let session = session();
    let address = ServerAddress::new("http://127.0.0.1:1").expect("address");
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    let http = Arc::new(Http::build(config).expect("client"));
    let file = root.path().join("settings.json");
    let settings = gatuno_preferences::open(file, Arc::new(FakeSecretStore::new()));
    let content = Arc::new(Content::build(ContentWiring {
        database: Arc::clone(&database),
        session: Arc::clone(&session),
        http: Arc::clone(&http),
        settings: Arc::new(settings),
    }));
    let directories = Directories {
        covers: root.path().join("covers"),
        pages: root.path().join("pages"),
    };
    let images = Images::build(directories, Arc::clone(&database), Arc::clone(&http));
    let covers = StoredCovers::new(Arc::clone(&database), Arc::new(images));
    let downloads = Downloads::build(DownloadsWiring {
        database: Arc::clone(&database),
        content: Arc::clone(&content),
        covers: Arc::new(covers),
        directory: root.path().join("downloads"),
        session: Arc::clone(&session),
    });
    let library = Library::build(Wiring {
        downloads: Arc::new(downloads),
        content,
        session: Arc::clone(&session),
        http,
        runtime: Handle::current(),
    });
    let scopes = SessionScopes::new(Arc::clone(&session));
    let records = StoredRecords::new(Arc::clone(&database), Arc::new(scopes));
    Rig {
        library,
        session,
        database,
        records,
        root,
    }
}

fn ana() -> Owner {
    Owner::User(UserId::new(ANA_ID).expect("id"))
}

impl Rig {
    /// The book of `number` in the cache of `owner`.
    fn shelve(&self, number: u32, (owner, title): (&Owner, &str)) {
        let sql = "INSERT INTO content_books (owner, id, title, title_folded, cover, \
                   total_chapters, cached_at, last_accessed_at) \
                   VALUES (?1, ?2, ?3, ?3, '/c.webp', 9, 0, 0)";
        let values = (owner.as_text(), book(number).to_string(), title);
        let added = self.database.connection().execute(sql, values);
        assert_eq!(added.expect("row"), 1);
    }

    /// A chapter of the book of the same number, with one file of `size` bytes on the disk.
    fn hold(&self, (number, size): (u32, usize), (owner, state): (&Owner, Download)) {
        let name = FileName::new("1.webp").expect("name");
        let path = self.file(number);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, vec![0_u8; size]).expect("file");
        let length = Some(ByteCount::new(u64::try_from(size).expect("size")));
        let record = Record {
            owner: owner.clone(),
            state,
            files: vec![FileRecord { name, length }],
            ..Record::queued(chapter(number), book(number))
        };
        self.records.save(&record).expect("save");
    }

    fn file(&self, number: u32) -> std::path::PathBuf {
        let directory = self.root.path().join("downloads");
        directory.join(chapter(number).as_str()).join("1.webp")
    }

    fn sign_in(&self) {
        let address = ServerAddress::new("http://127.0.0.1:1").expect("address");
        let (access, refresh) = (Token::new(ANA), Token::new("refresh"));
        let held = Credentials::new(address.origin().clone(), access, refresh);
        self.session.store_sign_in(held).expect("sign in");
    }

    fn open(&self) -> Screen {
        self.library.open_downloads(Sort::Largest)
    }
}

fn titles(page: &Page) -> Vec<Option<&str>> {
    let titles = page.books.iter().map(|row: &BookRow| row.title.as_deref());
    titles.collect()
}

const PAUSED: Download = Download::Paused;

fn is_paused(page: &Page) -> bool {
    page.now.is_some_and(|now| now.action == Request::Resume)
}

#[test]
fn a_guest_sees_the_books_of_the_guest_and_a_user_their_own() {
    run(async {
        let rig = rig();
        rig.shelve(1, (&Owner::Guest, "Akira"));
        rig.shelve(2, (&ana(), "Berserk"));
        rig.hold((1, 30), (&Owner::Guest, Download::Done));
        rig.hold((2, 500), (&ana(), Download::Done));
        let screen = rig.open();
        let page = until(&screen, |page| !page.books.is_empty()).await;
        assert_eq!(titles(&page), [Some("Akira")]);
        assert_eq!(page.space.used.get(), 30);
        assert!(page.space.free.is_some());
        rig.sign_in();
        let page = until(&screen, |page| page.space.used.get() == 500).await;
        assert_eq!(titles(&page), [Some("Berserk")]);
    });
}

#[test]
fn deleting_everything_frees_the_files_of_the_user_alone() {
    run(async {
        let rig = rig();
        rig.hold((1, 10), (&Owner::Guest, PAUSED));
        rig.hold((2, 10), (&Owner::Guest, Download::QUEUED));
        rig.hold((3, 10), (&Owner::Guest, Download::Done));
        rig.hold((4, 10), (&ana(), Download::Done));
        let screen = rig.open();
        let page = until(&screen, |page| page.books.len() == 3).await;
        assert_eq!(page.removal.size.get(), 30);
        screen.act_on_all(Request::Delete);
        until(&screen, |page| page.books.is_empty()).await;
        assert!((1..=3).all(|number| !rig.file(number).exists()));
        assert!(rig.file(4).exists());
        assert_eq!(rig.records.everyone().expect("records").len(), 1);
    });
}

#[test]
fn an_action_on_one_book_leaves_the_others() {
    run(async {
        let rig = rig();
        let failed = Download::Failed(Failure::Server);
        rig.hold((1, 1), (&Owner::Guest, PAUSED));
        rig.hold((2, 2), (&Owner::Guest, PAUSED));
        rig.hold((3, 3), (&Owner::Guest, failed));
        let screen = rig.open();
        until(&screen, |page| page.books.len() == 3).await;
        screen.act_on_book(book(1), Request::Resume);
        let page = until(&screen, |page| page.now.is_some_and(|now| now.books == 1)).await;
        let paused = page.books.iter().filter(|row| row.offers.resume > 0);
        assert_eq!(paused.count(), 1);
        screen.act_on_all(Request::Retry);
        until(&screen, |page| page.attention.is_none()).await;
        screen.act_on_all(Request::Pause);
        let page = until(&screen, is_paused).await;
        assert_eq!(page.now.expect("now").chapters, 3);
        screen.act_on_book(book(2), Request::Delete);
        until(&screen, |page| page.books.len() == 2).await;
        assert!(!rig.file(2).exists() && rig.file(1).exists());
    });
}

#[test]
fn a_book_that_left_the_cache_is_still_there_and_can_be_deleted() {
    run(async {
        let rig = rig();
        rig.hold((1, 25), (&Owner::Guest, Download::Done));
        let screen = rig.open();
        let page = until(&screen, |page| page.books.len() == 1).await;
        assert_eq!(titles(&page), [None]);
        screen.act_on_book(book(1), Request::Delete);
        until(&screen, |page| page.books.is_empty()).await;
    });
}
