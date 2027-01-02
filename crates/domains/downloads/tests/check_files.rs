//! The files of the done chapters are checked at every start, also with nothing to run
//! (`DOWN-C21`, `DOWN-O4`, #852), and no reader is shown a chapter as done that lost one, before
//! the check is over or after it.

#![cfg(test)]

pub mod common;

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_core::ChapterId;
use gatuno_downloads::{
    Applied, ByteCount, DiskFiles, Downloads, Event, FileName, Files, Finished, Link, Ports,
    Request, Selection, State, StoredRecords, Totals,
};
use gatuno_store::Database;
use gatuno_testkit::HttpMock;

use common::fakes::Switch;
use common::rig::{Setup, on_runtime, rig, until};
use common::{AKIRA, Library, Pins, Users, book, chapter, name, run, store, user, write_file};

const PAGE: &str = "pages/0001.webp";

/// Something to do in the middle of a check.
type Meanwhile = Box<dyn FnOnce() + Send>;

/// The real disk, which does something once when it is asked for the length of a file.
struct Meddling {
    inner: DiskFiles,
    meanwhile: Mutex<Option<Meanwhile>>,
}

impl std::fmt::Debug for Meddling {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.debug_struct("Meddling").finish_non_exhaustive()
    }
}

impl Meddling {
    fn plan(&self, meanwhile: Meanwhile) {
        *self.slot() = Some(meanwhile);
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<Meanwhile>> {
        let slot = self.meanwhile.lock();
        slot.unwrap_or_else(PoisonError::into_inner)
    }
}

impl Files for Meddling {
    fn length(&self, chapter: &ChapterId, name: &FileName) -> Option<ByteCount> {
        let length = self.inner.length(chapter, name);
        let meanwhile = self.slot().take();
        meanwhile.map(|act| act()).unwrap_or_default();
        length
    }

    fn path(&self, chapter: &ChapterId, name: &FileName) -> PathBuf {
        self.inner.path(chapter, name)
    }

    fn remove_temporaries(&self, unfinished: &[ChapterId]) {
        self.inner.remove_temporaries(unfinished);
    }

    fn remove_unlisted(&self, listed: &[ChapterId]) {
        self.inner.remove_unlisted(listed);
    }

    fn remove_chapter(&self, chapter: &ChapterId) {
        self.inner.remove_chapter(chapter);
    }

    fn names(&self, chapter: &ChapterId) -> Vec<FileName> {
        self.inner.names(chapter)
    }

    fn remove_file(&self, chapter: &ChapterId, name: &FileName) {
        self.inner.remove_file(chapter, name);
    }
}

/// The downloads of a device, as one process after another opens them.
struct Phone {
    database: Arc<Database>,
    library: Arc<Library>,
    users: Arc<Users>,
    directory: tempfile::TempDir,
}

impl Phone {
    fn new() -> Self {
        let library = Library::new(2);
        let chapters: Vec<_> = (1..=200).map(chapter).collect();
        library.shelve(&book(AKIRA), &chapters);
        Self {
            database: store(),
            library,
            users: Users::guest(),
            directory: tempfile::tempdir().expect("directory"),
        }
    }

    /// The downloads of a new process.
    fn start(&self) -> (Arc<Downloads>, Arc<Meddling>) {
        let files = Arc::new(Meddling {
            inner: DiskFiles::new(self.root().to_path_buf()),
            meanwhile: Mutex::default(),
        });
        let downloads = Downloads::new(Ports {
            records: Arc::new(StoredRecords::new(
                Arc::clone(&self.database),
                Arc::<Users>::clone(&self.users),
            )),
            catalog: Arc::<Library>::clone(&self.library),
            files: Arc::<Meddling>::clone(&files),
            covers: Arc::new(Pins::default()),
        });
        (Arc::new(downloads), files)
    }

    fn root(&self) -> &Path {
        self.directory.path()
    }

    fn page(&self, number: u32) -> PathBuf {
        self.root().join(chapter(number).as_str()).join(PAGE)
    }

    /// An earlier process that finished the chapters, each with one page of ten bytes.
    fn finished(&self, numbers: &[u32]) {
        let (downloads, _) = self.start();
        let () = numbers
            .iter()
            .map(|number| self.finish(&downloads, *number))
            .collect();
    }

    fn finish(&self, downloads: &Downloads, number: u32) {
        ask(downloads, Request::Download, number);
        let target = chapter(number);
        downloads.report(&target, Event::Started).expect("started");
        downloads.plan(&target, vec![name(PAGE)]).expect("plan");
        write_file(&self.page(number), 10);
        let done = Finished {
            name: name(PAGE),
            length: ByteCount::new(10),
        };
        downloads.complete(&target, &done).expect("complete");
        downloads.report(&target, Event::Finished).expect("done");
    }

    fn lose(&self, number: u32) {
        std::fs::remove_file(self.page(number)).expect("remove");
    }
}

fn ask(downloads: &Downloads, asked: Request, number: u32) -> Applied {
    let selection = Selection::Chapters(vec![chapter(number)]);
    run(downloads.apply(asked, &selection)).expect("request")
}

fn state(downloads: &Downloads, number: u32) -> Option<State> {
    downloads.state(&chapter(number)).expect("state")
}

/// The state in the store, whatever a reader is shown.
fn stored(downloads: &Downloads, number: u32) -> Option<State> {
    let record = downloads.record(&chapter(number)).expect("record");
    record.map(|each| each.state)
}

/// Chapters 1 and 2 finished, and the file of the first lost, as a new process finds them.
fn one_lost() -> (Phone, Arc<Downloads>) {
    let phone = Phone::new();
    phone.finished(&[1, 2]);
    phone.lose(1);
    let (downloads, _) = phone.start();
    (phone, downloads)
}

fn shown() -> Vec<(ChapterId, State)> {
    vec![(chapter(1), State::Paused), (chapter(2), State::Done)]
}

const ONE: Totals = Totals {
    chapters: 1,
    files: 1,
    size: ByteCount::new(10),
};

#[test]
fn a_chapter_that_lost_a_file_is_shown_as_paused_by_every_read_before_the_check() {
    let (_phone, downloads) = one_lost();
    let akira = book(AKIRA);
    assert_eq!(state(&downloads, 1), Some(State::Paused));
    assert_eq!(downloads.chapter_states(&akira), Ok(shown()));
    assert_eq!(downloads.summary(&akira).expect("summary").chapters.done, 1);
    assert_eq!(downloads.totals(), Ok(ONE));
    assert_eq!(downloads.totals_of(&akira), Ok(ONE));
    assert_eq!(stored(&downloads, 1), Some(State::Done), "a read writes");
}

#[test]
fn a_chapter_that_lost_a_file_is_shown_as_paused_by_every_watch_before_the_check() {
    let (_phone, downloads) = one_lost();
    let akira = book(AKIRA);
    let watched = downloads.watch_chapter(&chapter(1)).current();
    assert_eq!(watched, Some(State::Paused));
    assert_eq!(downloads.watch_chapter_states(&akira).current(), shown());
    assert_eq!(downloads.watch_book(&akira).current().chapters.done, 1);
    assert_eq!(downloads.watch_totals().current(), ONE);
    assert_eq!(downloads.watch_book_totals(&akira).current(), ONE);
}

#[test]
fn the_check_pauses_the_chapter_for_good_and_a_read_after_it_does_not_ask_the_disk() {
    let phone = Phone::new();
    phone.finished(&[1, 2]);
    phone.lose(1);
    let (downloads, files) = phone.start();
    assert_eq!(downloads.check_files(), Ok(1));
    assert_eq!(stored(&downloads, 1), Some(State::Paused));
    files.plan(Box::new(|| panic!("the disk was asked")));
    assert_eq!(state(&downloads, 2), Some(State::Done));
}

#[test]
fn a_chapter_shown_as_paused_resumes_before_the_check_and_forgets_the_lost_file() {
    let phone = Phone::new();
    phone.finished(&[1]);
    phone.lose(1);
    let (downloads, _) = phone.start();
    assert_eq!(ask(&downloads, Request::Resume, 1).changed, 1);
    let record = downloads.record(&chapter(1)).expect("record");
    let record = record.expect("some");
    assert_eq!(
        (record.state, record.files[0].length),
        (State::QUEUED, None)
    );
    assert_eq!(downloads.check_files(), Ok(0));
    assert_eq!(stored(&downloads, 1), Some(State::QUEUED));
}

#[test]
fn every_page_of_a_long_list_is_checked() {
    let phone = Phone::new();
    let numbers: Vec<_> = (1..=120).collect();
    phone.finished(&numbers);
    for number in [1, 50, 51, 100, 101, 120] {
        phone.lose(number);
    }
    let (downloads, _) = phone.start();
    assert_eq!(downloads.check_files(), Ok(6));
    assert_eq!(stored(&downloads, 120), Some(State::Paused));
    assert_eq!(stored(&downloads, 119), Some(State::Done));
}

#[test]
fn the_records_of_another_user_are_checked_and_their_files_stay() {
    let phone = Phone::new();
    phone.users.sign_in(&user('1'));
    phone.finished(&[1, 2]);
    phone.lose(1);
    phone.users.sign_in(&user('2'));
    let (downloads, _) = phone.start();
    assert_eq!(downloads.check_files(), Ok(1));
    assert!(phone.page(2).exists());
    phone.users.sign_in(&user('1'));
    assert_eq!(stored(&downloads, 1), Some(State::Paused));
    assert_eq!(stored(&downloads, 2), Some(State::Done));
}

/// The delete takes the lock of the writers: a check that held it while it reads the disk would
/// never end here.
#[test]
fn a_chapter_deleted_during_the_check_stays_deleted() {
    let phone = Phone::new();
    phone.finished(&[1]);
    phone.lose(1);
    let (downloads, files) = phone.start();
    let other = Arc::clone(&downloads);
    files.plan(Box::new(move || {
        std::thread::spawn(move || ask(&other, Request::Delete, 1))
            .join()
            .map(drop)
            .expect("delete");
    }));
    assert_eq!(downloads.check_files(), Ok(0));
    assert_eq!(stored(&downloads, 1), None);
}

#[test]
fn a_chapter_whose_file_is_back_when_the_check_looks_again_stays_done() {
    let phone = Phone::new();
    phone.finished(&[1]);
    phone.lose(1);
    let (downloads, files) = phone.start();
    let page = phone.page(1);
    files.plan(Box::new(move || write_file(&page, 10)));
    assert_eq!(downloads.check_files(), Ok(0));
    assert_eq!(stored(&downloads, 1), Some(State::Done));
}

#[test]
fn the_check_runs_beside_a_live_run_and_leaves_its_files_alone() {
    let phone = Phone::new();
    phone.finished(&[1]);
    phone.lose(1);
    let (downloads, _) = phone.start();
    ask(&downloads, Request::Download, 2);
    downloads.report(&chapter(2), Event::Started).expect("run");
    let temporary = phone.root().join(".partial").join("one");
    write_file(&temporary, 3);
    let unlisted = phone.root().join(chapter(9).as_str()).join(PAGE);
    write_file(&unlisted, 3);
    assert_eq!(downloads.check_files(), Ok(1));
    assert!(temporary.exists() && unlisted.exists());
    assert!(matches!(stored(&downloads, 2), Some(State::Running(_))));
}

/// Nothing is queued, so the shell asks for no run: the start alone finds the lost file.
#[test]
fn a_start_with_nothing_to_run_checks_the_files() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let mut setup = Setup::on(&api.uri());
        setup.reach = Some(Switch::new(Link::Reachable));
        let rig = rig(setup);
        rig.queue(&[1]).await;
        let target = chapter(1);
        let downloads = &rig.downloads;
        downloads.report(&target, Event::Started).expect("started");
        downloads.plan(&target, vec![name(PAGE)]).expect("plan");
        let done = Finished {
            name: name(PAGE),
            length: ByteCount::new(10),
        };
        downloads.complete(&target, &done).expect("complete");
        downloads.report(&target, Event::Finished).expect("done");
        assert_eq!(stored(downloads, 1), Some(State::Done));

        let _following = rig.engine.follow();

        until("paused", || stored(downloads, 1) == Some(State::Paused)).await;
    });
}
