//! A whole book asked for from its card (#611): it queues what the server lists and is ready, for
//! the user who asked and nobody else, and the last thing asked for holds.

#![cfg(test)]

pub mod common;

use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::{BookId, ChapterId, ErrorCode};
use gatuno_downloads::{
    BookQueue, BookQueued, Catalog, CatalogError, CatalogPage, CutShort, DiskFiles, DownloadError,
    Downloads, Owner, PortFuture, Ports, Request, Selection, State, StoreFailure, StoredRecords,
    WholeBook,
};
use tempfile::TempDir;

use common::{AKIRA, Library, Pins, Server, Users, book, chapter, run, store, user};

type Meanwhile = Box<dyn FnOnce() + Send>;

/// The chapters of the library, with something that happens while the server answers a page.
struct Slow {
    library: Arc<Library>,
    meanwhile: Mutex<Option<Meanwhile>>,
    failure: Mutex<Option<CatalogError>>,
}

impl std::fmt::Debug for Slow {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.debug_struct("Slow").finish_non_exhaustive()
    }
}

fn taken<T>(slot: &Mutex<Option<T>>) -> Option<T> {
    slot.lock().unwrap_or_else(PoisonError::into_inner).take()
}

fn put<T>(slot: &Mutex<Option<T>>, value: T) {
    *slot.lock().unwrap_or_else(PoisonError::into_inner) = Some(value);
}

async fn answered(
    slow: &Slow,
    book: &BookId,
    cursor: Option<&str>,
) -> Result<CatalogPage, CatalogError> {
    tokio::task::yield_now().await;
    if let Some(event) = taken(&slow.meanwhile) {
        event();
    }
    match taken(&slow.failure) {
        Some(failure) => Err(failure),
        None => slow.library.page(book, cursor).await,
    }
}

impl Catalog for Slow {
    fn book_of(&self, chapter: &ChapterId) -> Result<Option<BookId>, StoreFailure> {
        self.library.book_of(chapter)
    }

    fn chosen_language(&self, book: &BookId) -> Result<Option<String>, StoreFailure> {
        self.library.chosen_language(book)
    }

    fn language_of(&self, chapter: &ChapterId) -> Result<Option<String>, StoreFailure> {
        self.library.language_of(chapter)
    }

    fn knows_book(&self, book: &BookId) -> Result<bool, StoreFailure> {
        self.library.knows_book(book)
    }

    fn page<'port>(
        &'port self,
        book: &'port BookId,
        cursor: Option<&'port str>,
    ) -> PortFuture<'port, Result<CatalogPage, CatalogError>> {
        Box::pin(answered(self, book, cursor))
    }

    fn stated<'port>(&'port self, book: &'port BookId) -> PortFuture<'port, Option<u32>> {
        self.library.stated(book)
    }
}

struct Rig {
    downloads: Arc<Downloads>,
    queue: BookQueue,
    catalog: Arc<Slow>,
    users: Arc<Users>,
    _directory: TempDir,
}

/// Three chapters in two pages, for the guest.
fn rig() -> Rig {
    let library = Library::new(2);
    library.shelve(&book(AKIRA), &[chapter(1), chapter(2), chapter(3)]);
    let catalog = Arc::new(Slow {
        library,
        meanwhile: Mutex::new(None),
        failure: Mutex::new(None),
    });
    let (users, directory) = (Users::guest(), tempfile::tempdir().expect("directory"));
    let downloads = Arc::new(Downloads::new(Ports {
        records: Arc::new(StoredRecords::new(store(), Arc::<Users>::clone(&users))),
        catalog: Arc::<Slow>::clone(&catalog),
        files: Arc::new(DiskFiles::new(directory.path().to_path_buf())),
        covers: Arc::new(Pins::default()),
    }));
    Rig {
        queue: BookQueue::new(Arc::clone(&downloads), Arc::<Users>::clone(&users)),
        downloads,
        catalog,
        users,
        _directory: directory,
    }
}

impl Rig {
    fn ask(&self, asked_by: Owner) -> Result<BookQueued, DownloadError> {
        let order = self.queue.begin(WholeBook {
            book: book(AKIRA),
            asked_by,
        });
        run(order.carry_out())
    }

    fn during_the_list(&self, event: impl FnOnce() + Send + 'static) {
        put(&self.catalog.meanwhile, Box::new(event));
    }

    /// The chapters the user of the session has a download of.
    fn queued(&self) -> Vec<ChapterId> {
        self.downloads.recorded(&book(AKIRA)).expect("records")
    }
}

#[test]
fn it_queues_every_page_of_the_list_but_what_is_not_ready() {
    let rig = rig();
    rig.catalog.library.unready(chapter(2));
    assert_eq!(rig.ask(Owner::Guest), Ok(BookQueued::Whole));
    assert_eq!(rig.queued(), [chapter(1), chapter(3)]);
}

#[test]
fn the_book_of_a_card_is_queued_in_the_language_chosen_for_it() {
    let rig = rig();
    let library = &rig.catalog.library;
    library.speaks(chapter(1), "en");
    library.speaks(chapter(2), "pt-BR");
    library.speaks(chapter(3), "en");
    library.choose(Some("en"));
    assert_eq!(rig.ask(Owner::Guest), Ok(BookQueued::Whole));
    assert_eq!(rig.queued(), [chapter(1), chapter(3)]);
}

#[test]
fn a_chosen_language_the_book_has_no_chapter_of_takes_every_one() {
    let rig = rig();
    rig.catalog.library.speaks(chapter(1), "en");
    rig.catalog.library.choose(Some("es"));
    assert_eq!(rig.ask(Owner::Guest), Ok(BookQueued::Whole));
    assert_eq!(rig.queued().len(), 3);
}

#[test]
fn a_download_that_is_paused_stays_paused() {
    let rig = rig();
    let one = Selection::Chapters(vec![chapter(1)]);
    run(rig.downloads.apply(Request::Download, &one)).expect("queued");
    run(rig.downloads.apply(Request::Pause, &one)).expect("paused");
    assert_eq!(rig.ask(Owner::Guest), Ok(BookQueued::Whole));
    assert_eq!(rig.downloads.state(&chapter(1)), Ok(Some(State::Paused)));
    assert_eq!(rig.queued().len(), 3);
}

#[test]
fn a_list_shorter_than_the_book_is_queued_and_told() {
    let rig = rig();
    rig.catalog.library.state(250);
    let short = BookQueued::CutShort(CutShort {
        listed: 3,
        total: 250,
    });
    assert_eq!(rig.ask(Owner::Guest), Ok(short));
    assert_eq!(rig.queued().len(), 3);
}

#[test]
fn without_the_server_nothing_is_queued() {
    let rig = rig();
    rig.catalog.library.set_server(Server::Unreachable);
    let refused = Err(DownloadError::NeedsConnection);
    assert_eq!(rig.ask(Owner::Guest), refused);
    assert_eq!(rig.queued(), []);
}

#[test]
fn a_list_that_fails_says_its_code() {
    let rig = rig();
    put(
        &rig.catalog.failure,
        CatalogError::Failed(ErrorCode::ServerError),
    );
    let failed = Err(DownloadError::Catalog(ErrorCode::ServerError));
    assert_eq!(rig.ask(Owner::Guest), failed);
}

#[test]
fn what_another_user_asked_for_is_not_queued_for_the_one_who_is_there() {
    let rig = rig();
    rig.users.sign_in(&user('2'));
    let asked = rig.ask(Owner::User(user('1')));
    assert_eq!(asked, Ok(BookQueued::SessionChanged));
    assert_eq!(rig.queued(), []);
}

/// The session changes while the list is read: neither user gets a download.
#[test]
fn a_sign_out_while_the_list_is_read_queues_nothing() {
    let rig = rig();
    rig.users.sign_in(&user('1'));
    let users = Arc::clone(&rig.users);
    rig.during_the_list(move || users.sign_out());
    let asked = rig.ask(Owner::User(user('1')));
    assert_eq!(asked, Ok(BookQueued::SessionChanged));
    assert_eq!(rig.queued(), []);
    rig.users.sign_in(&user('1'));
    assert_eq!(rig.queued(), []);
}

/// The failure is of the user who asked, so the next one is not told of it.
#[test]
fn a_list_that_fails_after_a_sign_out_is_not_told() {
    let rig = rig();
    rig.users.sign_in(&user('1'));
    let users = Arc::clone(&rig.users);
    rig.during_the_list(move || users.sign_out());
    put(&rig.catalog.failure, CatalogError::NeedsConnection);
    let asked = rig.ask(Owner::User(user('1')));
    assert_eq!(asked, Ok(BookQueued::SessionChanged));
}

/// The server gave chapter 1 twice: two chapters of a book of three.
#[test]
fn a_chapter_listed_twice_counts_once() {
    let rig = rig();
    let twice = [chapter(1), chapter(1), chapter(2)];
    rig.catalog.library.shelve(&book(AKIRA), &twice);
    rig.catalog.library.state(3);
    let short = CutShort {
        listed: 2,
        total: 3,
    };
    assert_eq!(rig.ask(Owner::Guest), Ok(BookQueued::CutShort(short)));
}

#[test]
fn a_list_as_long_as_the_server_says_is_whole() {
    let rig = rig();
    rig.catalog.library.state(3);
    assert_eq!(rig.ask(Owner::Guest), Ok(BookQueued::Whole));
}

/// The pause holds and the failure of what was stopped is not told.
#[test]
fn a_list_that_fails_or_is_short_after_a_pause_is_not_told() {
    let rig = rig();
    rig.catalog.library.state(250);
    let pause = |downloads: Arc<Downloads>| {
        move || drop(downloads.begin((Request::Pause, &Selection::Book(book(AKIRA))), None))
    };
    rig.during_the_list(pause(Arc::clone(&rig.downloads)));
    assert_eq!(rig.ask(Owner::Guest), Ok(BookQueued::Stopped));
    rig.during_the_list(pause(Arc::clone(&rig.downloads)));
    put(&rig.catalog.failure, CatalogError::NeedsConnection);
    assert_eq!(rig.ask(Owner::Guest), Ok(BookQueued::Stopped));
    assert_eq!(rig.queued(), []);
}

#[test]
fn a_delete_asked_for_while_the_list_is_read_holds() {
    let rig = rig();
    let downloads = Arc::clone(&rig.downloads);
    rig.during_the_list(move || {
        drop(downloads.begin((Request::Delete, &Selection::Book(book(AKIRA))), None));
    });
    assert_eq!(rig.ask(Owner::Guest), Ok(BookQueued::Stopped));
    assert_eq!(rig.queued(), []);
}

#[test]
fn a_pause_right_after_the_tap_holds_though_the_order_did_not_start() {
    let rig = rig();
    let order = rig.queue.begin(WholeBook {
        book: book(AKIRA),
        asked_by: Owner::Guest,
    });
    run(rig.downloads.pause_active()).expect("paused");
    assert_eq!(run(order.carry_out()), Ok(BookQueued::Stopped));
    assert_eq!(rig.queued(), []);
}
