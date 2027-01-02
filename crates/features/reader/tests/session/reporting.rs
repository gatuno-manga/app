//! The reports of one opened chapter while a save runs: a log the test holds back.

use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use gatuno_core::{BookId, ChapterId};
use gatuno_progress::ChapterProgress;
use gatuno_reader::adapters::ParsedText;
use gatuno_reader::application::{Finished, Reporter};
use gatuno_reader::domain::{
    Body, ContentType, Loaded, Names, Neighbours, Opened, PageInfo, Place, ProgressLog,
    ProgressWriter, Reached, ReadState, ReportFailure, Source, TextBody, TextFormat, TextReach,
};
use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::common::{AKIRA, chapter, run};

/// What was asked of the log.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Call {
    /// The page, and the furthest one it tells of.
    Open(u32, u32),
    /// As `Open`, for a user who arrived while the chapter was being read.
    TakeOver(u32, u32),
    Show(u32),
    /// The page, and the furthest one it tells of.
    Save(u32, u32),
    /// A save of a text chapter: the page and how much of it was read.
    Text(u32, TextReach),
    /// The same, by the writer that only gives a row to a chapter with none.
    TextOpen(u32, TextReach),
    Mark,
}

/// A log that says which call it is in and ends it when the test says so.
#[derive(Debug)]
struct Held {
    started: UnboundedSender<Call>,
    release: Mutex<Receiver<Result<Opened, ReportFailure>>>,
}

impl Held {
    fn call(&self, call: Call) -> Result<Opened, ReportFailure> {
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

    fn kept(&self, _: &ChapterId) -> Option<ChapterProgress> {
        None
    }
}

/// The call of the writer that gives a row to a chapter with none.
fn opening_of(reached: &Reached) -> Call {
    match (reached.content_type, reached.reach) {
        (ContentType::Text, reach @ (TextReach::Most | TextReach::End)) => {
            Call::TextOpen(reached.page, reach)
        }
        _ => Call::Open(reached.page, reached.furthest),
    }
}

#[derive(Debug)]
struct Writer(Arc<Held>);

impl ProgressWriter for Writer {
    fn open(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        let call = opening_of(reached);
        self.0.call(call)
    }

    fn take_over(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        let call = match opening_of(reached) {
            Call::Open(page, furthest) => Call::TakeOver(page, furthest),
            text => text,
        };
        self.0.call(call)
    }

    fn save(&self, reached: &Reached) -> Result<ReadState, ReportFailure> {
        let call = match reached.content_type {
            ContentType::Text => Call::Text(reached.page, reached.reach),
            _ => Call::Save(reached.page, reached.furthest),
        };
        let saved = self.0.call(call)?;
        match saved {
            Opened::First(read) => Ok(read),
            Opened::Again => Ok(ReadState::Unread),
        }
    }

    fn show_only(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        self.0.call(Call::Show(reached.page))
    }

    fn mark_read(&self, _: &Reached) -> Result<(), ReportFailure> {
        self.0.call(Call::Mark).map(drop)
    }
}

/// The reports of an image chapter, and both ends of its log.
struct Bench {
    reporter: Reporter,
    started: UnboundedReceiver<Call>,
    release: Sender<Result<Opened, ReportFailure>>,
}

const READ: Opened = Opened::First(ReadState::Read);
const UNREAD: Opened = Opened::First(ReadState::Unread);

fn full() -> Result<Opened, ReportFailure> {
    Err(ReportFailure::Failed("full".to_owned()))
}

/// The user changed.
fn superseded() -> Result<Opened, ReportFailure> {
    Err(ReportFailure::Superseded)
}

/// The reports of a chapter that was opened at page 0 and has its row.
async fn opened() -> Bench {
    let mut bench = bench();
    assert_eq!(bench.called().await, Call::Open(0, 0));
    bench.end(Ok(UNREAD));
    bench
}

fn bench() -> Bench {
    bench_of(&pages(10, 0))
}

fn bench_of(loaded: &Loaded) -> Bench {
    let (started, calls) = unbounded_channel();
    let (release, released) = mpsc::channel();
    let held = Held {
        started,
        release: Mutex::new(released),
    };
    let log: Arc<dyn ProgressLog> = Arc::new(Log(Arc::new(held)));
    Bench {
        reporter: Reporter::start(&log, &Handle::current(), loaded),
        started: calls,
        release,
    }
}

/// An image chapter of `count` pages, opened at `start_page`.
fn pages(count: u32, start_page: u32) -> Loaded {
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
            next: None,
            number: "1".to_owned(),
        }),
        content_type: ContentType::Image,
        source: Source::Online,
        pages: (0..count).map(page).collect(),
        start_page,
        body: Body::Pages,
        neighbours: Neighbours::none(),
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

    fn end(&self, answer: Result<Opened, ReportFailure>) {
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
        assert_eq!(bench.called().await, Call::Open(0, 0));
        bench.reporter.visible(5);
        bench.reporter.visible(8);
        bench.reporter.visible(6);
        bench.end(Ok(UNREAD));
        assert_eq!(bench.called().await, Call::Save(6, 8), "not the highest");
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
    });
}

#[test]
fn a_return_to_the_page_that_is_being_saved_is_stored_after_it() {
    run(async {
        let mut bench = bench();
        bench.called().await;
        bench.end(Ok(UNREAD));
        bench.reporter.visible(5);
        assert_eq!(bench.called().await, Call::Save(5, 5));
        bench.reporter.visible(8);
        bench.reporter.visible(5);
        bench.end(Ok(UNREAD));
        assert_eq!(bench.called().await, Call::Save(5, 8), "page 8 is not kept");
        bench.end(Ok(UNREAD));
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
        bench.end(Ok(UNREAD));
        assert_eq!(bench.called().await, Call::Save(9, 9), "it replaces page 3");
        bench.reporter.visible(5);
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.reporter.visible(6);
        bench.end(Ok(READ));
        assert!(
            bench.quiet().await,
            "the pages of the way out are not saved"
        );
        bench.reporter.visible(7);
        assert_eq!(bench.called().await, Call::Save(7, 7));
        bench.end(Ok(READ));
        assert!(bench.quiet().await, "the mark is asked for once");
    });
}

#[test]
fn a_page_shown_while_the_chapter_is_finished_is_where_the_reader_is() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(3);
        bench.called().await;
        bench.end(Ok(UNREAD));
        let finishing = bench.reporter.finish();
        assert_eq!(bench.called().await, Call::Save(9, 9));
        bench.reporter.visible(5);
        bench.end(Ok(UNREAD));
        assert_eq!(finishing.wait().await, Finished::Stored);
        bench.reporter.visible(5);
        assert!(bench.quiet().await, "page 5 again is not a move");
        bench.reporter.visible(3);
        assert_eq!(bench.called().await, Call::Save(3, 3));
        bench.end(Ok(UNREAD));
    });
}

#[test]
fn a_finish_the_store_refused_says_so_and_another_one_can_store_it() {
    run(async {
        let mut bench = opened().await;
        let refused = bench.reporter.finish();
        assert_eq!(bench.called().await, Call::Save(9, 9));
        bench.end(full());
        assert_eq!(refused.wait().await, Finished::Failed);
        let unmarked = bench.reporter.finish();
        assert_eq!(bench.called().await, Call::Save(9, 9));
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.end(full());
        assert_eq!(unmarked.wait().await, Finished::Failed, "no read mark");
        let stored = bench.reporter.finish();
        bench.called().await;
        bench.end(Ok(READ));
        bench.called().await;
        bench.end(Ok(READ));
        assert_eq!(stored.wait().await, Finished::Stored);
    });
}

#[test]
fn a_finish_of_a_session_that_stopped_has_nothing_to_store() {
    run(async {
        let mut bench = opened().await;
        let stopped = bench.reporter.finish();
        bench.called().await;
        bench.end(Err(ReportFailure::Stopped));
        assert_eq!(stopped.wait().await, Finished::Nothing);
        assert_eq!(bench.reporter.finish().wait().await, Finished::Nothing);
        assert!(bench.quiet().await);
    });
}

#[test]
fn a_finish_that_failed_is_told_by_the_next_page() {
    run(async {
        let mut bench = opened().await;
        let refused = bench.reporter.finish();
        bench.called().await;
        bench.end(full());
        refused.wait().await;
        bench.reporter.visible(4);
        assert_eq!(bench.called().await, Call::Save(4, 9));
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
    });
}

#[test]
fn a_save_that_failed_hands_what_was_reached_on_to_the_next_one() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(9);
        assert_eq!(bench.called().await, Call::Save(9, 9));
        bench.end(full());
        bench.reporter.visible(2);
        assert_eq!(bench.called().await, Call::Save(2, 9));
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
        bench.reporter.visible(1);
        assert_eq!(bench.called().await, Call::Save(1, 1), "told once");
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
    });
}

#[test]
fn a_read_mark_that_failed_is_asked_for_by_the_next_save_with_what_was_reached() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(8);
        assert_eq!(bench.called().await, Call::Save(8, 8));
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.end(full());
        bench.reporter.visible(2);
        assert_eq!(bench.called().await, Call::Save(2, 8));
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.end(Ok(READ));
        assert!(bench.quiet().await);
    });
}

#[test]
fn the_furthest_of_a_failed_save_and_of_the_pages_after_it_is_told() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(4);
        assert_eq!(bench.called().await, Call::Save(4, 4));
        // While the save runs the reader goes further, and the save then fails.
        bench.reporter.visible(8);
        bench.reporter.visible(3);
        bench.end(full());
        assert_eq!(bench.called().await, Call::Save(3, 8), "not page 4");
        bench.end(full());
        bench.reporter.visible(5);
        assert_eq!(bench.called().await, Call::Save(5, 8), "not page 5");
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
    });
}

#[test]
fn a_flush_tries_a_failed_save_once_more_and_not_for_ever() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(6);
        bench.called().await;
        bench.end(full());
        let flusher = bench.reporter.flusher();
        assert_eq!(bench.called().await, Call::Save(6, 6));
        bench.end(full());
        flusher.wait().await;
        assert!(bench.started.try_recv().is_err(), "once per flush");
        let flusher = bench.reporter.flusher();
        assert_eq!(bench.called().await, Call::Save(6, 6));
        bench.end(Ok(UNREAD));
        flusher.wait().await;
        assert!(bench.quiet().await, "it is stored");
    });
}

#[test]
fn the_close_tries_a_failed_save_once_more_also_one_that_still_runs() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(6);
        assert_eq!(bench.called().await, Call::Save(6, 6));
        let Bench {
            reporter,
            mut started,
            release,
        } = bench;
        drop(reporter);
        release.send(full()).expect("the call waits");
        let wait = tokio::time::timeout(Duration::from_secs(10), started.recv());
        assert_eq!(wait.await.expect("in time"), Some(Call::Save(6, 6)));
        release.send(full()).expect("the call waits");
        let end = tokio::time::timeout(Duration::from_secs(10), started.recv());
        assert_eq!(end.await.expect("in time"), None, "once");
    });
}

#[test]
fn a_new_user_gets_the_page_and_what_was_reached_only_when_they_have_no_row() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(1);
        assert_eq!(bench.called().await, Call::Save(1, 1));
        bench.reporter.visible(9);
        bench.reporter.visible(4);
        bench.end(Ok(UNREAD));
        assert_eq!(bench.called().await, Call::Save(4, 9));
        bench.end(superseded());
        assert_eq!(bench.called().await, Call::TakeOver(4, 9), "not a save");
        bench.end(Ok(UNREAD));
        bench.reporter.visible(5);
        assert_eq!(bench.called().await, Call::Save(5, 5), "their row now");
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
    });
}

#[test]
fn the_reports_stop_when_the_new_user_has_a_row() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(4);
        bench.called().await;
        bench.end(superseded());
        assert_eq!(bench.called().await, Call::TakeOver(4, 4));
        bench.end(Ok(Opened::Again));
        bench.reporter.visible(5);
        assert!(bench.quiet().await);
        assert_eq!(bench.reporter.finish().wait().await, Finished::Nothing);
    });
}

#[test]
fn a_store_that_fails_for_the_new_user_does_not_open_their_row_to_saves() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(4);
        bench.called().await;
        bench.end(superseded());
        assert_eq!(bench.called().await, Call::TakeOver(4, 4));
        bench.end(full());
        bench.reporter.visible(5);
        assert_eq!(
            bench.called().await,
            Call::TakeOver(5, 5),
            "still not a save"
        );
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
    });
}

#[test]
fn a_new_user_gets_a_read_mark_of_their_own() {
    run(async {
        let mut bench = opened().await;
        bench.reporter.visible(8);
        bench.called().await;
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.end(Ok(READ));
        bench.reporter.visible(9);
        assert_eq!(bench.called().await, Call::Save(9, 9));
        bench.end(superseded());
        assert_eq!(bench.called().await, Call::TakeOver(9, 9));
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark, "the first was another's");
        bench.end(Ok(READ));
        assert!(bench.quiet().await);
    });
}

#[test]
fn the_page_before_the_opening_one_counts_as_there_and_is_not_saved() {
    run(async {
        let mut bench = bench_of(&pages(10, 6));
        assert_eq!(bench.called().await, Call::Open(6, 6));
        bench.end(Ok(UNREAD));
        bench.reporter.visible(0);
        bench.reporter.visible(4);
        assert_eq!(bench.reporter.page(), 6, "on the way there");
        bench.reporter.visible(5);
        assert_eq!(bench.reporter.page(), 5);
        bench.reporter.visible(6);
        bench.reporter.visible(6);
        assert!(bench.quiet().await, "the opening page is not a move");
        bench.reporter.visible(5);
        assert_eq!(bench.called().await, Call::Save(5, 5));
        bench.end(Ok(UNREAD));
    });
}

#[test]
fn going_back_from_the_page_before_the_opening_one_is_saved() {
    run(async {
        let mut bench = bench_of(&pages(10, 6));
        bench.called().await;
        bench.end(Ok(UNREAD));
        bench.reporter.visible(5);
        bench.reporter.visible(3);
        assert_eq!(bench.called().await, Call::Save(3, 3));
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
    });
}

#[test]
fn the_page_of_a_chapter_of_one_page_is_its_end_when_it_is_shown() {
    run(async {
        let mut bench = bench_of(&pages(1, 0));
        bench.called().await;
        bench.end(Ok(Opened::Again));
        assert!(bench.quiet().await, "opening is not showing");
        bench.reporter.visible(0);
        assert_eq!(bench.called().await, Call::Show(0));
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.end(Ok(READ));
        bench.reporter.visible(0);
        assert!(bench.quiet().await, "once");
    });
}

#[test]
fn a_held_move_of_a_user_who_did_not_move_saves_nothing_again() {
    run(async {
        let mut bench = bench_of(&pages(1, 0));
        bench.called().await;
        bench.end(Ok(Opened::Again));
        bench.reporter.visible(0);
        assert_eq!(bench.called().await, Call::Show(0));
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
        // As after a position of the server was seen: what was saved was no move of the user.
        bench.reporter.save_held();
        assert!(bench.quiet().await);
    });
}

/// A text chapter of 10 paragraphs of 150 words: 5 pages.
fn text_chapter() -> Loaded {
    let paragraph = vec!["w"; 150].join(" ");
    let content = vec![paragraph; 10].join("\n\n");
    let body = TextBody::parsed(&ParsedText::new(), TextFormat::Plain, &content);
    Loaded {
        content_type: ContentType::Text,
        body: Body::Text(body),
        ..pages(5, 0)
    }
}

/// A screen one paragraph high with its top at `block`, plus `thousandths` of it.
fn show(bench: &Bench, block: u32, thousandths: u16) {
    let top = Place { block, thousandths };
    let bottom = Place {
        block: block.saturating_add(1),
        thousandths,
    };
    bench.reporter.seen(top, bottom);
}

/// The reports of [`text_chapter`], with its row and the first screen at the top.
async fn reading_text() -> Bench {
    let mut bench = bench_of(&text_chapter());
    assert_eq!(bench.called().await, Call::Open(0, 0));
    bench.end(Ok(UNREAD));
    show(&bench, 0, 0);
    assert!(bench.quiet().await, "the first screen is not a move");
    bench
}

#[test]
fn an_80_percent_that_came_and_went_while_a_save_ran_is_told() {
    run(async {
        let mut bench = reading_text().await;
        show(&bench, 2, 0);
        assert_eq!(bench.called().await, Call::Text(1, TextReach::Partly));
        show(&bench, 8, 0);
        show(&bench, 4, 0);
        bench.end(Ok(UNREAD));
        assert_eq!(bench.called().await, Call::Text(2, TextReach::Most));
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.end(Ok(READ));
        assert!(bench.quiet().await);
    });
}

#[test]
fn an_end_whose_save_failed_is_told_by_the_next_one() {
    run(async {
        let mut bench = reading_text().await;
        bench.reporter.seen(
            Place {
                block: 9,
                thousandths: 0,
            },
            Place {
                block: 9,
                thousandths: 1000,
            },
        );
        assert_eq!(bench.called().await, Call::Text(4, TextReach::End));
        bench.end(full());
        show(&bench, 2, 0);
        assert_eq!(bench.called().await, Call::Text(1, TextReach::End));
        bench.end(Ok(UNREAD));
        assert!(bench.quiet().await);
    });
}

#[test]
fn a_text_chapter_that_is_finished_tells_of_its_end() {
    run(async {
        let mut bench = reading_text().await;
        let finishing = bench.reporter.finish();
        assert_eq!(bench.called().await, Call::Text(4, TextReach::End));
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.end(Ok(READ));
        assert_eq!(finishing.wait().await, Finished::Stored);
    });
}

#[test]
fn a_text_reports_nothing_while_its_end_waits_to_be_stored() {
    run(async {
        let mut bench = reading_text().await;
        let finishing = bench.reporter.finish();
        assert_eq!(bench.called().await, Call::Text(4, TextReach::End));
        show(&bench, 2, 0);
        show(&bench, 4, 0);
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.end(Ok(READ));
        assert_eq!(finishing.wait().await, Finished::Stored);
        assert!(bench.quiet().await, "the pages of the way out");
    });
}

#[test]
fn a_change_of_user_carries_what_was_read_of_a_text() {
    run(async {
        let mut bench = reading_text().await;
        show(&bench, 8, 0);
        assert_eq!(bench.called().await, Call::Text(4, TextReach::Most));
        bench.end(superseded());
        assert_eq!(bench.called().await, Call::TextOpen(4, TextReach::Most));
        bench.end(Ok(READ));
        assert_eq!(bench.called().await, Call::Mark);
        bench.end(Ok(READ));
        assert!(bench.quiet().await);
    });
}
