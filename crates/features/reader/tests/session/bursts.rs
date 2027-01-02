//! What a burst of pages leaves in the real store when it comes while a save is held: the last
//! page, and what the furthest one made true.

use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_core::{BookId, ChapterId};
use gatuno_progress::{ChapterProgress, Completion, UserKey};
use gatuno_reader::adapters::StoredReports;
use gatuno_reader::application::Reporter;
use gatuno_reader::domain::{
    Body, ContentType, Loaded, Names, Neighbour, Neighbours, Opened, PageInfo, ProgressLog,
    ProgressWriter, Reached, ReadState, ReportFailure, Source,
};
use tokio::runtime::Handle;

use super::common::{AKIRA, Rig, chapter, rig, run};

/// The reports of the app, whose open waits for the test.
#[derive(Debug)]
struct Slow {
    stored: Arc<dyn ProgressLog>,
    turn: Arc<Mutex<Receiver<()>>>,
}

impl ProgressLog for Slow {
    fn begin(&self) -> Arc<dyn ProgressWriter> {
        Arc::new(SlowWriter {
            stored: self.stored.begin(),
            turn: Arc::clone(&self.turn),
        })
    }

    fn kept(&self, chapter: &ChapterId) -> Option<ChapterProgress> {
        self.stored.kept(chapter)
    }
}

#[derive(Debug)]
struct SlowWriter {
    stored: Arc<dyn ProgressWriter>,
    turn: Arc<Mutex<Receiver<()>>>,
}

impl ProgressWriter for SlowWriter {
    fn open(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        let turn = self.turn.lock().unwrap_or_else(PoisonError::into_inner);
        let released = turn.recv_timeout(Duration::from_secs(10));
        drop(turn);
        released.map_err(|_| ReportFailure::Stopped)?;
        self.stored.open(reached)
    }

    fn take_over(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        self.stored.take_over(reached)
    }

    fn save(&self, reached: &Reached) -> Result<ReadState, ReportFailure> {
        self.stored.save(reached)
    }

    fn show_only(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        self.stored.show_only(reached)
    }

    fn mark_read(&self, reached: &Reached) -> Result<(), ReportFailure> {
        self.stored.mark_read(reached)
    }
}

/// The reports of an image chapter of twenty pages, its open held until the sender is used.
fn held(rig: &Rig) -> (Reporter, Sender<()>) {
    let (release, turn) = channel();
    let log: Arc<dyn ProgressLog> = Arc::new(Slow {
        stored: Arc::new(StoredReports::new(Arc::clone(&rig.progress))),
        turn: Arc::new(Mutex::new(turn)),
    });
    let reporter = Reporter::start(&log, &Handle::current(), &twenty_pages());
    (reporter, release)
}

fn twenty_pages() -> Loaded {
    let page = |position| PageInfo {
        position,
        width: None,
        height: None,
        blur_hash: None,
    };
    Loaded {
        scan_groups: Vec::new(),
        chapter_id: chapter(1),
        book_id: BookId::new(AKIRA).expect("id"),
        title: None,
        names: Box::new(Names {
            book_title: None,
            number: "1".to_owned(),
        }),
        content_type: ContentType::Image,
        source: Source::Online,
        pages: (0..20).map(page).collect(),
        start_page: 0,
        body: Body::Pages,
        neighbours: Neighbours {
            previous: Neighbour::None,
            next: Neighbour::None,
        },
    }
}

/// The page, the completion and whether the chapter has a read mark.
fn kept(rig: &Rig) -> (u32, Completion, bool) {
    let row = rig.progress.progress(&UserKey::Guest, &chapter(1));
    let row = row.expect("store").expect("row");
    let mark = rig.progress.read_mark(&UserKey::Guest, &chapter(1));
    (row.page, row.completion, mark.expect("store").is_some())
}

fn show(reporter: &Reporter, pages: [u32; 3]) {
    for page in pages {
        reporter.visible(page);
    }
}

/// Shows `pages` while the open is held. Nothing is reported after them: the app went to the
/// background, which ends nothing and asks for nothing.
async fn then_background(pages: [u32; 3]) -> (u32, Completion, bool) {
    let rig = rig().await;
    let (reporter, release) = held(&rig);
    show(&reporter, pages);
    release.send(()).expect("the open waits");
    reporter.flusher().wait().await;
    kept(&rig)
}

/// As [`then_background`], with the reader closed while the save is still held.
async fn then_closed(pages: [u32; 3]) -> (u32, Completion, bool) {
    let rig = rig().await;
    let (reporter, release) = held(&rig);
    show(&reporter, pages);
    let saved = reporter.flusher();
    drop(reporter);
    release.send(()).expect("the open waits");
    saved.wait().await;
    kept(&rig)
}

#[test]
fn a_last_page_that_came_and_went_completes_and_marks_the_chapter() {
    let expected = (17, Completion::Completed, true);
    assert_eq!(run(then_background([18, 19, 17])), expected);
    assert_eq!(run(then_closed([18, 19, 17])), expected);
}

#[test]
fn eighty_percent_that_came_and_went_marks_the_chapter_and_does_not_complete_it() {
    let expected = (10, Completion::Reading, true);
    assert_eq!(run(then_background([14, 15, 10])), expected);
    assert_eq!(run(then_closed([14, 15, 10])), expected);
}

#[test]
fn a_burst_below_the_threshold_marks_nothing() {
    let expected = (10, Completion::Reading, false);
    assert_eq!(run(then_background([13, 14, 10])), expected);
}
