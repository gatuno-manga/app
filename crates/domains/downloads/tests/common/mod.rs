//! What the tests share: the downloads object over the in-memory store of `testkit`, a catalog
//! the test fills, a recording cover keeper and a temporary download directory.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

pub mod auto;
pub mod fakes;
pub mod raw;
pub mod refusing;
pub mod rig;
pub mod storage;

use gatuno_content::{CacheError, Content, CoverKeeper};
use gatuno_core::{BookId, ChapterId, Generation, RequestScope, UserId};
use gatuno_downloads::{
    ByteCount, Catalog, CatalogError, CatalogPage, DiskFiles, Downloads, Event, FileName, Finished,
    Listed, PortFuture, Ports, Readiness, Request, ScopeWatch, Scopes, Selection, State,
    StoreFailure, StoredRecords,
};
use gatuno_store::{Database, Migrations};
use gatuno_testkit::in_memory_store;
use tempfile::TempDir;

/// A book of the fixtures.
pub const AKIRA: &str = "123e4567-e89b-12d3-a456-426614174001";
/// A second book.
pub const BERSERK: &str = "123e4567-e89b-12d3-a456-426614174002";

/// The id of the `number`th chapter of the fixtures.
///
/// # Panics
/// Never: the text is a well-formed id.
#[must_use]
pub fn chapter(number: u32) -> ChapterId {
    ChapterId::new(&format!("c0000000-0000-4000-8000-{number:012}")).expect("id")
}

/// The id of a fixture book.
///
/// # Panics
/// Never: the ids are constants.
#[must_use]
pub fn book(text: &str) -> BookId {
    BookId::new(text).expect("id")
}

/// A file name.
///
/// # Panics
/// When the text is not a valid name, which fails the test.
#[must_use]
pub fn name(text: &str) -> FileName {
    FileName::new(text).expect("name")
}

/// Whether the server answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Server {
    /// It answers.
    #[default]
    Reachable,
    /// It cannot be reached.
    Unreachable,
}

#[derive(Debug, Default)]
struct Shelf {
    books: HashMap<ChapterId, BookId>,
    lists: HashMap<BookId, Vec<ChapterId>>,
    pending: HashSet<ChapterId>,
    stated: Option<u32>,
    chosen: Option<String>,
    languages: HashMap<ChapterId, String>,
    server: Server,
}

/// The chapters of each book as the server lists them, in pages of the given size.
#[derive(Debug)]
pub struct Library {
    shelf: Mutex<Shelf>,
    page_size: usize,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Library {
    /// A library with pages of `page_size` chapters.
    #[must_use]
    pub fn new(page_size: usize) -> Arc<Self> {
        Arc::new(Self {
            shelf: Mutex::default(),
            page_size,
        })
    }

    /// Lists `chapters` under `book`; each is also known to the cache.
    pub fn shelve(&self, book: &BookId, chapters: &[ChapterId]) {
        let mut inner = locked(&self.shelf);
        inner
            .books
            .extend(chapters.iter().map(|each| (each.clone(), book.clone())));
        inner.lists.insert(book.clone(), chapters.to_vec());
    }

    /// The server has not `chapter` ready.
    pub fn unready(&self, chapter: ChapterId) {
        locked(&self.shelf).pending.insert(chapter);
    }

    /// `chapter` is of `language`, in the cache and in the list of the server.
    pub fn speaks(&self, chapter: ChapterId, language: &str) {
        locked(&self.shelf)
            .languages
            .insert(chapter, language.to_owned());
    }

    /// The user chose to see `language` of every book, none for all of them.
    pub fn choose(&self, language: Option<&str>) {
        locked(&self.shelf).chosen = language.map(str::to_owned);
    }

    /// The server says every book has `total` chapters.
    pub fn state(&self, total: u32) {
        locked(&self.shelf).stated = Some(total);
    }

    /// Makes the server reachable or not.
    pub fn set_server(&self, server: Server) {
        locked(&self.shelf).server = server;
    }

    fn read(&self, book: &BookId, cursor: Option<&str>) -> Result<CatalogPage, CatalogError> {
        let held = locked(&self.shelf);
        let all = held.lists.get(book).cloned().unwrap_or_default();
        let (server, pending) = (held.server, held.pending.clone());
        let languages = held.languages.clone();
        drop(held);
        let start = cursor
            .and_then(|text| text.parse::<usize>().ok())
            .unwrap_or(0);
        let end = start.saturating_add(self.page_size).min(all.len());
        let listed = all.get(start..end).unwrap_or_default().iter();
        let page = CatalogPage {
            chapters: listed
                .map(|chapter| Listed {
                    language: languages.get(chapter).cloned(),
                    ..entry(&pending, chapter)
                })
                .collect(),
            next: (end < all.len()).then(|| end.to_string()),
        };
        (server == Server::Reachable)
            .then_some(page)
            .ok_or(CatalogError::NeedsConnection)
    }
}

fn entry(pending: &HashSet<ChapterId>, chapter: &ChapterId) -> Listed {
    let readiness = if pending.contains(chapter) {
        Readiness::Pending
    } else {
        Readiness::Ready
    };
    Listed {
        chapter: chapter.clone(),
        readiness,
        language: None,
    }
}

impl Catalog for Library {
    fn book_of(&self, chapter: &ChapterId) -> Result<Option<BookId>, StoreFailure> {
        Ok(locked(&self.shelf).books.get(chapter).cloned())
    }

    fn chosen_language(&self, _: &BookId) -> Result<Option<String>, StoreFailure> {
        Ok(locked(&self.shelf).chosen.clone())
    }

    fn language_of(&self, chapter: &ChapterId) -> Result<Option<String>, StoreFailure> {
        Ok(locked(&self.shelf).languages.get(chapter).cloned())
    }

    fn knows_book(&self, book: &BookId) -> Result<bool, StoreFailure> {
        Ok(locked(&self.shelf).lists.contains_key(book))
    }

    fn page<'port>(
        &'port self,
        book: &'port BookId,
        cursor: Option<&'port str>,
    ) -> PortFuture<'port, Result<CatalogPage, CatalogError>> {
        Box::pin(std::future::ready(self.read(book, cursor)))
    }

    fn stated<'port>(&'port self, _: &'port BookId) -> PortFuture<'port, Option<u32>> {
        Box::pin(std::future::ready(locked(&self.shelf).stated))
    }
}

/// A cover keeper that records the pins it holds.
#[derive(Debug, Default)]
pub struct Pins {
    held: Mutex<Vec<(String, String)>>,
}

impl Pins {
    /// The pins held now, as (book, owner).
    #[must_use]
    pub fn held(&self) -> Vec<(String, String)> {
        locked(&self.held).clone()
    }
}

impl CoverKeeper for Pins {
    fn pin(&self, book: &BookId, owner: &str) -> Result<(), CacheError> {
        let pair = (book.as_str().to_owned(), owner.to_owned());
        locked(&self.held).retain(|each| *each != pair);
        locked(&self.held).push(pair);
        Ok(())
    }

    fn unpin(&self, book: &BookId, owner: &str) -> Result<(), CacheError> {
        let pair = (book.as_str().to_owned(), owner.to_owned());
        locked(&self.held).retain(|each| *each != pair);
        Ok(())
    }

    fn evict_stale(&self, _now: SystemTime) -> Result<usize, CacheError> {
        Ok(0)
    }

    fn clear_unreferenced(&self, _reader: Option<&UserId>) -> Result<usize, CacheError> {
        Ok(0)
    }
}

/// Everything a test touches.
#[derive(Debug)]
pub struct Fixture {
    /// The object under test.
    pub downloads: Downloads,
    /// The catalog the test fills.
    pub library: Arc<Library>,
    /// The pins the object made.
    pub pins: Arc<Pins>,
    /// The download directory, which lives as long as the fixture.
    pub directory: TempDir,
}

/// An empty in-memory store with the sets of `content` and the crate.
///
/// # Panics
/// When the sets do not migrate, which fails the test.
#[must_use]
pub fn store() -> Arc<Database> {
    let sets = [Content::set(), Downloads::set()];
    Arc::new(in_memory_store(&sets).expect("store"))
}

/// The object over `database` and a fresh library and directory.
///
/// # Panics
/// When the directory cannot be made, which fails the test.
#[must_use]
pub fn over(database: Arc<Database>) -> Fixture {
    let library = Library::new(2);
    let pins = Arc::new(Pins::default());
    let directory = tempfile::tempdir().expect("directory");
    let downloads = built(database, (&library, &pins), directory.path());
    Fixture {
        downloads,
        library,
        pins,
        directory,
    }
}

/// The object over `database`, the given catalog and pins, and the directory.
#[must_use]
pub fn built(database: Arc<Database>, with: (&Arc<Library>, &Arc<Pins>), root: &Path) -> Downloads {
    built_for(database, with, (root, Users::guest()))
}

/// [`built`] for the user `users` says the session has.
#[must_use]
pub fn built_for(
    database: Arc<Database>,
    with: (&Arc<Library>, &Arc<Pins>),
    (root, users): (&Path, Arc<Users>),
) -> Downloads {
    let catalog: Arc<dyn Catalog> = Arc::<Library>::clone(with.0);
    let covers: Arc<dyn CoverKeeper> = Arc::<Pins>::clone(with.1);
    Downloads::new(Ports {
        records: Arc::new(StoredRecords::new(database, users)),
        catalog,
        files: Arc::new(DiskFiles::new(root.to_path_buf())),
        covers,
    })
}

/// A fixture with a book of three chapters, numbered 1 to 3, in two pages.
#[must_use]
pub fn shelved() -> Fixture {
    let fixture = over(store());
    let chapters = [chapter(1), chapter(2), chapter(3)];
    fixture.library.shelve(&book(AKIRA), &chapters);
    fixture
}

impl Fixture {
    /// Queues the chapters of the given numbers.
    ///
    /// # Panics
    /// When the request fails, which fails the test.
    pub fn queue(&self, numbers: &[u32]) {
        let chapters = numbers.iter().map(|number| chapter(*number)).collect();
        self.request(Request::Download, &Selection::Chapters(chapters));
    }

    /// Applies a request and expects it to work.
    ///
    /// # Panics
    /// When the request fails, which fails the test.
    pub fn request(&self, asked: Request, selection: &Selection) {
        run(self.downloads.apply(asked, selection)).expect("request");
    }

    /// Reports an event of the engine and expects it to be taken.
    ///
    /// # Panics
    /// When the event is refused, which fails the test.
    pub fn report(&self, number: u32, event: Event) -> State {
        self.downloads
            .report(&chapter(number), event)
            .expect("event")
    }

    /// Plans the files of a chapter and writes each with its length: the pairs are name and bytes.
    ///
    /// # Panics
    /// When a step fails, which fails the test.
    pub fn store_files(&self, number: u32, files: &[(&str, usize)]) {
        let target = chapter(number);
        let names = files.iter().map(|(text, _)| name(text)).collect();
        self.downloads.plan(&target, names).expect("plan");
        let () = files
            .iter()
            .map(|file| self.finish(&target, *file))
            .collect();
    }

    /// Writes a file of a planned chapter and stores its length.
    ///
    /// # Panics
    /// When a step fails, which fails the test.
    pub fn finish(&self, target: &ChapterId, (text, bytes): (&str, usize)) {
        let file = name(text);
        write_file(&self.path(target, &file), bytes);
        let length = ByteCount::new(u64::try_from(bytes).expect("length"));
        self.downloads
            .complete(target, &Finished { name: file, length })
            .expect("complete");
    }

    /// Where a file of a chapter lives in the download directory.
    #[must_use]
    pub fn path(&self, chapter: &ChapterId, file: &FileName) -> PathBuf {
        self.directory
            .path()
            .join(chapter.as_str())
            .join(file.as_str())
    }
}

/// Writes a file of `bytes` bytes at `target`, with its directories.
///
/// # Panics
/// When the file cannot be written, which fails the test.
pub fn write_file(target: &Path, bytes: usize) {
    std::fs::create_dir_all(target.parent().expect("parent")).expect("directory");
    std::fs::write(target, vec![7_u8; bytes]).expect("file");
}

/// Runs a future to completion on a fresh runtime.
///
/// # Panics
/// When the runtime cannot be built, which fails the test.
pub fn run<T>(future: impl std::future::Future<Output = T>) -> T {
    gatuno_testkit::block_on(future).expect("runtime")
}

/// The address of a port nothing listens on.
///
/// # Panics
/// When no port can be bound, which fails the test.
#[must_use]
pub fn closed_port() -> String {
    // Leaked so the socket stays bound for the life of the process: dropping it would let a
    // parallel test be given the port, and the "closed" server would answer (#687, #748).
    let refused = Box::leak(Box::new(gatuno_testkit::RefusedPort::bind().expect("port")));
    refused.uri()
}

/// The user of the session, which a test changes: a sign-in, a sign-out, another account.
#[derive(Debug)]
pub struct Users {
    now: Mutex<(u64, Option<UserId>)>,
    changes: tokio::sync::watch::Sender<u64>,
}

impl Users {
    /// A session with no one signed in.
    #[must_use]
    pub fn guest() -> Arc<Self> {
        Arc::new(Self {
            now: Mutex::new((0, None)),
            changes: tokio::sync::watch::channel(0).0,
        })
    }

    /// Signs `user` in: another generation.
    pub fn sign_in(&self, user: &UserId) {
        self.set(Some(user.clone()));
    }

    /// Signs out: another generation, and the guest.
    pub fn sign_out(&self) {
        self.set(None);
    }

    /// Signs `user` in and wakes nobody, as in the moment before a run hears of it.
    pub fn sign_in_unheard(&self, user: &UserId) {
        self.change(Some(user.clone()));
    }

    fn change(&self, user: Option<UserId>) -> u64 {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        *now = (now.0.saturating_add(1), user);
        now.0
    }

    fn set(&self, user: Option<UserId>) {
        self.changes.send_replace(self.change(user));
    }
}

impl Scopes for Users {
    fn current(&self) -> RequestScope {
        let now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        RequestScope::new(Generation::new(now.0), now.1.clone())
    }

    fn watch(&self) -> Box<dyn ScopeWatch> {
        Box::new(Changes(self.changes.subscribe()))
    }
}

#[derive(Debug)]
struct Changes(tokio::sync::watch::Receiver<u64>);

impl Changes {
    async fn next(&mut self) {
        match self.0.changed().await {
            Ok(()) => (),
            Err(_) => std::future::pending().await,
        }
    }
}

impl ScopeWatch for Changes {
    fn changed(&mut self) -> PortFuture<'_, ()> {
        Box::pin(self.next())
    }
}

/// The account `tail` names: `user('1')` and `user('2')` are two accounts.
///
/// # Panics
/// Never: the text is a valid id.
#[must_use]
pub fn user(tail: char) -> UserId {
    UserId::new(&format!("123e4567-e89b-12d3-a456-42661417400{tail}")).expect("id")
}
