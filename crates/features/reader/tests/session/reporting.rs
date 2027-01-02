//! The reports of one opened chapter while a save runs: a log the test holds back.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_core::{BookId, ChapterId};
use gatuno_reader::application::Reporter;
use gatuno_reader::domain::{
    Body, ContentType, Loaded, Neighbour, Neighbours, Opened, PageInfo, ProgressLog,
    ProgressWriter, Reached, ReadState, ReportFailure, Source,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::common::{AKIRA, chapter, run};

/// What was asked of the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    Open(u32),
    /// The page, and the furthest one it tells of.
    Save(u32, u32),
    Mark,
}

/// A log that says which call it is in and ends it when the test says so.
#[derive(Debug)]
struct Held {
    started: UnboundedSender<Call>,
    release: Mutex<Receiver<Result<ReadState, ReportFailure>>>,
}

impl Held {
    fn call(&self, call: Call) -> Result<ReadState, ReportFailure> {
        self.started.send(call).ok();
        let turn = self.release.lock().unwrap_or_else(PoisonError::into_inner);
        let answer = turn.recv_timeout(Duration::from_secs(10));
        drop(turn);
        answer.unwrap_or(Err(ReportFailure::Stopped))
    }
}

#[derive(Debug)]
struct Log(Arc<Held>);

impl ProgressLog for Log {
    fn begin(&self) -> Arc<dyn ProgressWriter> {
        Arc::new(Writer(Arc::clone(&self.0)))
    }

    fn resume_page(&self, _: &ChapterId) -> Option<u32> {
        None
    }
}

#[derive(Debug)]
struct Writer(Arc<Held>);

impl ProgressWriter for Writer {
    fn open(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        self.0.call(Call::Open(reached.page)).map(Opened::First)
    }

    fn save(&self, reached: &Reached) -> Result<ReadState, ReportFailure> {
        self.0.call(Call::Save(reached.page, reached.furthest))
    }

    fn mark_read(&self, _: &Reached) -> Result<(), ReportFailure> {
        self.0.call(Call::Mark).map(drop)
    }
}

/// The reports of an image chapter of ten pages, and both ends of its log.
struct Bench {
    reporter: Reporter,
    started: UnboundedReceiver<Call>,
    release: Sender<Result<ReadState, ReportFailure>>,
}

fn bench() -> Bench {
    let (started, calls) = unbounded_channel();
    let (release, released) = mpsc::channel();
    let held = Held {
        started,
        release: Mutex::new(released),
    };
    let log: Arc<dyn ProgressLog> = Arc::new(Log(Arc::new(held)));
    Bench {
        reporter: Reporter::start(&log, &Handle::current(), &ten_pages()),
        started: calls,
        release,
    }
}

fn ten_pages() -> Loaded {
    let page = |position| PageInfo {
        position,
        width: None,
        height: None,
        blur_hash: None,
    };
    Loaded {
        chapter_id: chapter(1),
        book_id: BookId::new(AKIRA).expect("id"),
        title: None,
        content_type: ContentType::Image,
        source: Source::Online,
        pages: (0..10).map(page).collect(),
        start_page: 0,
        body: Body::Pages,
        neighbours: Neighbours {
            previous: Neighbour::None,
            next: Neighbour::None,
        },
    }
}

impl Bench {
    /// Waits for the next call, which then waits for [`Bench::end`].
    async fn called(&mut self) -> Call {
        tokio::time::timeout(Duration::from_secs(10), self.started.recv())
            .await
            .expect("a call arrives")
            .expect("the log is alive")
    }

    fn end(&self, answer: Result<ReadState, ReportFailure>) {
        self.release.send(answer).expect("the call waits");
    }

    /// Waits until everything is stored; whether nothing else was asked of the log.
    async fn quiet(&mut self) -> bool {
        self.reporter.flusher().wait().await;
        self.started.try_recv().is_err()
    }
}

#[test]
fn of_the_pages_that_came_while_a_save_ran_the_last_one_is_stored() {
    run(async {
        let mut bench = bench();
        assert_eq!(bench.called().await, Call::Open(0));
        bench.reporter.visible(5);
        bench.reporter.visible(8);
        bench.reporter.visible(6);
        bench.end(Ok(ReadState::Unread));
        assert_eq!(bench.called().await, Call::Save(6, 8), "not the highest");
        bench.end(Ok(ReadState::Unread));
        assert!(bench.quiet().await);
    });
}

#[test]
fn a_return_to_the_page_that_is_being_saved_is_stored_after_it() {
    run(async {
        let mut bench = bench();
        bench.called().await;
        bench.end(Ok(ReadState::Unread));
        bench.reporter.visible(5);
        assert_eq!(bench.called().await, Call::Save(5, 5));
        bench.reporter.visible(8);
        bench.reporter.visible(5);
        bench.end(Ok(ReadState::Unread));
        assert_eq!(bench.called().await, Call::Save(5, 8), "page 8 is not kept");
        bench.end(Ok(ReadState::Unread));
        assert!(bench.quiet().await);
    });
}

#[test]
fn the_end_of_the_chapter_is_the_last_page_then_the_mark_and_no_page_undoes_it() {
    run(async {
        let mut bench = bench();
        bench.called().await;
        bench.reporter.visible(3);
        drop(bench.reporter.finish());
        bench.reporter.visible(4);
        bench.end(Ok(ReadState::Unread));
        assert_eq!(bench.called().await, Call::Save(9, 9), "it replaces page 3");
        bench.reporter.visible(5);
        bench.end(Ok(ReadState::Read));
        assert_eq!(bench.called().await, Call::Mark);
        bench.reporter.visible(6);
        bench.end(Ok(ReadState::Read));
        assert!(
            bench.quiet().await,
            "the pages of the way out are not saved"
        );
        bench.reporter.visible(7);
        assert_eq!(bench.called().await, Call::Save(7, 7));
        bench.end(Ok(ReadState::Read));
        assert!(bench.quiet().await, "the mark is asked for once");
    });
}

#[test]
fn a_refused_store_still_ends_the_wait_for_the_end_of_the_chapter() {
    run(async {
        let mut bench = bench();
        bench.called().await;
        bench.end(Ok(ReadState::Unread));
        drop(bench.reporter.finish());
        bench.called().await;
        bench.end(Err(ReportFailure::Failed("full".to_owned())));
        assert!(bench.quiet().await, "no read mark without the last page");
        drop(bench.reporter.finish());
        bench.called().await;
        bench.end(Err(ReportFailure::Stopped));
        assert!(bench.quiet().await);
        drop(bench.reporter.finish());
        assert!(bench.quiet().await, "a stopped session answers at once");
    });
}

#[test]
fn a_save_that_failed_hands_what_was_reached_on_to_the_next_one() {
    run(async {
        let mut bench = bench();
        bench.called().await;
        bench.end(Ok(ReadState::Unread));
        bench.reporter.visible(9);
        assert_eq!(bench.called().await, Call::Save(9, 9));
        bench.end(Err(ReportFailure::Failed("full".to_owned())));
        assert!(bench.quiet().await);
        bench.reporter.visible(2);
        assert_eq!(bench.called().await, Call::Save(2, 9));
        bench.end(Ok(ReadState::Unread));
        assert!(bench.quiet().await);
        bench.reporter.visible(1);
        assert_eq!(bench.called().await, Call::Save(1, 1), "told once");
        bench.end(Ok(ReadState::Unread));
        assert!(bench.quiet().await);
    });
}
