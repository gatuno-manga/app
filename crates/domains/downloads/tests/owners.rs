//! Whose queue it is (#761): a record has an owner, and the object, the engine and the watchable
//! values see the records of the user of the session only.

#![cfg(test)]

pub mod common;

use std::path::Path;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_content::Content;
use gatuno_core::{BookId, ChapterId};
use gatuno_downloads::adapters::MIGRATIONS;
use gatuno_downloads::{
    ByteCount, Catalog, CatalogError, CatalogPage, DiskFiles, DownloadError, Downloads, Drained,
    Event, Finished, Manifests, Owner, Planned, PortFuture, Ports, Record, Records, Request,
    Selection, State, StoreFailure, StoredRecords, Unplanned, Waiting, Work,
};
use gatuno_store::{Database, Migration, MigrationSet, Migrations, Tier};
use gatuno_testkit::HttpMock;
use gatuno_testkit::wiremock::ResponseTemplate;

use common::rig::{Before, Rig, Setup, images, mount, on_runtime, rig, route, until};
use common::{AKIRA, Pins, Users, book, chapter, name, user};

/// A chapter of text: done with no file, so no transfer is needed.
async fn mount_text(api: &HttpMock, number: u32) {
    let mut body = images(number, &book(AKIRA), &[]);
    body["contentType"] = "text".into();
    body["content"] = "# Hi".into();
    mount(api, number, &body).await;
}

/// Several chapters of text.
async fn mount_texts(api: &HttpMock, numbers: &[u32]) {
    for number in numbers {
        mount_text(api, *number).await;
    }
}

fn rig_of(api: &HttpMock, users: &Arc<Users>) -> Rig {
    rig(Setup {
        users: Some(Arc::clone(users)),
        ..Setup::on(&api.uri())
    })
}

/// Runs the queue of the rig to the end, which is the end of an idle queue too.
async fn drained(rig: &Rig) {
    assert_eq!(rig.drain().await, Ok(Drained::Idle));
}

/// A rig whose session has `tail`'s account signed in.
fn signed_in(api: &HttpMock, tail: char) -> (Rig, Arc<Users>) {
    let users = Users::guest();
    users.sign_in(&user(tail));
    (rig_of(api, &users), users)
}

#[test]
fn a_guest_queues_and_runs_after_a_user_drained_and_signed_out() {
    on_runtime(a_guest_queues_and_runs_after_a_user_drained_and_signed_out_run());
}

async fn a_guest_queues_and_runs_after_a_user_drained_and_signed_out_run() {
    let api = HttpMock::start().await;
    mount_texts(&api, &[1, 2]).await;
    let (rig, users) = signed_in(&api, '1');
    rig.queue(&[1]).await;
    drained(&rig).await;
    users.sign_out();
    rig.queue(&[2]).await;
    drained(&rig).await;
    assert!(rig.is(2, State::Done));
}

#[test]
fn a_users_queue_is_not_counted_or_shown_as_a_guest() {
    on_runtime(a_users_queue_is_not_counted_or_shown_as_a_guest_run());
}

async fn a_users_queue_is_not_counted_or_shown_as_a_guest_run() {
    let api = HttpMock::start().await;
    let (rig, users) = signed_in(&api, '1');
    rig.queue(&[1]).await;
    assert_eq!(rig.downloads.watch_work().current(), Work::Pending);
    users.sign_out();
    assert_eq!(rig.downloads.watch_work().current(), Work::Idle);
    assert_eq!(rig.downloads.watch_queue().current().chapters.queued, 0);
    assert_eq!(rig.downloads.totals().expect("totals").chapters, 0);
    assert_eq!(rig.state(1), None);
}

#[test]
fn the_chapter_states_of_a_book_are_those_of_the_user_of_the_session() {
    on_runtime(chapter_states_run());
}

async fn chapter_states_run() {
    let api = HttpMock::start().await;
    let (rig, users) = signed_in(&api, '1');
    rig.queue(&[1]).await;
    let own = vec![(chapter(1), State::QUEUED)];
    states_are(&rig, &own);
    users.sign_out();
    states_are(&rig, &[]);
    rig.queue(&[2]).await;
    states_are(&rig, &[(chapter(2), State::QUEUED)]);
    users.sign_in(&user('1'));
    states_are(&rig, &own);
}

/// The states read and watched for the book are `expected`.
fn states_are(rig: &Rig, expected: &[(ChapterId, State)]) {
    let read = rig.downloads.chapter_states(&book(AKIRA));
    assert_eq!(read, Ok(expected.to_vec()));
    let watch = rig.downloads.watch_chapter_states(&book(AKIRA));
    assert_eq!(watch.current(), expected.to_vec());
}

#[test]
fn a_users_queue_is_not_run_as_a_guest_and_runs_again_when_the_user_is_back() {
    on_runtime(a_users_queue_is_not_run_as_a_guest_run());
}

async fn a_users_queue_is_not_run_as_a_guest_run() {
    let api = HttpMock::start().await;
    mount_text(&api, 1).await;
    let (rig, users) = signed_in(&api, '1');
    rig.queue(&[1]).await;
    users.sign_out();
    drained(&rig).await;
    users.sign_in(&user('1'));
    assert_eq!(rig.state(1), Some(State::QUEUED));
    drained(&rig).await;
    assert!(rig.is(1, State::Done));
}

/// A start of the app after user 1 queued chapter 1: the rig of user 2 over the same store, and
/// the store read as user 1.
async fn restarted_as_another_user(api: &HttpMock) -> (Rig, StoredRecords) {
    mount_text(api, 1).await;
    let (first, users) = signed_in(api, '1');
    first.queue(&[1]).await;
    let Rig {
        database,
        library,
        directory,
        ..
    } = first;
    let later = Users::guest();
    later.sign_in(&user('2'));
    let before = Before {
        database: Arc::clone(&database),
        library,
        directory,
    };
    let second = rig(Setup {
        users: Some(later),
        before: Some(before),
        ..Setup::on(&api.uri())
    });
    (second, StoredRecords::new(database, users))
}

#[test]
fn a_restart_as_another_user_does_not_run_the_queue_of_the_one_before() {
    on_runtime(a_restart_does_not_run_the_queue_of_the_one_before_run());
}

async fn a_restart_does_not_run_the_queue_of_the_one_before_run() {
    let api = HttpMock::start().await;
    let (second, _) = restarted_as_another_user(&api).await;
    drained(&second).await;
    assert_eq!(second.state(1), None);
}

#[test]
fn a_restart_as_another_user_leaves_the_queue_of_the_one_before_as_it_was() {
    on_runtime(a_restart_leaves_the_queue_as_it_was_run());
}

async fn a_restart_leaves_the_queue_as_it_was_run() {
    let api = HttpMock::start().await;
    let (second, before) = restarted_as_another_user(&api).await;
    drained(&second).await;
    let held = before.everyone().expect("records");
    assert_eq!(held.len(), 1);
    assert_eq!(held[0].state, State::QUEUED);
    assert_eq!(held[0].owner, Owner::User(user('1')));
}

#[test]
fn the_files_of_another_users_chapter_are_not_swept_as_left_over() {
    on_runtime(the_files_of_another_users_chapter_are_not_swept_as_left_over_run());
}

async fn the_files_of_another_users_chapter_are_not_swept_as_left_over_run() {
    let api = HttpMock::start().await;
    let users = Users::guest();
    users.sign_in(&user('1'));
    let rig = rig_of(&api, &users);
    rig.queue(&[1]).await;
    let dir = rig.directory.path().join(chapter(1).as_str());
    std::fs::create_dir_all(&dir).expect("directory");
    std::fs::write(dir.join("1.png"), b"x").expect("file");
    users.sign_out();
    drained(&rig).await;
    assert!(dir.join("1.png").exists());
}

#[test]
fn a_sign_out_while_a_run_is_in_flight_ends_the_run() {
    on_runtime(a_sign_out_while_a_run_is_in_flight_ends_the_run_run());
}

async fn a_sign_out_while_a_run_is_in_flight_ends_the_run_run() {
    let api = HttpMock::start().await;
    let slow = ResponseTemplate::new(200).set_delay(Duration::from_secs(30));
    route(&api, &format!("/chapters/{}", chapter(1).as_str()), slow).await;
    let users = Users::guest();
    users.sign_in(&user('1'));
    let rig = rig_of(&api, &users);
    rig.queue(&[1]).await;
    let engine = Arc::clone(&rig.engine);
    let draining = tokio::spawn(async move { engine.drain().await.map(|run| run.how) });
    until("the chapter runs", || {
        matches!(rig.state(1), Some(State::Running(_)))
    })
    .await;
    users.sign_out();
    let ended = draining.await.expect("joined");
    assert_eq!(ended, Ok(Drained::Cancelled));
    users.sign_in(&user('1'));
    assert!(rig.state(1).is_some());
}

#[test]
fn a_chapter_held_by_the_connection_or_the_network_is_held_work_not_pending_work() {
    on_runtime(a_chapter_held_by_the_connection_or_the_network_is_held_work_not_pending_work_run());
}

async fn a_chapter_held_by_the_connection_or_the_network_is_held_work_not_pending_work_run() {
    let api = HttpMock::start().await;
    let rig = rig(Setup::on(&api.uri()));
    rig.queue(&[1, 2]).await;
    assert_eq!(rig.downloads.watch_work().current(), Work::Pending);
    let held = |number, cause| {
        rig.downloads
            .report(&chapter(number), Event::Blocked(cause))
    };
    held(1, Waiting::Connection).expect("held");
    assert_eq!(rig.downloads.watch_work().current(), Work::Pending);
    held(2, Waiting::UnmeteredNetwork).expect("held");
    assert_eq!(rig.downloads.watch_work().current(), Work::HeldByConnection);
    rig.downloads
        .report(&chapter(1), Event::Unblocked)
        .expect("released");
    assert_eq!(rig.downloads.watch_work().current(), Work::Pending);
}

/// The migration set as it was before the owner: version 1 alone.
const BEFORE_OWNERS: &[Migration] = MIGRATIONS.split_at(1).0;

fn sets(downloads: &'static [Migration]) -> [MigrationSet; 2] {
    [
        Content::set(),
        MigrationSet::new("gatuno-downloads", Tier::Domain, downloads)
            .after_sets(&["gatuno-content"]),
    ]
}

#[test]
fn rows_from_before_the_owner_belong_to_the_guest() {
    let directory = tempfile::tempdir().expect("directory");
    let path: &Path = directory.path();
    {
        let old = Database::open(path, &sets(BEFORE_OWNERS)).expect("old store");
        old.connection()
            .execute(
                "INSERT INTO downloads_chapters (chapter_id, book_id, state) \
                 VALUES (?1, ?2, 'queued')",
                [chapter(1).as_str(), AKIRA],
            )
            .expect("row");
    }
    let database = Arc::new(Database::open(path, &sets(MIGRATIONS)).expect("migrated"));
    let guest = Users::guest();
    let seen = StoredRecords::new(Arc::clone(&database), guest);
    assert_eq!(seen.all().expect("records").len(), 1);
    let signed = Users::guest();
    signed.sign_in(&user('1'));
    let other = StoredRecords::new(database, signed);
    assert!(other.all().expect("records").is_empty());
}

/// A catalog that knows the book of a chapter for the first lookup and fails the next one.
#[derive(Debug, Default)]
struct Failing(Mutex<usize>);

impl Catalog for Failing {
    fn book_of(&self, _: &ChapterId) -> Result<Option<BookId>, StoreFailure> {
        let mut seen = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        *seen = seen.saturating_add(1);
        (*seen == 1).then(|| Some(book(AKIRA))).ok_or(StoreFailure)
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
fn a_second_lookup_that_fails_gives_the_pin_back() {
    let directory = tempfile::tempdir().expect("directory");
    let pins = Arc::new(Pins::default());
    let downloads = Downloads::new(Ports {
        records: Arc::new(StoredRecords::new(common::store(), Users::guest())),
        catalog: Arc::new(Failing::default()),
        files: Arc::new(DiskFiles::new(directory.path().to_path_buf())),
        covers: Arc::<Pins>::clone(&pins),
    });
    let selection = Selection::Chapters(vec![chapter(1)]);
    let asked = common::run(downloads.apply(Request::Download, &selection));
    assert!(matches!(asked, Err(DownloadError::Store(_))), "{asked:?}");
    assert!(pins.held().is_empty());
    assert_eq!(downloads.state(&chapter(1)).expect("state"), None);
}

#[test]
fn a_record_is_stored_with_its_owner() {
    let users = Users::guest();
    users.sign_in(&user('2'));
    let records = StoredRecords::new(common::store(), users);
    let saved = Record {
        owner: Owner::User(user('2')),
        ..Record::queued(chapter(1), book(AKIRA))
    };
    records.save(&saved).expect("save");
    assert_eq!(records.get(&chapter(1)).expect("get"), Some(saved));
}

#[test]
fn held_chapters_say_what_they_wait_for() {
    use State::Queued as Held;
    let waiting = |cause| Held(gatuno_downloads::Queued::Waiting(cause));
    let work = |states: Vec<State>| Work::of(states);
    assert_eq!(work(vec![State::Paused, State::Done]), Work::Idle);
    assert_eq!(
        work(vec![waiting(Waiting::UnmeteredNetwork)]),
        Work::HeldByNetwork
    );
    assert_eq!(
        work(vec![
            waiting(Waiting::UnmeteredNetwork),
            waiting(Waiting::Connection)
        ]),
        Work::HeldByConnection
    );
    assert_eq!(
        work(vec![waiting(Waiting::Connection), State::QUEUED]),
        Work::Pending
    );
}

/// Chapter 1 has the file `1.png` of four bytes on its record.
fn keep_a_file_of(downloads: &Downloads) {
    let planned = downloads.plan(&chapter(1), vec![name("1.png")]);
    planned.expect("plan");
    let finished = Finished {
        name: name("1.png"),
        length: ByteCount::new(4),
    };
    downloads
        .complete(&chapter(1), &finished)
        .expect("complete");
}

/// Manifests that sign the user out as the answer comes, as a sign-out that lands while a chapter
/// is being planned.
#[derive(Debug)]
struct SignsOut(Arc<Users>);

impl Manifests for SignsOut {
    fn plan<'port>(
        &'port self,
        _: &'port ChapterId,
        _: Duration,
    ) -> PortFuture<'port, Result<Planned, Unplanned>> {
        self.0.sign_out();
        Box::pin(std::future::ready(Ok(Vec::new().into())))
    }
}

#[test]
fn a_task_that_ends_after_a_sign_out_leaves_the_files_of_the_user_who_left() {
    on_runtime(a_sign_out_mid_task_keeps_the_files_run());
}

async fn a_sign_out_mid_task_keeps_the_files_run() {
    let api = HttpMock::start().await;
    let users = Users::guest();
    users.sign_in(&user('1'));
    let rig = rig(Setup {
        users: Some(Arc::clone(&users)),
        manifests: Some(Arc::new(SignsOut(Arc::clone(&users)))),
        ..Setup::on(&api.uri())
    });
    rig.queue(&[1]).await;
    // A record with the file finished: one no record has finished is not kept (#983).
    keep_a_file_of(&rig.downloads);
    let file = rig.file(1, "1.png");
    std::fs::create_dir_all(file.parent().expect("directory")).expect("directory");
    std::fs::write(&file, b"kept").expect("file");
    let _run = rig.start();
    until("the user is gone", || {
        rig.downloads.watch_work().current() == Work::Idle
    })
    .await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert!(file.exists());
}
