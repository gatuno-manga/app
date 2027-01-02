//! The page over the real `downloads`, `content` and `session`, on an in-memory store: nothing
//! answers at the address of the server.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use gatuno_content::{CacheError, Content, CoverKeeper, StoredCovers, Wiring as ContentWiring};
use gatuno_core::{BookId, ChapterId, ServerAddress, UserId};
use gatuno_downloads::{
    Asking, ByteCount, Downloads, Failure, FileName, FileRecord, Owner, Record, Records, Request,
    Selection, SessionScopes, State as Download, StoredRecords, Wiring as DownloadsWiring,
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
use tokio::time::timeout;

use super::fakes::{book, run, until};

/// The access token of [`ANA_ID`], which expires far ahead.
const ANA: &str = "eyJhbGciOiJub25lIn0.eyJzdWIiOiIxMjNlNDU2Ny1lODliLTEyZDMtYTQ1Ni00MjY2MTQxNzQwMDAiLCJyb2xlcyI6WyJ1c2VyIl0sImV4cCI6NDAwMDAwMDAwMH0.sig";
const ANA_ID: &str = "123e4567-e89b-12d3-a456-426614174000";

/// The covers, over which a test ends the session in the middle of a delete: the pin of a book is let
/// go with its last chapter, before the next one is reached.
#[derive(Debug)]
struct Ending {
    covers: StoredCovers,
    session: Mutex<Option<Arc<Session>>>,
}

impl Ending {
    /// The next book that leaves ends `session`.
    fn end(&self, session: Option<Arc<Session>>) {
        *self.session.lock().expect("lock") = session;
    }

    fn end_now(&self) {
        let ends = self.session.lock().expect("lock").take();
        let ended = ends.map_or(Ok(()), |session| session.detach().cleared());
        ended.expect("signed out");
    }
}

impl CoverKeeper for Ending {
    fn pin(&self, book: &BookId, owner: &str) -> Result<(), CacheError> {
        self.covers.pin(book, owner)
    }

    fn unpin(&self, book: &BookId, owner: &str) -> Result<(), CacheError> {
        self.end_now();
        self.covers.unpin(book, owner)
    }

    fn evict_stale(&self, now: SystemTime) -> Result<usize, CacheError> {
        self.covers.evict_stale(now)
    }

    fn clear_unreferenced(&self, reader: Option<&UserId>) -> Result<usize, CacheError> {
        self.covers.clear_unreferenced(reader)
    }
}

struct Rig {
    library: Library,
    downloads: Arc<Downloads>,
    covers: Arc<Ending>,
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
    let covers = Arc::new(Ending {
        covers: StoredCovers::new(Arc::clone(&database), Arc::new(images)),
        session: Mutex::new(None),
    });
    let keeper: Arc<dyn CoverKeeper> = Arc::<Ending>::clone(&covers);
    let downloads = Arc::new(Downloads::build(DownloadsWiring {
        database: Arc::clone(&database),
        content: Arc::clone(&content),
        covers: keeper,
        directory: root.path().join("downloads"),
        session: Arc::clone(&session),
    }));
    let library = Library::build(Wiring {
        downloads: Arc::clone(&downloads),
        content,
        session: Arc::clone(&session),
        http,
        runtime: Handle::current(),
    });
    let scopes = SessionScopes::new(Arc::clone(&session));
    let records = StoredRecords::new(Arc::clone(&database), Arc::new(scopes));
    Rig {
        library,
        downloads,
        covers,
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

    /// Waits until the files of these chapters are deleted: they go just after their record, and the
    /// page can show the record gone in between.
    async fn are_gone(&self, numbers: &[u32]) {
        let files: Vec<_> = numbers.iter().map(|number| self.file(*number)).collect();
        let gone = until_gone(&files);
        timeout(Duration::from_secs(10), gone).await.expect("gone");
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

async fn until_gone(files: &[std::path::PathBuf]) {
    while files.iter().any(|file| file.exists()) {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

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
        rig.are_gone(&[1, 2, 3]).await;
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
        rig.are_gone(&[2]).await;
        assert!(rig.file(1).exists());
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

#[test]
fn a_sign_out_in_the_middle_of_a_delete_stops_it() {
    run(async {
        let rig = rig();
        rig.hold((7, 10), (&Owner::Guest, PAUSED));
        rig.sign_in();
        let hers = ana();
        let held = [1, 2, 3].map(|number| rig.hold((number, 10), (&hers, PAUSED)));
        assert_eq!(held.len(), 3);
        let screen = rig.open();
        until(&screen, |page| page.books.len() == 3).await;
        rig.covers.end(Some(Arc::clone(&rig.session)));
        screen.act_on_all(Request::Delete);
        // An order of the guest comes after the whole of hers.
        until(&screen, |page| page.space.used.get() == 10).await;
        screen.act_on_book(book(7), Request::Delete);
        until(&screen, |page| page.books.is_empty()).await;
        let everyone = rig.records.everyone().expect("records");
        let left: Vec<_> = everyone.iter().map(|each| each.chapter.clone()).collect();
        assert_eq!(left, [chapter(2), chapter(3)], "hers, as they were");
        assert!(rig.file(2).exists() && rig.file(3).exists());
    });
}

#[test]
fn a_resume_waits_for_a_pause_that_was_asked_for_before_it_elsewhere() {
    run(async {
        let rig = rig();
        rig.hold((1, 10), (&Owner::Guest, Download::QUEUED));
        let screen = rig.open();
        until(&screen, |page| page.books.len() == 1).await;
        let whole = Selection::Book(book(1));
        let pause = rig.downloads.begin((Request::Pause, &whole), None);
        screen.act_on_all(Request::Resume);
        // Only gives a resume that does not wait the time to be done too early; one that waits cannot
        // be, however long this is.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let asking = Asking {
            asked: Request::Pause,
            owner: &Owner::Guest,
            intent: &pause,
        };
        let paused = rig.downloads.apply_each((&asking, &[chapter(1)]), || true);
        assert_eq!(paused.changed, 1);
        drop(pause);
        // The last one asked for is the one that holds.
        let states = rig.downloads.watch_queue();
        let resumed = wait_for_queued(states);
        timeout(Duration::from_secs(10), resumed)
            .await
            .expect("resumed");
    });
}

async fn wait_for_queued(mut queue: gatuno_downloads::Watch<gatuno_downloads::Summary>) {
    let mut now = Some(queue.current());
    while now.expect("a queue").chapters.queued == 0 {
        now = queue.changed().await;
    }
}
