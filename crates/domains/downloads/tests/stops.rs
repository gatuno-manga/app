//! A pause or a delete and what is queued around it (#864): the check of new chapters stops with the
//! cancel of the notification, and a download asked for after a delete is carried out after it.

#![cfg(test)]

pub mod common;

use std::future::Future;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use gatuno_core::{BookId, ChapterId};
use gatuno_downloads::{
    Applied, Asking, BookQueue, Catalog, CatalogError, CatalogPage, DiskFiles, DownloadError,
    Downloads, Intent, Outcome, PortFuture, Ports, QueuedFor, Request, Selection, Setting, State,
    StoreFailure, StoredRecords, WORKER_BUDGET, WholeBook,
};
use tempfile::TempDir;

use common::auto::{Check, Scraping, check, numbered};
use common::{AKIRA, Pins, Users, book, chapter, run, shelved, store};

const READY: Scraping = Scraping::Ready;

fn state(check: &Check, number: u32) -> Option<State> {
    check.downloads.state(&chapter(number)).expect("state")
}

/// Runs `stop` on a thread and runtime of its own, for a hook that is not async.
fn elsewhere(stop: impl FnOnce() -> Result<Applied, DownloadError> + Send + 'static) {
    let work = std::thread::spawn(stop);
    work.join().expect("joined").expect("applied");
}

/// The cancel of the notification.
fn cancel(downloads: &Downloads) -> Result<Applied, DownloadError> {
    run(downloads.pause_active())
}

fn cancel_from(downloads: &Arc<Downloads>) {
    let downloads = Arc::clone(downloads);
    elsewhere(move || cancel(&downloads));
}

fn delete_from(downloads: &Arc<Downloads>) {
    let downloads = Arc::clone(downloads);
    let two = Selection::Chapters(vec![chapter(2)]);
    elsewhere(move || run(downloads.apply(Request::Delete, &two)));
}

/// A check over a book with chapter 1 seen, and 2 and 3 new.
async fn with_two_new() -> Check {
    let rig = check();
    let akira = numbered(1);
    rig.publish(&akira, &[(1, READY)]);
    rig.auto.set(&akira, Setting::Enabled).await.expect("set");
    rig.publish(&akira, &[(1, READY), (2, READY), (3, READY)]);
    rig
}

#[test]
fn a_cancel_while_the_check_reads_the_server_queues_nothing_and_loses_nothing() {
    run(async {
        let rig = with_two_new().await;
        let downloads = Arc::clone(&rig.downloads);
        rig.server.during(move || cancel_from(&downloads));
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        assert_eq!((state(&rig, 2), state(&rig, 3)), (None, None));
        // The chapters are still new: the next check is asked for after the cancel.
        rig.server.during(|| ());
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(2));
    });
}

#[test]
fn a_chapter_deleted_while_the_check_reads_the_server_is_not_queued_by_it_or_by_the_next() {
    run(async {
        let rig = with_two_new().await;
        let downloads = Arc::clone(&rig.downloads);
        rig.server.during(move || delete_from(&downloads));
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(1));
        rig.server.during(|| ());
        assert_eq!(rig.auto.check_within(WORKER_BUDGET).await, Outcome::Done(0));
        assert_eq!(state(&rig, 2), None);
        assert_eq!(state(&rig, 3), Some(State::QUEUED));
    });
}

type Hook = Box<dyn Fn() + Send + Sync>;

/// A catalog that runs a hook when the record of the second chapter is written.
#[derive(Default)]
struct Interrupted {
    written: AtomicU32,
    hook: Mutex<Option<Hook>>,
}

impl std::fmt::Debug for Interrupted {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("Interrupted")
            .finish_non_exhaustive()
    }
}

impl Interrupted {
    fn interrupt(&self) {
        let hook = self.hook.lock().unwrap_or_else(PoisonError::into_inner);
        hook.iter().for_each(|hook| hook());
    }
}

impl Catalog for Interrupted {
    fn book_of(&self, _: &ChapterId) -> Result<Option<BookId>, StoreFailure> {
        Ok(Some(book(AKIRA)))
    }

    fn chosen_language(&self, _: &BookId) -> Result<Option<String>, StoreFailure> {
        Ok(None)
    }

    fn language_of(&self, _: &ChapterId) -> Result<Option<String>, StoreFailure> {
        Ok(None)
    }

    fn knows_book(&self, _: &BookId) -> Result<bool, StoreFailure> {
        let second = self.written.fetch_add(1, Ordering::SeqCst) == 1;
        second.then(|| self.interrupt());
        Ok(true)
    }

    fn page<'port>(
        &'port self,
        _: &'port BookId,
        _: Option<&'port str>,
    ) -> PortFuture<'port, Result<CatalogPage, CatalogError>> {
        Box::pin(std::future::ready(Err(CatalogError::NeedsConnection)))
    }

    fn stated<'port>(&'port self, _: &'port BookId) -> PortFuture<'port, Option<u32>> {
        Box::pin(std::future::ready(None))
    }
}

fn until_stopped(intent: &Intent) {
    while !intent.is_stopped() {
        std::thread::yield_now();
    }
}

type Cancelling = Arc<Mutex<Option<JoinHandle<Result<Applied, DownloadError>>>>>;

/// Downloads whose notification is cancelled as the second chapter is written, and that cancel.
fn cancelled_at_the_second() -> (Arc<Downloads>, Cancelling, TempDir) {
    let catalog = Arc::new(Interrupted::default());
    let directory = tempfile::tempdir().expect("directory");
    let downloads = Arc::new(Downloads::new(Ports {
        records: Arc::new(StoredRecords::new(store(), Users::guest())),
        catalog: Arc::<Interrupted>::clone(&catalog),
        files: Arc::new(DiskFiles::new(directory.path().to_path_buf())),
        covers: Arc::new(Pins::default()),
    }));
    let cancelling = Cancelling::default();
    let (from, kept) = (Arc::clone(&downloads), Arc::clone(&cancelling));
    let hook = move || {
        // Marked with the others: once this one is stopped, so is the intent of the test.
        let none = Selection::Chapters(Vec::new());
        let marked = from.begin((Request::Download, &none), Some(&book(AKIRA)));
        let downloads = Arc::clone(&from);
        // It marks at once, and then waits for the chapter that is being written.
        let work = std::thread::spawn(move || cancel(&downloads));
        *kept.lock().expect("lock") = Some(work);
        until_stopped(&marked);
    };
    *catalog.hook.lock().expect("hook") = Some(Box::new(hook));
    (downloads, cancelling, directory)
}

/// Every chapter queued before the cancel is paused by it, and the rest are not queued.
#[test]
fn a_cancel_while_the_check_queues_leaves_the_rest_of_the_chapters_out() {
    let (downloads, cancelling, _directory) = cancelled_at_the_second();
    let none = Selection::Chapters(Vec::new());
    let intent = downloads.begin((Request::Download, &none), Some(&book(AKIRA)));
    let all: Vec<ChapterId> = (1..=4).map(chapter).collect();
    let done = downloads.queue_for((&book(AKIRA), &all), &intent);

    let expected = QueuedFor {
        queued: vec![chapter(1), chapter(2)],
        left: vec![chapter(3), chapter(4)],
    };
    assert_eq!(done, Ok(expected));
    let work = cancelling.lock().expect("lock").take().expect("cancelled");
    work.join().expect("joined").expect("paused");
    let state = |each| downloads.state(each).expect("state");
    let states: Vec<_> = all.iter().map(state).collect();
    let paused = Some(State::Paused);
    assert_eq!(states, vec![paused, paused, None, None]);
}

async fn download(downloads: Arc<Downloads>, asked: Selection) -> Result<(), DownloadError> {
    downloads.apply(Request::Download, &asked).await.map(drop)
}

/// The same from the card of the book (#611).
async fn download_from_a_card(downloads: Arc<Downloads>) -> Result<(), DownloadError> {
    let asked = WholeBook {
        book: book(AKIRA),
        asked_by: downloads.owner(),
    };
    let queue = BookQueue::new(downloads, Users::guest());
    queue.begin(asked).carry_out().await.map(drop)
}

/// Another screen deletes the book, and has only read what there is to delete when `again` asks for
/// all of it once more.
async fn deleted_while<Again>(again: impl FnOnce(Arc<Downloads>) -> Again)
where
    Again: Future<Output = Result<(), DownloadError>> + Send + 'static,
{
    let fixture = shelved();
    let downloads = Arc::new(fixture.downloads);
    let all = Selection::Chapters((1..=3).map(chapter).collect());
    let first = download(Arc::clone(&downloads), all).await;
    first.expect("queued");
    let whole = Selection::Book(book(AKIRA));
    let deleting = downloads.begin((Request::Delete, &whole), None);
    let there = downloads.recorded(&book(AKIRA)).expect("records");
    let queueing = tokio::spawn(again(Arc::clone(&downloads)));
    tokio::time::sleep(Duration::from_millis(50)).await;

    let owner = downloads.owner();
    let asking = Asking {
        asked: Request::Delete,
        owner: &owner,
        intent: &deleting,
    };
    assert_eq!(downloads.apply_each((&asking, &there), || true).changed, 3);
    drop(deleting);

    queueing.await.expect("joined").expect("queued");
    let left = downloads.recorded(&book(AKIRA));
    assert_eq!(left.map(|all| all.len()), Ok(3));
}

#[test]
fn a_book_downloaded_right_after_its_delete_is_queued_whole() {
    let whole = Selection::Book(book(AKIRA));
    run(deleted_while(|downloads| download(downloads, whole)));
}

#[test]
fn a_book_downloaded_from_its_card_right_after_its_delete_is_queued_whole() {
    run(deleted_while(download_from_a_card));
}

#[test]
fn a_request_waits_for_no_stop_that_was_asked_for_after_it() {
    let fixture = shelved();
    run(async {
        let one = Selection::Chapters(vec![chapter(1)]);
        let first = fixture.downloads.begin((Request::Download, &one), None);
        let second = fixture.downloads.begin((Request::Delete, &one), None);
        first.after_stops().await;
        second.after_stops().await;
    });
}
