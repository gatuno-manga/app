//! What a run does for the readers of a chapter: it stores and tells them in one step, sends
//! nothing of a chapter whose reader has something to see, and sends a conflict again only for a
//! reader that reads from the server's position.

#![cfg(test)]
#![expect(clippy::excessive_nesting, reason = "a scenario reads top to bottom")]

pub mod common;

use std::collections::HashMap;
use std::future::pending;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::Duration;

use common::{ADA, book, chapter, image, scope_at, user};
use gatuno_content::Content;
use gatuno_core::{BookId, ChapterId};
use gatuno_progress::{
    Answered, Applied, BatchAnswer, BookPosition, ChapterProgress, ChapterRef, Completion,
    HistoryPage, HistoryQuery, HistoryStore, MarkOutcome, Outcome, PositionStore, Prepared,
    Progress, ProgressError, ProgressStore, PullAnswer, PulledRow, PushAnswer, ReadMark, RowState,
    Save, Scope, ScopeSource, Stamp, StoredProgress, SyncFuture, SyncServer, SyncState, UserKey,
    WriteError, Zone,
};
use gatuno_store::Migrations;
use gatuno_testkit::{block_on, in_memory_store};

fn scope() -> Scope {
    scope_at(0, &user(ADA))
}

#[derive(Debug)]
struct Fixed;

impl ScopeSource for Fixed {
    fn current(&self) -> Scope {
        scope()
    }
}

/// The row of chapter 1 as the server has it after write `write`.
fn server_row(page: u32, write: u32) -> PulledRow {
    PulledRow {
        book: book(1),
        chapter: chapter(1),
        page,
        total_pages: Some(1000),
        completion: Completion::Reading,
        state: RowState::Live,
        stamp: Stamp::parse(&format!("2026-02-03T04:05:{write:02}.000Z")).expect("stamp"),
    }
}

/// A server that pulls `rows`, and answers a push with a conflict against page 8 after a pull of
/// that row was stored meanwhile.
#[derive(Debug)]
struct Server {
    progress: Option<Progress>,
    rows: Vec<PulledRow>,
    pushed: Mutex<Vec<u32>>,
}

impl Server {
    fn with(rows: Vec<PulledRow>) -> Self {
        Self {
            progress: None,
            rows,
            pushed: Mutex::default(),
        }
    }

    fn pushed(&self) -> Vec<u32> {
        self.pushed.lock().expect("lock").clone()
    }
}

impl SyncServer for Server {
    fn pull<'c>(&'c self, _: &'c Scope, _: Option<&'c str>) -> SyncFuture<'c, PullAnswer> {
        Box::pin(async {
            Ok(PullAnswer {
                rows: self.rows.clone(),
                cursor: None,
            })
        })
    }

    fn push<'c>(
        &'c self,
        _: &'c Scope,
        (_, rows): (Option<&'c str>, &'c [ChapterProgress]),
    ) -> SyncFuture<'c, PushAnswer> {
        Box::pin(async move {
            self.pushed
                .lock()
                .expect("lock")
                .extend(rows.iter().map(|row| row.page));
            if let Some(progress) = &self.progress {
                let meanwhile = Self::with(vec![server_row(8, 2)]);
                progress.begin().pull(&meanwhile).await?;
            }
            Ok(PushAnswer {
                outcomes: rows
                    .iter()
                    .map(|_| Outcome::Conflict(server_row(8, 2)))
                    .collect(),
                pulled: PullAnswer {
                    rows: Vec::new(),
                    cursor: None,
                },
            })
        })
    }

    fn mark_batch<'c>(&'c self, _: &'c Scope, _: &'c [ChapterId]) -> SyncFuture<'c, BatchAnswer> {
        Box::pin(pending())
    }

    fn mark_one<'c>(&'c self, _: &'c Scope, _: &'c ChapterId) -> SyncFuture<'c, MarkOutcome> {
        Box::pin(pending())
    }
}

fn stored() -> StoredProgress {
    let sets = [Content::set(), Progress::set()];
    let database = Arc::new(in_memory_store(&sets).expect("store"));
    StoredProgress::new(database, Arc::new(Fixed))
}

fn progress() -> Progress {
    Progress::new(Arc::new(stored()), Arc::new(Fixed))
}

fn row(progress: &Progress) -> ChapterProgress {
    let found = progress.progress(scope().user(), &chapter(1));
    found.expect("store").expect("row")
}

#[test]
fn a_row_of_a_chapter_whose_reader_has_something_to_see_is_not_sent() {
    block_on(async {
        let progress = progress();
        let _opening = progress.follow(&scope(), &chapter(1));
        progress.save(&scope(), &image((1, 1000, 2))).expect("save");
        let server = Server::with(vec![server_row(8, 2)]);
        progress.begin().pull(&server).await.expect("pull");
        assert_eq!(
            (row(&progress).page, row(&progress).sync),
            (2, SyncState::Unsynced)
        );
        progress.begin().sync(&server).await.expect("run");
        assert_eq!(server.pushed(), [0_u32; 0]);
    })
    .expect("runtime");
}

#[test]
fn a_conflict_is_not_sent_again_for_a_reader_that_was_told_something_meanwhile() {
    block_on(async {
        let progress = progress();
        let mut opening = progress.follow(&scope(), &chapter(1));
        let first = Server::with(vec![server_row(3, 1)]);
        progress.begin().pull(&first).await.expect("pull");
        opening.news().await.expect("told");
        opening.seen();
        progress.save(&scope(), &image((1, 1000, 5))).expect("save");
        let server = Server {
            progress: Some(progress.clone()),
            ..Server::with(Vec::new())
        };
        progress.begin().sync(&server).await.expect("run");
        assert_eq!(server.pushed(), [5]);
        assert_eq!(
            (row(&progress).page, row(&progress).sync),
            (8, SyncState::Synced)
        );
    })
    .expect("runtime");
}

#[test]
fn a_reader_that_was_left_holds_no_move_of_another_one() {
    block_on(async {
        let progress = progress();
        let left = progress.follow(&scope(), &chapter(1));
        let mut open = progress.follow(&scope(), &chapter(1));
        left.attendance().left();
        let server = Server::with(vec![server_row(3, 1)]);
        progress.begin().pull(&server).await.expect("pull");
        // The one on the screen has seen it; the one that was left has not.
        open.news().await.expect("told");
        open.seen();
        progress.save(&scope(), &image((1, 1000, 5))).expect("save");
        assert_eq!(row(&progress).page, 5);
    })
    .expect("runtime");
}

/// A server that takes every row.
#[derive(Debug)]
struct Accepts;

impl SyncServer for Accepts {
    fn pull<'c>(&'c self, _: &'c Scope, _: Option<&'c str>) -> SyncFuture<'c, PullAnswer> {
        Box::pin(pending())
    }

    fn push<'c>(
        &'c self,
        _: &'c Scope,
        (_, rows): (Option<&'c str>, &'c [ChapterProgress]),
    ) -> SyncFuture<'c, PushAnswer> {
        let outcomes = rows
            .iter()
            .map(|each| Outcome::Accepted(server_row(each.page, 1)))
            .collect();
        let pulled = PullAnswer {
            rows: Vec::new(),
            cursor: None,
        };
        Box::pin(std::future::ready(Ok(PushAnswer { outcomes, pulled })))
    }

    fn mark_batch<'c>(&'c self, _: &'c Scope, _: &'c [ChapterId]) -> SyncFuture<'c, BatchAnswer> {
        Box::pin(pending())
    }

    fn mark_one<'c>(&'c self, _: &'c Scope, _: &'c ChapterId) -> SyncFuture<'c, MarkOutcome> {
        Box::pin(pending())
    }
}

fn read_at(progress: &Progress) -> i64 {
    let query = HistoryQuery {
        before: None,
        wanted: 10,
        zone: Zone::Offset { minutes: 0 },
    };
    let found = progress.history(scope().user(), query).expect("store");
    found.entries.first().expect("entry").read_at_millis
}

#[test]
fn a_push_the_server_accepts_leaves_the_time_the_row_was_read() {
    block_on(async {
        let progress = progress();
        progress.save(&scope(), &image((1, 1000, 2))).expect("save");
        let before = read_at(&progress);
        std::thread::sleep(Duration::from_millis(20));
        progress.begin().sync(&Accepts).await.expect("run");
        assert_eq!(row(&progress).sync, SyncState::Synced);
        assert_eq!(read_at(&progress), before);
    })
    .expect("runtime");
}

/// The store, whose first save takes long: a run gets all the time it wants between the look
/// for a reader with something to see and the write.
#[derive(Debug)]
struct Slow {
    inner: StoredProgress,
    armed: AtomicBool,
    entered: Mutex<mpsc::Sender<()>>,
}

impl PositionStore for Slow {
    fn positions(
        &self,
        user: &UserKey,
        books: &[BookId],
    ) -> Result<HashMap<BookId, BookPosition>, ProgressError> {
        self.inner.positions(user, books)
    }
}

impl HistoryStore for Slow {
    fn history(&self, user: &UserKey, query: HistoryQuery) -> Result<HistoryPage, ProgressError> {
        self.inner.history(user, query)
    }
}

impl ProgressStore for Slow {
    fn save(&self, scope: &Scope, save: &Save) -> Result<ChapterProgress, WriteError> {
        if self.armed.swap(false, Ordering::SeqCst) {
            let entered = self.entered.lock();
            entered
                .unwrap_or_else(PoisonError::into_inner)
                .send(())
                .ok();
            std::thread::sleep(Duration::from_millis(500));
        }
        self.inner.save(scope, save)
    }

    fn open(&self, scope: &Scope, save: &Save) -> Result<Option<ChapterProgress>, WriteError> {
        self.inner.open(scope, save)
    }

    fn take_over(&self, scope: &Scope, save: &Save) -> Result<Option<ChapterProgress>, WriteError> {
        self.inner.take_over(scope, save)
    }

    fn cursor(&self, user: &UserKey) -> Result<Option<String>, ProgressError> {
        self.inner.cursor(user)
    }

    fn prepare(&self, scope: &Scope, chapters: &[ChapterId]) -> Result<Prepared, WriteError> {
        self.inner.prepare(scope, chapters)
    }

    fn forget_unsent(&self, scope: &Scope, prepared: &Prepared) -> Result<(), WriteError> {
        self.inner.forget_unsent(scope, prepared)
    }

    fn store_answer(&self, scope: &Scope, answer: &Answered) -> Result<Applied, WriteError> {
        self.inner.store_answer(scope, answer)
    }

    fn marks_to_send(&self, user: &UserKey) -> Result<Vec<ReadMark>, ProgressError> {
        self.inner.marks_to_send(user)
    }

    fn store_marks(
        &self,
        scope: &Scope,
        outcomes: &[(ReadMark, MarkOutcome)],
    ) -> Result<bool, WriteError> {
        self.inner.store_marks(scope, outcomes)
    }

    fn progress(
        &self,
        user: &UserKey,
        chapter: &ChapterId,
    ) -> Result<Option<ChapterProgress>, ProgressError> {
        self.inner.progress(user, chapter)
    }

    fn book_progress(
        &self,
        user: &UserKey,
        book: &BookId,
    ) -> Result<Vec<ChapterProgress>, ProgressError> {
        self.inner.book_progress(user, book)
    }

    fn recent_books(&self, user: &UserKey, limit: usize) -> Result<Vec<BookId>, ProgressError> {
        self.inner.recent_books(user, limit)
    }

    fn mark_read(&self, scope: &Scope, chapter: &ChapterRef) -> Result<ReadMark, WriteError> {
        self.inner.mark_read(scope, chapter)
    }

    fn read_mark(
        &self,
        user: &UserKey,
        chapter: &ChapterId,
    ) -> Result<Option<ReadMark>, ProgressError> {
        self.inner.read_mark(user, chapter)
    }

    fn read_marks(&self, user: &UserKey, book: &BookId) -> Result<Vec<ReadMark>, ProgressError> {
        self.inner.read_marks(user, book)
    }

    fn drop_sent_marks(&self, scope: &Scope, marks: &[ReadMark]) -> Result<usize, WriteError> {
        self.inner.drop_sent_marks(scope, marks)
    }

    fn unsynced_progress(&self, user: &UserKey) -> Result<Vec<ChapterProgress>, ProgressError> {
        self.inner.unsynced_progress(user)
    }

    fn unsynced_read_marks(&self, user: &UserKey) -> Result<Vec<ReadMark>, ProgressError> {
        self.inner.unsynced_read_marks(user)
    }
}

#[test]
fn a_run_cannot_store_and_tell_between_the_look_for_news_and_the_write_of_a_move() {
    let (entered, wait) = mpsc::channel();
    let store = Slow {
        inner: stored(),
        armed: AtomicBool::new(true),
        entered: Mutex::new(entered),
    };
    let progress = Progress::new(Arc::new(store), Arc::new(Fixed));
    let _opening = progress.follow(&scope(), &chapter(1));
    let writer = progress.clone();
    let moving = std::thread::spawn(move || {
        writer.save(&scope(), &image((1, 1000, 2))).expect("save");
    });
    wait.recv_timeout(Duration::from_secs(5)).expect("saving");
    let server = Server::with(vec![server_row(8, 2)]);
    block_on(progress.begin().pull(&server))
        .expect("runtime")
        .expect("pull");
    moving.join().expect("saved");
    // Either order is right; the wrong one is the move written on the base of the server's row.
    let row = row(&progress);
    assert!(
        row.page != 2 || row.server_stamp.is_none(),
        "the move went over the server's row before the reader saw it: {row:?}"
    );
}
