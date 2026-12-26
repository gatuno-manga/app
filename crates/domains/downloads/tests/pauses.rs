//! A chapter whose files are on a host that cannot be reached while the server answers (#864): it
//! goes on after a pause that grows, and no pause delays a chapter that waited for the server.

#![cfg(test)]

pub mod common;

use std::future::Future;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gatuno_core::ChapterId;
use gatuno_device::NetworkKind;
use gatuno_downloads::{
    Asked, Body, ByteCount, Coding, Drained, FetchFailure, Head, Incoming, Limits, Link, Manifests,
    Network, PlanFailure, PortFuture, Portion, Queued, Request, Selection, Source, Span, State,
    Validator, Waiting, Watch, Work,
};
use gatuno_preferences::{BookType, DownloadNetwork};
use gatuno_testkit::HttpMock;
use tokio::time::Instant;

use common::fakes::Switch;
use common::rig::{Rig, Setup, images, mount, on_runtime, rig};
use common::{AKIRA, Users, book, chapter, closed_port, name, user};

const HELD: State = State::Queued(Queued::Waiting(Waiting::Connection));
const FIRST: Duration = Duration::from_secs(30);

/// The host of the images, which is not the server.
#[derive(Debug, Default)]
struct Host {
    answers: AtomicBool,
    asked: AtomicU32,
    /// The server that goes away with the next request.
    falls: Mutex<Option<Arc<Switch>>>,
}

impl Host {
    fn asked(&self) -> u32 {
        self.asked.load(Ordering::SeqCst)
    }

    fn answer(&self) -> Result<Incoming, FetchFailure> {
        self.asked.fetch_add(1, Ordering::SeqCst);
        let falls = self.falls.lock().ok().and_then(|mut held| held.take());
        falls
            .map(|link| link.set(Link::Unreachable))
            .unwrap_or_default();
        let file = Incoming {
            head: Head {
                declared: None,
                portion: Portion::Whole,
                validator: None,
                coding: Coding::Identity,
                media: None,
            },
            body: Box::new(Bytes(Some(vec![7]))),
        };
        let answers = self.answers.load(Ordering::SeqCst);
        answers.then_some(file).ok_or(FetchFailure::Offline)
    }
}

impl Network for Host {
    fn open<'port>(
        &'port self,
        _asked: Asked<'port>,
        _receive: Duration,
    ) -> PortFuture<'port, Result<Incoming, FetchFailure>> {
        Box::pin(std::future::ready(self.answer()))
    }
}

#[derive(Debug)]
struct Bytes(Option<Vec<u8>>);

impl Body for Bytes {
    fn next(&mut self) -> PortFuture<'_, Result<Option<Vec<u8>>, FetchFailure>> {
        Box::pin(std::future::ready(Ok(self.0.take())))
    }
}

/// Every chapter has one image, on the other host.
#[derive(Debug)]
struct OneImage;

impl Manifests for OneImage {
    fn plan<'port>(
        &'port self,
        _chapter: &'port ChapterId,
        _receive: Duration,
    ) -> PortFuture<'port, Result<Vec<Source>, PlanFailure>> {
        let image = Source {
            name: name("pages/0001.webp"),
            url: "https://images.example/1.webp".to_owned(),
            size: None,
        };
        Box::pin(std::future::ready(Ok(vec![image])))
    }
}

struct Parts {
    host: Arc<Host>,
    server: Arc<Switch>,
    rig: Rig,
}

fn parts_for(users: Option<Arc<Users>>) -> Parts {
    let host = Arc::<Host>::default();
    let parts = parts_over(users, host.clone());
    Parts { host, ..parts }
}

fn parts_over(users: Option<Arc<Users>>, network: Arc<dyn Network>) -> Parts {
    let (host, server) = (Arc::<Host>::default(), Switch::new(Link::Reachable));
    let mut setup = Setup::on(&closed_port());
    setup.limits.host_pause_first = FIRST;
    setup.manifests = Some(Arc::new(OneImage));
    setup.network = Some(network);
    setup.reach = Some(server.clone());
    setup.users = users;
    let rig = rig(setup);
    Parts { host, server, rig }
}

fn parts() -> Parts {
    parts_for(None)
}

/// Runs `body` on a clock that jumps to the next timer when nothing else is left to do.
fn on_paused_time<T>(body: impl Future<Output = T>) -> T {
    let mut builder = tokio::runtime::Builder::new_current_thread();
    let runtime = builder.enable_all().start_paused(true).build();
    runtime.expect("runtime").block_on(body)
}

/// One run of the queue, as the shell starts it, that ends with chapter 1 held.
async fn run_and_hold(rig: &Rig) {
    assert_eq!(rig.drain().await, Ok(Drained::Idle));
    assert_eq!(rig.state(1), Some(HELD));
}

/// How long it takes until the queue asks for a run.
async fn until_asked(work: &mut Watch<Work>) -> Duration {
    let from = Instant::now();
    while work.current() != Work::Pending {
        work.changed().await.expect("the queue");
    }
    from.elapsed()
}

/// Whether `took` is `pause`, give or take what the run itself takes.
fn is_about(took: Duration, pause: Duration) -> bool {
    took.abs_diff(pause) < Duration::from_secs(1)
}

/// One run after the other, each followed by a pause of so many seconds.
async fn paused_for(rig: &Rig, seconds: &[u64]) {
    let mut work = rig.downloads.watch_work();
    for pause in seconds {
        run_and_hold(rig).await;
        let took = until_asked(&mut work).await;
        assert!(is_about(took, Duration::from_secs(*pause)), "{took:?}");
    }
}

#[test]
fn a_host_that_stays_away_is_asked_after_a_pause_that_doubles() {
    on_paused_time(async {
        let Parts { host, rig, .. } = parts();
        let _following = rig.engine.follow();
        rig.queue(&[1]).await;
        paused_for(&rig, &[30, 60, 120]).await;
        assert_eq!(host.asked(), 3, "one try in each run");
        host.answers.store(true, Ordering::SeqCst);
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert!(rig.is(1, State::Done));
    });
}

/// A host that brings a part of a large file and is away for the next try, each time.
#[derive(Debug, Default)]
struct Slow {
    asked: AtomicU32,
}

#[derive(Debug)]
struct Part(Option<Vec<u8>>);

impl Body for Part {
    fn next(&mut self) -> PortFuture<'_, Result<Option<Vec<u8>>, FetchFailure>> {
        let next = self.0.take().map(Some).ok_or(FetchFailure::TimedOut);
        Box::pin(std::future::ready(next))
    }
}

const TOTAL: u64 = 2_000_000;

impl Slow {
    fn answer(&self, saved: u64) -> Result<Incoming, FetchFailure> {
        let turn = self.asked.fetch_add(1, Ordering::SeqCst);
        let span = Span {
            first: saved,
            last: TOTAL - 1,
            total: TOTAL,
        };
        let head = Head {
            declared: Some(ByteCount::new(TOTAL.saturating_sub(saved))),
            portion: match saved {
                0 => Portion::Whole,
                _ => Portion::Span(span),
            },
            validator: Some(Validator::Tag("\"one\"".to_owned())),
            coding: Coding::Identity,
            media: None,
        };
        let body = Box::new(Part(Some(vec![7; 1000])));
        let answers = turn.is_multiple_of(2);
        answers
            .then_some(Incoming { head, body })
            .ok_or(FetchFailure::Offline)
    }
}

impl Network for Slow {
    fn open<'port>(
        &'port self,
        asked: Asked<'port>,
        _receive: Duration,
    ) -> PortFuture<'port, Result<Incoming, FetchFailure>> {
        let saved = asked.saved.map_or(0, |saved| saved.length.get());
        Box::pin(std::future::ready(self.answer(saved)))
    }
}

#[test]
fn a_slow_host_that_brings_a_part_each_time_never_waits_longer() {
    on_paused_time(async {
        let slow = Arc::<Slow>::default();
        let Parts { rig, .. } = parts_over(None, slow.clone());
        let _following = rig.engine.follow();
        rig.queue(&[1]).await;
        paused_for(&rig, &[30, 30, 30]).await;
        assert_eq!(slow.asked.load(Ordering::SeqCst), 6);
    });
}

#[test]
fn the_pause_stops_growing_at_its_limit() {
    let limits = Limits::default();
    assert_eq!(limits.host_pause(0), FIRST);
    assert_eq!(limits.host_pause(6), Duration::from_mins(32));
    assert_eq!(limits.host_pause(7), Duration::from_hours(1));
    assert_eq!(limits.host_pause(u32::MAX), Duration::from_hours(1));
}

/// What a foreground service or a Worker would be kept up for: a run over a chapter in its pause
/// ends at once and asks nobody.
#[test]
fn a_run_during_the_pause_ends_at_once_and_asks_nobody() {
    on_paused_time(async {
        let Parts { host, rig, .. } = parts();
        let _following = rig.engine.follow();
        rig.queue(&[1]).await;
        run_and_hold(&rig).await;
        let from = Instant::now();
        run_and_hold(&rig).await;
        assert!(from.elapsed() < Duration::from_secs(1));
        assert_eq!(host.asked(), 1);
        assert_eq!(rig.downloads.watch_work().current(), Work::HeldByConnection);
    });
}

#[test]
fn a_server_that_comes_back_ends_the_pause_and_a_host_still_away_does_not_loop() {
    on_paused_time(async {
        let Parts { host, server, rig } = parts();
        let _following = rig.engine.follow();
        rig.queue(&[1]).await;
        run_and_hold(&rig).await;
        // The network went, and the image was asked for before the server was found away too.
        server.set(Link::Unreachable);
        tokio::time::sleep(Duration::from_secs(1)).await;
        server.set(Link::Reachable);
        let mut work = rig.downloads.watch_work();
        let took = until_asked(&mut work).await;
        assert!(is_about(took, Duration::ZERO), "{took:?}");
        run_and_hold(&rig).await;
        assert_eq!(host.asked(), 2);
        let took = until_asked(&mut work).await;
        assert!(is_about(took, Duration::from_mins(1)), "{took:?}");
    });
}

#[test]
fn a_chapter_that_failed_as_the_server_went_has_no_pause_and_does_not_count_one() {
    on_paused_time(async {
        let Parts { host, server, rig } = parts();
        let _following = rig.engine.follow();
        *host.falls.lock().expect("lock") = Some(server.clone());
        rig.queue(&[1]).await;
        run_and_hold(&rig).await;
        assert_eq!(host.asked(), 1);
        tokio::time::sleep(Duration::from_secs(1)).await;
        server.set(Link::Reachable);
        let mut work = rig.downloads.watch_work();
        let took = until_asked(&mut work).await;
        assert!(is_about(took, Duration::ZERO), "{took:?}");
        run_and_hold(&rig).await;
        let took = until_asked(&mut work).await;
        assert!(is_about(took, FIRST), "{took:?}");
    });
}

#[test]
fn a_chapter_the_user_resumes_starts_in_the_middle_of_its_pause() {
    on_paused_time(async {
        let Parts { host, rig, .. } = parts();
        let _following = rig.engine.follow();
        rig.queue(&[1]).await;
        run_and_hold(&rig).await;
        host.answers.store(true, Ordering::SeqCst);
        let one = Selection::Chapters(vec![chapter(1)]);
        let paused = rig.downloads.apply(Request::Pause, &one).await;
        paused.expect("paused");
        let resumed = rig.downloads.apply(Request::Resume, &one).await;
        resumed.expect("resumed");
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert!(rig.is(1, State::Done));
    });
}

#[test]
fn a_chapter_deleted_in_its_pause_and_downloaded_again_starts_with_the_first_pause() {
    on_paused_time(async {
        let Parts { rig, .. } = parts();
        let _following = rig.engine.follow();
        rig.queue(&[1]).await;
        paused_for(&rig, &[30, 60]).await;
        run_and_hold(&rig).await;
        let one = Selection::Chapters(vec![chapter(1)]);
        let deleted = rig.downloads.apply(Request::Delete, &one).await;
        deleted.expect("deleted");
        rig.queue(&[1]).await;
        paused_for(&rig, &[30]).await;
    });
}

#[test]
fn a_pause_that_passes_while_its_user_is_away_lets_go_when_the_user_is_back() {
    on_paused_time(async {
        let users = Users::guest();
        let Parts { host, rig, .. } = parts_for(Some(Arc::clone(&users)));
        let _following = rig.engine.follow();
        users.sign_in(&user('1'));
        rig.queue(&[1]).await;
        run_and_hold(&rig).await;
        users.sign_out();
        // The guest has the same chapter, which is not paused for the other user.
        rig.queue(&[1]).await;
        assert_eq!(rig.state(1), Some(State::QUEUED));
        let one = Selection::Chapters(vec![chapter(1)]);
        let deleted = rig.downloads.apply(Request::Delete, &one).await;
        assert_eq!(deleted.map(|done| done.changed), Ok(1));
        tokio::time::sleep(Duration::from_mins(5)).await;
        assert_eq!(rig.downloads.watch_work().current(), Work::Idle);
        users.sign_in(&user('1'));
        let took = until_asked(&mut rig.downloads.watch_work()).await;
        assert!(is_about(took, Duration::ZERO), "{took:?}");
        assert_eq!(host.asked(), 1);
    });
}

#[test]
fn a_pause_that_passes_on_mobile_data_leaves_the_chapter_to_its_rule() {
    on_paused_time(async {
        let Parts { host, rig, .. } = parts();
        let _following = rig.engine.follow();
        rig.queue(&[1]).await;
        run_and_hold(&rig).await;
        let rule = rig
            .settings
            .set_download_rule(BookType::Other, DownloadNetwork::WifiOnly);
        rule.expect("rule");
        rig.device.set_network(NetworkKind::Metered);
        tokio::time::sleep(Duration::from_mins(1)).await;
        let work = rig.downloads.watch_work().current();
        assert_eq!((work, host.asked()), (Work::HeldByNetwork, 1));
    });
}

/// The real client: the refusal of the other host says nothing of the server, which answered.
#[test]
fn a_refused_image_host_is_asked_once_and_the_server_still_answers() {
    on_runtime(async {
        let api = HttpMock::start().await;
        let page = format!("{}/1.webp", closed_port());
        mount(&api, 1, &images(1, &book(AKIRA), &[(page, None)])).await;
        let rig = rig(Setup::on(&api.uri()));
        let _following = rig.engine.follow();
        rig.queue(&[1]).await;
        run_and_hold(&rig).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        run_and_hold(&rig).await;
        let asked = api.server().received_requests().await.unwrap_or_default();
        let target = format!("/chapters/{}", chapter(1).as_str());
        let manifests = asked.iter().filter(|each| each.url.path() == target);
        assert_eq!(manifests.count(), 1);
    });
}
