//! What a run of the queue ended (#826, `DOWN-C10`): the counts of the notification it leaves, and
//! what a run is when it is stopped, handed over, held, cancelled or cut by a sign-out.

#![cfg(test)]

pub mod common;

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use gatuno_core::ChapterId;
use gatuno_downloads::{
    AlreadyRunning, Drain, Drained, Ended, Engine, Failure, Limits, Link, Manifests, PlanFailure,
    Planned, PortFuture, Request, Selection, Source, State, Unplanned, Work,
};
use tokio::sync::watch;
use tokio::task::JoinHandle;

use common::fakes::Switch;
use common::rig::{Before, Rig, Setup, on_runtime, quick, rig, until};
use common::{Users, chapter, closed_port, user};

/// What the server says of a chapter; a chapter with no answer keeps its run waiting.
#[derive(Debug, Clone, Copy)]
enum Answer {
    /// A chapter with no file, so it is done at once.
    Done,
    /// A chapter the server does not have, so it fails.
    Missing,
}

type Answers = HashMap<ChapterId, Answer>;

#[derive(Debug)]
struct Script(watch::Sender<Answers>);

impl Script {
    fn answer(&self, numbers: &[u32], answer: Answer) {
        let given = numbers.iter().map(|number| (chapter(*number), answer));
        self.0.send_modify(|answers| answers.extend(given));
    }

    async fn plan_of(&self, chapter: &ChapterId) -> Result<Vec<Source>, Unplanned> {
        let mut answers = self.0.subscribe();
        let known = |all: &Answers| all.contains_key(chapter);
        let answer = answers.wait_for(known).await.expect("a script")[chapter];
        match answer {
            Answer::Done => Ok(Vec::new()),
            Answer::Missing => Err(PlanFailure::NotFound.into()),
        }
    }
}

impl Script {
    async fn planned(&self, chapter: &ChapterId) -> Result<Planned, Unplanned> {
        self.plan_of(chapter).await.map(Into::into)
    }
}

impl Manifests for Script {
    fn plan<'port>(
        &'port self,
        chapter: &'port ChapterId,
        _: Duration,
    ) -> PortFuture<'port, Result<Planned, Unplanned>> {
        Box::pin(self.planned(chapter))
    }
}

/// A queue over a scripted server.
struct Case {
    rig: Rig,
    server: Arc<Script>,
    link: Arc<Switch>,
    users: Arc<Users>,
}

fn case() -> Case {
    over(quick(), None)
}

fn over(limits: Limits, before: Option<Before>) -> Case {
    let server = Arc::new(Script(watch::Sender::new(Answers::new())));
    let (link, users) = (Switch::new(Link::Reachable), Users::guest());
    let rig = rig(Setup {
        limits,
        before,
        manifests: Some(Arc::<Script>::clone(&server)),
        reach: Some(Arc::<Switch>::clone(&link)),
        users: Some(Arc::clone(&users)),
        ..Setup::on(&closed_port())
    });
    Case {
        rig,
        server,
        link,
        users,
    }
}

const fn ended(done: u32, failed: u32) -> Ended {
    Ended { done, failed }
}

const fn idle(done: u32, failed: u32) -> Drain {
    Drain {
        how: Drained::Idle,
        ended: ended(done, failed),
    }
}

async fn drained(engine: Arc<Engine>) -> Drain {
    engine.drain().await.expect("no other run is live")
}

const CANCELLED: Drain = Drain {
    how: Drained::Cancelled,
    ended: ended(0, 0),
};

impl Case {
    async fn drain(&self) -> Drain {
        drained(Arc::clone(&self.rig.engine)).await
    }

    fn drain_in_background(&self) -> JoinHandle<Drain> {
        tokio::spawn(drained(Arc::clone(&self.rig.engine)))
    }

    /// Queues the chapters and runs them to the end, done.
    async fn download(&self, numbers: &[u32]) -> Drain {
        self.server.answer(numbers, Answer::Done);
        self.rig.queue(numbers).await;
        self.drain().await
    }

    async fn ask(&self, asked: Request, number: u32) {
        let selection = Selection::Chapters(vec![chapter(number)]);
        let applied = self.rig.downloads.apply(asked, &selection).await;
        assert_eq!(applied.expect("applied").changed, 1);
    }

    async fn until_running(&self, number: u32) {
        let running = || matches!(self.rig.state(number), Some(State::Running(_)));
        until("the chapter runs", running).await;
    }

    async fn until_done(&self, number: u32) {
        until("the chapter is done", || self.rig.is(number, State::Done)).await;
    }

    /// Chapter 1 done and chapter 2 running, in a run that is live.
    async fn halfway(&self) -> JoinHandle<Drain> {
        self.server.answer(&[1], Answer::Done);
        self.rig.queue(&[1, 2]).await;
        let run = self.drain_in_background();
        self.until_done(1).await;
        self.until_running(2).await;
        run
    }
}

#[test]
fn a_run_counts_its_own_chapters_and_not_those_downloaded_before() {
    on_runtime(async {
        let case = case();
        assert_eq!(case.download(&[1, 2]).await, idle(2, 0));
        assert_eq!(case.download(&[3]).await, idle(1, 0));
        assert_eq!(case.rig.downloads.watch_queue().current().chapters.done, 3);
    });
}

#[test]
fn a_run_with_nothing_to_do_counts_none() {
    on_runtime(async {
        let case = case();
        assert_eq!(case.download(&[1]).await, idle(1, 0));
        assert_eq!(case.drain().await, idle(0, 0));
    });
}

#[test]
fn a_run_counts_the_chapters_that_failed_in_it_and_not_an_old_failure() {
    on_runtime(async {
        let case = case();
        case.server.answer(&[1, 2], Answer::Missing);
        case.rig.queue(&[1]).await;
        assert_eq!(case.drain().await, idle(0, 1));
        case.rig.queue(&[2]).await;
        assert_eq!(case.download(&[3]).await, idle(1, 1));
        assert_eq!(case.download(&[4]).await, idle(1, 0));
    });
}

#[test]
fn a_chapter_that_failed_and_was_tried_again_in_the_run_is_counted_once_with_its_last_end() {
    on_runtime(async {
        let case = case();
        case.server.answer(&[1], Answer::Missing);
        case.rig.queue(&[1, 2]).await;
        let run = case.drain_in_background();
        let failed = State::Failed(Failure::NotFound);
        until("the chapter failed", || case.rig.is(1, failed)).await;
        case.server.answer(&[1], Answer::Done);
        case.ask(Request::Retry, 1).await;
        case.until_done(1).await;
        case.server.answer(&[2], Answer::Done);
        assert_eq!(run.await.expect("joined"), idle(2, 0));
    });
}

#[test]
fn a_cancel_before_any_chapter_ended_counts_none_on_a_device_with_downloads() {
    on_runtime(async {
        let case = case();
        assert_eq!(case.download(&[1, 2]).await, idle(2, 0));
        case.rig.queue(&[3]).await;
        let run = case.drain_in_background();
        case.until_running(3).await;
        case.rig.downloads.pause_active().await.expect("paused");
        assert_eq!(run.await.expect("joined"), idle(0, 0));
        assert!(case.rig.is(3, State::Paused));
    });
}

#[test]
fn a_cancel_after_a_chapter_ended_counts_that_one() {
    on_runtime(async {
        let case = case();
        let run = case.halfway().await;
        case.rig.downloads.pause_active().await.expect("paused");
        assert_eq!(run.await.expect("joined"), idle(1, 0));
        // What was paused is counted by the run that ends it.
        case.server.answer(&[2], Answer::Done);
        case.ask(Request::Resume, 2).await;
        assert_eq!(case.drain().await, idle(1, 0));
    });
}

#[test]
fn a_chapter_added_during_the_run_is_counted_with_it() {
    on_runtime(async {
        let case = case();
        let run = case.halfway().await;
        case.rig.queue(&[3]).await;
        case.server.answer(&[2, 3], Answer::Done);
        assert_eq!(run.await.expect("joined"), idle(3, 0));
    });
}

#[test]
fn a_stopped_run_tells_nothing_and_the_one_that_takes_over_counts_for_both() {
    on_runtime(async {
        let case = case();
        let service = case.halfway().await;
        // The Worker finds the service live: it is told so, and the counts are not touched.
        assert_eq!(case.rig.engine.drain().await, Err(AlreadyRunning));
        case.rig.engine.cancel(&case.rig.engine.scope());
        assert_eq!(service.await.expect("joined"), CANCELLED);
        case.server.answer(&[2, 3], Answer::Done);
        case.rig.queue(&[3]).await;
        assert_eq!(case.drain().await, idle(3, 0));
    });
}

#[test]
fn a_cancel_between_a_stop_and_the_next_run_leaves_what_the_first_one_ended() {
    on_runtime(async {
        let case = case();
        let service = case.halfway().await;
        case.rig.engine.cancel(&case.rig.engine.scope());
        assert_eq!(service.await.expect("joined"), CANCELLED);
        case.rig.downloads.pause_active().await.expect("paused");
        assert_eq!(case.drain().await, idle(1, 0));
    });
}

#[test]
fn deleting_chapters_during_the_run_takes_nothing_from_its_counts() {
    on_runtime(async {
        let case = case();
        assert_eq!(case.download(&[4, 5]).await, idle(2, 0));
        let run = case.halfway().await;
        // One of this run and two of before.
        case.ask(Request::Delete, 1).await;
        case.ask(Request::Delete, 4).await;
        case.ask(Request::Delete, 5).await;
        case.server.answer(&[2], Answer::Done);
        assert_eq!(run.await.expect("joined"), idle(2, 0));
    });
}

/// Chapter 1 is done, and chapter 2 is held by the connection: the run that did it is over.
async fn held() -> Case {
    let one_at_a_time = Limits {
        running: 1,
        ..quick()
    };
    let case = over(one_at_a_time, None);
    case.rig.queue(&[1, 2]).await;
    let run = case.drain_in_background();
    case.until_running(1).await;
    case.link.set(Link::Unreachable);
    let work = case.rig.downloads.clone();
    until("the other is held", || {
        !case.rig.is(2, State::QUEUED) && work.watch_work().current() == Work::Pending
    })
    .await;
    case.server.answer(&[1, 2], Answer::Done);
    assert_eq!(run.await.expect("joined"), idle(0, 0));
    assert!(case.rig.is(1, State::Done));
    assert_eq!(work.watch_work().current(), Work::HeldByConnection);
    case
}

#[test]
fn a_held_queue_has_not_ended_and_the_run_that_ends_it_counts_every_chapter() {
    on_runtime(async {
        let case = held().await;
        case.link.set(Link::Reachable);
        assert_eq!(case.drain().await, idle(2, 0));
    });
}

#[test]
fn a_chapter_queued_after_the_held_ones_were_paused_with_no_run_live_is_of_another_run() {
    on_runtime(async {
        let case = held().await;
        case.ask(Request::Pause, 2).await;
        case.link.set(Link::Reachable);
        assert_eq!(case.download(&[3, 4]).await, idle(2, 0));
    });
}

#[test]
fn a_sign_out_during_the_run_tells_nothing_and_the_next_user_counts_from_none() {
    on_runtime(async {
        let case = case();
        case.users.sign_in(&user('1'));
        let run = case.halfway().await;
        case.users.sign_out();
        assert_eq!(run.await.expect("joined"), CANCELLED);
        case.users.sign_in(&user('2'));
        assert_eq!(case.download(&[3]).await, idle(1, 0));
        // The first user is back, in another session: what is left of the queue is a new run.
        case.users.sign_in(&user('1'));
        case.server.answer(&[2], Answer::Done);
        assert_eq!(case.drain().await, idle(1, 0));
    });
}

#[test]
fn counts_kept_for_the_next_run_are_dropped_when_the_session_changes_in_between() {
    on_runtime(async {
        let case = case();
        case.users.sign_in(&user('1'));
        let run = case.halfway().await;
        case.rig.engine.cancel(&case.rig.engine.scope());
        assert_eq!(run.await.expect("joined"), CANCELLED);
        case.users.sign_in(&user('2'));
        assert_eq!(case.drain().await, idle(0, 0));
    });
}

#[test]
fn a_process_that_starts_again_counts_what_ends_from_then_on() {
    on_runtime(async {
        let first = case();
        let run = first.halfway().await;
        run.abort();
        assert!(run.await.is_err());
        let before = Before {
            database: first.rig.database,
            library: first.rig.library,
            directory: first.rig.directory,
        };
        let again = over(quick(), Some(before));
        again.server.answer(&[2], Answer::Done);
        assert_eq!(again.drain().await, idle(1, 0));
    });
}
