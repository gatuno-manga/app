//! The entry of the Worker (#569): a run that ends when no chapter is left to run, the watchable
//! queue and work values, and the request that loses its book to a wipe between the lookup and
//! the pin.

#![cfg(test)]

pub mod common;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::{BookId, ChapterId};
use gatuno_downloads::{
    AlreadyRunning, Catalog, CatalogError, CatalogPage, DiskFiles, DownloadError, Downloads,
    Drained, PortFuture, Ports, Request, Selection, State, StoreFailure, StoredRecords, Work,
};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;
use tokio::task::JoinHandle;

use common::rig::{Rig, Setup, images, mount, on_runtime, rig, route, until};
use common::{AKIRA, Pins, book, chapter};

/// A chapter of text: done with no file, so no transfer is needed.
async fn mount_text(api: &HttpMock, number: u32) {
    let mut body = images(number, &book(AKIRA), &[]);
    body["contentType"] = "text".into();
    body["content"] = "# Hi".into();
    mount(api, number, &body).await;
}

#[test]
fn drain_runs_the_queue_and_returns_idle_when_nothing_is_left() {
    on_runtime(async {
        let api = HttpMock::start().await;
        mount_text(&api, 1).await;
        mount_text(&api, 2).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1, 2]).await;
        let drained = rig.drain().await;
        assert_eq!(drained, Ok(Drained::Idle));
        assert!(rig.all_done(&[1, 2]));
    });
}

#[test]
fn drain_over_an_empty_queue_returns_idle_at_once() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let rig = rig(Setup::on(&api.uri()));
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert_eq!(rig.downloads.watch_work().current(), Work::Idle);
    });
}

#[test]
fn a_second_drain_while_one_is_live_is_already_running() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let rig = rig(Setup::on(&api.uri()));
        let first = rig.start();
        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
        assert_eq!(rig.drain().await, Err(AlreadyRunning));
        rig.engine.cancel(&rig.engine.scope());
        first.await.expect("joined").expect("the run ends");
    });
}

fn drain_in_background(rig: &Rig) -> JoinHandle<Result<Drained, AlreadyRunning>> {
    let engine = Arc::clone(&rig.engine);
    tokio::spawn(async move { engine.drain().await.map(|run| run.how) })
}

fn is_running(rig: &Rig) -> bool {
    matches!(rig.state(1), Some(State::Running(_)))
}

#[test]
fn a_cancel_ends_a_drain_as_cancelled() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let slow = ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(30));
        route(&api, &format!("/chapters/{}", chapter(1).as_str()), slow).await;
        let rig = rig(Setup::on(&api.uri()));
        // A chapter whose manifest never comes keeps the queue pending.
        rig.queue(&[1]).await;
        let draining = drain_in_background(&rig);
        until("the chapter runs", || is_running(&rig)).await;
        rig.engine.cancel(&rig.engine.scope());
        let ended = draining.await.expect("joined");
        assert_eq!(ended, Ok(Drained::Cancelled));
    });
}

#[test]
fn the_queue_summary_and_the_work_value_follow_the_records() {
    on_runtime(async {
        let api = HttpMock::start().await;
        mount_text(&api, 1).await;
        let rig = rig(Setup::on(&api.uri()));
        assert_eq!(rig.downloads.watch_work().current(), Work::Idle);
        rig.queue(&[1]).await;
        assert_eq!(rig.downloads.watch_work().current(), Work::Pending);
        assert_eq!(rig.downloads.watch_queue().current().chapters.queued, 1);
        rig.drain().await.expect("drained");
        assert_eq!(rig.downloads.watch_work().current(), Work::Idle);
        assert_eq!(rig.downloads.watch_queue().current().chapters.done, 1);
    });
}

/// A catalog that knows the book of a chapter for the first lookup and not for the next one, as
/// a wipe that ran in between leaves it.
#[derive(Debug, Default)]
struct Wiped(AtomicUsize, Mutex<()>);

impl Catalog for Wiped {
    fn book_of(&self, _: &ChapterId) -> Result<Option<BookId>, StoreFailure> {
        let _held = self.1.lock().unwrap_or_else(PoisonError::into_inner);
        let seen = self.0.fetch_add(1, Ordering::SeqCst);
        Ok((seen == 0).then(|| book(AKIRA)))
    }

    fn chosen_language(&self, _: &BookId) -> Result<Option<String>, StoreFailure> {
        Ok(None)
    }

    fn language_of(&self, _: &ChapterId) -> Result<Option<String>, StoreFailure> {
        Ok(None)
    }

    fn knows_book(&self, _: &BookId) -> Result<bool, StoreFailure> {
        Ok(false)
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

#[test]
fn a_book_wiped_between_the_lookup_and_the_pin_fails_the_request_and_gives_the_pin_back() {
    let database = common::store();
    let directory = tempfile::tempdir().expect("directory");
    let pins = Arc::new(Pins::default());
    let downloads = Downloads::new(Ports {
        records: Arc::new(StoredRecords::new(database, common::Users::guest())),
        catalog: Arc::new(Wiped::default()),
        files: Arc::new(DiskFiles::new(directory.path().to_path_buf())),
        covers: Arc::<Pins>::clone(&pins),
    });
    let selection = Selection::Chapters(vec![chapter(1)]);
    let asked = common::run(downloads.apply(Request::Download, &selection));
    assert_eq!(asked.unwrap_err(), DownloadError::UnknownChapter);
    assert!(pins.held().is_empty());
    assert_eq!(downloads.state(&chapter(1)).expect("state"), None);
}

#[test]
fn pausing_the_active_chapters_leaves_done_and_failed_ones_alone() {
    on_runtime(async {
        let api = HttpMock::start().await;
        mount_text(&api, 1).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        rig.drain().await.expect("drained");
        rig.queue(&[2, 3]).await;
        let paused = rig.downloads.pause_active().await.expect("paused");
        assert_eq!(paused.changed, 2);
        assert!(rig.is(1, State::Done));
        assert!(rig.is(2, State::Paused) && rig.is(3, State::Paused));
        assert_eq!(rig.downloads.watch_work().current(), Work::Idle);
    });
}

#[test]
fn cancel_and_wait_returns_after_the_run_and_its_transfers_are_gone() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let slow = ResponseTemplate::new(200).set_delay(std::time::Duration::from_secs(30));
        route(&api, &format!("/chapters/{}", chapter(1).as_str()), slow).await;
        let rig = rig(Setup::on(&api.uri()));
        rig.queue(&[1]).await;
        let draining = drain_in_background(&rig);
        until("the chapter runs", || is_running(&rig)).await;
        rig.engine.cancel_and_wait().await;
        // A second call with nothing live returns at once.
        rig.engine.cancel_and_wait().await;
        assert_eq!(draining.await.expect("joined"), Ok(Drained::Cancelled));
    });
}
