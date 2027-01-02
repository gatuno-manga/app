//! The orders a run, a reload and a reader's tasks can come in, each forced: a port of
//! `progress` that does the other thing in the middle of the reader's call.

#![cfg(test)]
#![expect(
    clippy::excessive_nesting,
    clippy::missing_panics_doc,
    reason = "a test: a failure fails it"
)]

/// The ids the ports use.
pub mod common {
    use gatuno_core::{BookId, ChapterId};

    /// A book, from its number.
    #[must_use]
    pub fn book(number: u32) -> BookId {
        BookId::new(&format!("123e4567-e89b-12d3-a456-4266141741{number:02}")).expect("id")
    }

    /// A chapter, from its number.
    #[must_use]
    pub fn chapter(number: u32) -> ChapterId {
        ChapterId::new(&format!("123e4567-e89b-12d3-a456-4266141742{number:02}")).expect("id")
    }
}

#[path = "sync_sim/ports.rs"]
pub mod ports;

use std::future::pending;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use gatuno_content::Content;
use gatuno_core::{ChapterId, Generation, RequestScope, UserId};
use gatuno_progress::{
    BatchAnswer, ChapterProgress, Completion, Elsewhere, Held, MarkOutcome, Progress, PullAnswer,
    PulledRow, PushAnswer, RowState, Scope, ScopeSource, Stamp, StoredProgress, SyncFuture,
    SyncServer,
};
use gatuno_reader::application::{Screen, Start};
use gatuno_reader::domain::{
    Attending, Following, News, Opened, ProgressLog, ProgressWriter, Reached, ReadState,
    ReportFailure, State,
};
use gatuno_store::Migrations;
use gatuno_testkit::time::sleep;
use gatuno_testkit::{block_on, in_memory_store};
use tokio::runtime::Handle;

use common::{book, chapter};

fn scope() -> Scope {
    let user = UserId::new("123e4567-e89b-12d3-a456-4266141740a1").expect("id");
    Scope::new(&RequestScope::new(Generation::new(0), Some(user)))
}

#[derive(Debug)]
struct Fixed;

impl ScopeSource for Fixed {
    fn current(&self) -> Scope {
        scope()
    }
}

fn progress() -> Progress {
    let sets = [Content::set(), Progress::set()];
    let database = Arc::new(in_memory_store(&sets).expect("store"));
    let scopes: Arc<dyn ScopeSource> = Arc::new(Fixed);
    let store = Arc::new(StoredProgress::new(database, Arc::clone(&scopes)));
    Progress::new(store, scopes)
}

fn open(
    progress: &Progress,
    log: impl FnOnce(Arc<dyn ProgressLog>) -> Arc<dyn ProgressLog>,
) -> Screen {
    let mut ports = ports::ports(progress, &Arc::default());
    ports.progress = log(Arc::clone(&ports.progress));
    let start = Start {
        chapter: chapter(1),
        page: None,
    };
    Screen::open(ports, &Handle::current(), start)
}

fn start_page(screen: &Screen) -> u32 {
    match screen.state() {
        State::Loaded(loaded) => loaded.start_page,
        other => panic!("not loaded: {other:?}"),
    }
}

fn row_at(page: u32) -> Elsewhere {
    Elsewhere::Row {
        page,
        total_pages: Some(10),
        completion: Completion::Reading,
    }
}

/// A server that only has page 8 of chapter 1.
#[derive(Debug)]
struct Server;

impl SyncServer for Server {
    fn pull<'c>(&'c self, _: &'c Scope, _: Option<&'c str>) -> SyncFuture<'c, PullAnswer> {
        Box::pin(async {
            let row = PulledRow {
                book: book(1),
                chapter: chapter(1),
                page: 8,
                total_pages: Some(10),
                completion: Completion::Reading,
                state: RowState::Live,
                stamp: Stamp::parse("2026-02-03T04:05:06.000Z").expect("stamp"),
            };
            Ok(PullAnswer {
                rows: vec![row],
                cursor: None,
            })
        })
    }

    fn push<'c>(
        &'c self,
        _: &'c Scope,
        _: (Option<&'c str>, &'c [ChapterProgress]),
    ) -> SyncFuture<'c, PushAnswer> {
        Box::pin(pending())
    }

    fn mark_batch<'c>(&'c self, _: &'c Scope, _: &'c [ChapterId]) -> SyncFuture<'c, BatchAnswer> {
        Box::pin(pending())
    }

    fn mark_one<'c>(&'c self, _: &'c Scope, _: &'c ChapterId) -> SyncFuture<'c, MarkOutcome> {
        Box::pin(pending())
    }
}

/// A whole pull lands between the read of the kept row and its use.
#[derive(Debug)]
struct Between {
    inner: Arc<dyn ProgressLog>,
    progress: Progress,
}

impl ProgressLog for Between {
    fn begin(&self) -> Arc<dyn ProgressWriter> {
        self.inner.begin()
    }

    fn kept(&self, chapter: &ChapterId) -> Option<ChapterProgress> {
        let old = self.inner.kept(chapter);
        let operation = self.progress.begin();
        Handle::current()
            .block_on(operation.pull(&Server))
            .expect("pull");
        old
    }

    fn follow(&self, chapter: &ChapterId) -> Option<Box<dyn Following>> {
        self.inner.follow(chapter)
    }
}

#[test]
fn a_position_stored_between_the_read_of_the_kept_row_and_the_open_reaches_the_reader() {
    block_on(async {
        let progress = progress();
        let screen = open(&progress, |inner| {
            Arc::new(Between {
                inner,
                progress: progress.clone(),
            })
        });
        sleep(Duration::from_millis(500)).await;
        assert_eq!(start_page(&screen), 8);
    })
    .expect("runtime");
}

/// What the reader's task that follows does in the middle of which the chapter loads again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reloads {
    /// As it is given a position.
    AsItIsTold,
    /// As it says it has one, and the user turns a page of the new load.
    AsItHasSeen,
}

#[derive(Debug)]
struct Shared {
    when: Reloads,
    screen: OnceLock<Arc<Screen>>,
    follows: AtomicU32,
    /// The moves stored.
    saves: Mutex<Vec<u32>>,
}

impl Shared {
    fn screen(&self) -> &Screen {
        self.screen.get().expect("screen")
    }

    /// Loads the chapter again and waits for it; the task is not let go meanwhile. Asked from
    /// another thread, as a task spawned by this one would wait for this one.
    fn reload(&self) {
        let screen = Arc::clone(self.screen.get().expect("screen"));
        let reloaded = std::thread::spawn(move || {
            screen.retry();
            while !matches!(screen.state(), State::Loaded(_)) {
                std::thread::sleep(Duration::from_millis(5));
            }
        });
        reloaded.join().expect("loaded again");
    }

    /// The user turns to `page`, and the move is stored. From another thread, as in
    /// [`Shared::reload`].
    fn turn_to(&self, page: u32) {
        let screen = Arc::clone(self.screen.get().expect("screen"));
        let turned = std::thread::spawn(move || screen.page_visible(page));
        turned.join().expect("turned");
        while self.saves.lock().is_ok_and(|saves| saves.is_empty()) {
            std::thread::sleep(Duration::from_millis(5));
        }
        // And the task that saved it went idle.
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[derive(Debug)]
struct Reloading(Arc<Shared>, Arc<dyn ProgressLog>);

impl ProgressLog for Reloading {
    fn begin(&self) -> Arc<dyn ProgressWriter> {
        Arc::new(Counting(Arc::clone(&self.0), self.1.begin()))
    }

    fn kept(&self, chapter: &ChapterId) -> Option<ChapterProgress> {
        self.1.kept(chapter)
    }

    fn follow(&self, _: &ChapterId) -> Option<Box<dyn Following>> {
        let first = self.0.follows.fetch_add(1, Ordering::SeqCst) == 0;
        Some(Box::new(Once {
            shared: Arc::clone(&self.0),
            next: first.then_some(()),
        }))
    }
}

#[derive(Debug)]
struct Once {
    shared: Arc<Shared>,
    /// The position it still has to give.
    next: Option<()>,
}

#[derive(Debug)]
struct Nobody;

impl Attending for Nobody {
    fn left(&self) {}

    fn back(&self) {}
}

impl Following for Once {
    fn news(&mut self) -> News<'_> {
        Box::pin(async move {
            if self.next.take().is_none() {
                return pending().await;
            }
            // The screen has its state and its handle first.
            sleep(Duration::from_millis(200)).await;
            if self.shared.when == Reloads::AsItIsTold {
                self.shared.reload();
                return Some(row_at(6));
            }
            Some(row_at(0))
        })
    }

    fn seen(&mut self) -> Held {
        if self.shared.when == Reloads::AsItIsTold {
            return Held::Nothing;
        }
        self.shared.reload();
        self.shared.turn_to(3);
        Held::Move
    }

    fn attendance(&self) -> Box<dyn Attending> {
        Box::new(Nobody)
    }
}

#[derive(Debug)]
struct Counting(Arc<Shared>, Arc<dyn ProgressWriter>);

impl ProgressWriter for Counting {
    fn open(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        self.1.open(reached)
    }

    fn take_over(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        self.1.take_over(reached)
    }

    fn save(&self, reached: &Reached) -> Result<ReadState, ReportFailure> {
        let saves = self.0.saves.lock();
        saves
            .unwrap_or_else(PoisonError::into_inner)
            .push(reached.page);
        self.1.save(reached)
    }

    fn show_only(&self, reached: &Reached) -> Result<Opened, ReportFailure> {
        self.1.show_only(reached)
    }

    fn mark_read(&self, reached: &Reached) -> Result<(), ReportFailure> {
        self.1.mark_read(reached)
    }
}

async fn reloading(when: Reloads) -> Arc<Shared> {
    let shared = Arc::new(Shared {
        when,
        screen: OnceLock::new(),
        follows: AtomicU32::new(0),
        saves: Mutex::default(),
    });
    let screen = open(&progress(), |inner| {
        Arc::new(Reloading(Arc::clone(&shared), inner))
    });
    shared.screen.set(Arc::new(screen)).expect("once");
    sleep(Duration::from_secs(1)).await;
    assert_eq!(shared.follows.load(Ordering::SeqCst), 2, "loaded again");
    shared
}

#[test]
fn a_position_told_for_a_load_that_was_replaced_moves_nothing() {
    block_on(async {
        let shared = reloading(Reloads::AsItIsTold).await;
        assert_eq!(start_page(shared.screen()), 0);
        assert_eq!(shared.screen().current_page(), 0);
    })
    .expect("runtime");
}

#[test]
fn a_move_held_for_a_load_that_was_replaced_saves_nothing_in_the_new_one() {
    block_on(async {
        let shared = reloading(Reloads::AsItHasSeen).await;
        assert_eq!(*shared.saves.lock().expect("lock"), [3]);
    })
    .expect("runtime");
}
