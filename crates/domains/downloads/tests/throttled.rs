//! "Too many requests" (`DOWN-C22`, #945): the whole transfer holds for the wait the server names, no
//! try is spent and no chapter fails for it. The server is scripted behind the real client, so what is
//! counted is what goes out, on a paused clock.

#![cfg(test)]

pub mod common;

use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::ChapterId;
use gatuno_device::NetworkKind;
use gatuno_downloads::{
    AlreadyRunning, Asked, Body, Coding, Drained, FetchFailure, Following, Head, Incoming, Limits,
    Link, Manifests, Network, Planned, PortFuture, Portion, Queued, Request, Selection, Source,
    State, Unplanned, Waiting, Work,
};
use gatuno_http::{SentRequest, TransportFailure, WireResponse, endpoint};
use gatuno_preferences::{BookType, DownloadNetwork};
use http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};

use common::fakes::Switch;
use common::rig::{Before, LATENCY, Rig, Scripted, Setup, images, on_paused_time, quick, rig};
use common::{AKIRA, Users, book, chapter, name, user};

const SERVER: &str = "https://gatuno.example";
/// A moment in which everything that can happen without a wait has happened.
const MOMENT: Duration = Duration::from_millis(500);

/// What the server answers to a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Say {
    /// What was asked for.
    Serve,
    /// A 429 that names so many seconds.
    Wait(u64),
    /// A 429 that names no wait.
    TooMany,
    /// An error status.
    Status(u16),
    /// Nothing: the connection is cut.
    Cut,
}

/// A request the server got: its path, when, since the start, and the answer.
#[derive(Debug, Clone)]
struct Seen {
    path: String,
    time: Duration,
    said: Say,
}

type Rule = Box<dyn Fn(&[Seen], &str, Duration) -> Say + Send + Sync>;

/// An api with text chapters, or chapters of `pages` images, which decides on each request by what it
/// got before.
struct Api {
    start: Instant,
    pages: u32,
    seen: Mutex<Vec<Seen>>,
    rule: Mutex<Rule>,
}

impl fmt::Debug for Api {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Api").finish_non_exhaustive()
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn route(number: u32) -> String {
    format!("/chapters/{}", chapter(number).as_str())
}

fn page(number: u32, index: u32) -> String {
    format!("/s3/{number}-{index}.webp")
}

fn wire(status: u16, named: Option<u64>, body: Vec<u8>) -> WireResponse {
    let name = HeaderName::from_static("retry-after-medium");
    let headers = named.map(|seconds| (name, HeaderValue::from(seconds)));
    WireResponse {
        status: StatusCode::from_u16(status).expect("status"),
        headers: headers.into_iter().collect::<HeaderMap>(),
        body: Bytes::from(body),
    }
}

impl Api {
    fn new(
        pages: u32,
        rule: impl Fn(&[Seen], &str, Duration) -> Say + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            start: Instant::now(),
            pages,
            seen: Mutex::default(),
            rule: Mutex::new(Box::new(rule)),
        })
    }

    fn turn_to(&self, rule: impl Fn(&[Seen], &str, Duration) -> Say + Send + Sync + 'static) {
        *locked(&self.rule) = Box::new(rule);
    }

    fn seen(&self) -> Vec<Seen> {
        locked(&self.seen).clone()
    }

    fn count(&self) -> usize {
        locked(&self.seen).len()
    }

    /// The whole seconds at which something was asked for, each once.
    fn moments(&self) -> Vec<u64> {
        let mut moments: Vec<_> = self.seen().iter().map(|each| each.time.as_secs()).collect();
        moments.dedup();
        moments
    }

    fn times(&self, path: &str) -> usize {
        self.seen().iter().filter(|each| each.path == path).count()
    }

    /// The manifest of a chapter, or the bytes of a page.
    fn body(&self, path: &str) -> Vec<u8> {
        let ident = path.strip_prefix("/chapters/");
        ident.map_or_else(|| b"page".to_vec(), |ident| manifest(ident, self.pages))
    }
}

fn manifest(ident: &str, pages: u32) -> Vec<u8> {
    let digits = ident.rsplit('-').next().expect("an id");
    let number = digits.parse().expect("a number");
    let listed = (1..=pages).map(|index| (page(number, index), None));
    let mut body = images(number, &book(AKIRA), &listed.collect::<Vec<_>>());
    if pages == 0 {
        body["contentType"] = "text".into();
        body["content"] = "# Hi".into();
    }
    body.to_string().into_bytes()
}

impl Scripted for Api {
    fn answer(&self, sent: &SentRequest) -> Result<WireResponse, TransportFailure> {
        match sent.url.path() {
            endpoint::HEALTH_LIVENESS => Ok(wire(200, None, Vec::new())),
            _ => self.judged(sent),
        }
    }
}

impl Api {
    fn judged(&self, sent: &SentRequest) -> Result<WireResponse, TransportFailure> {
        let (path, time) = (sent.url.path().to_owned(), self.start.elapsed());
        let said = locked(&self.rule)(&self.seen(), &path, time);
        let answer = match said {
            Say::Serve => Ok(wire(200, None, self.body(&path))),
            Say::Wait(seconds) => Ok(wire(429, Some(seconds), Vec::new())),
            Say::TooMany => Ok(wire(429, None, Vec::new())),
            Say::Status(status) => Ok(wire(status, None, Vec::new())),
            Say::Cut => Err(TransportFailure::Transient),
        };
        locked(&self.seen).push(Seen { path, time, said });
        answer
    }
}

/// The app over `api`, with the waits of the release and no free space to keep.
fn setup_on(api: &Arc<Api>) -> Setup {
    let rule = Limits::default();
    let limits = Limits {
        hold_first: rule.hold_first,
        hold_most: rule.hold_most,
        ..quick()
    };
    Setup {
        scripted: Some(Arc::<Api>::clone(api)),
        limits,
        ..Setup::on(SERVER)
    }
}

fn app(api: &Arc<Api>) -> Rig {
    rig(setup_on(api))
}

fn background(rig: &Rig) -> JoinHandle<Result<Drained, AlreadyRunning>> {
    let engine = Arc::clone(&rig.engine);
    tokio::spawn(async move { engine.drain().await.map(|run| run.how) })
}

async fn ask(rig: &Rig, asked: Request, numbers: &[u32]) {
    let chapters = numbers.iter().map(|number| chapter(*number)).collect();
    let selection = Selection::Chapters(chapters);
    rig.downloads.apply(asked, &selection).await.expect("asked");
}

/// Twenty requests in each ten seconds, as the api counts them, with the refused ones. `refusal` is
/// given the seconds to the end of the window.
fn twenty_in_ten(refusal: fn(u64) -> Say) -> impl Fn(&[Seen], &str, Duration) -> Say {
    move |seen, _, time| {
        let window = time.as_secs() / 10;
        let in_it = |each: &&Seen| each.time.as_secs() / 10 == window;
        match seen.iter().filter(in_it).count() {
            0..20 => Say::Serve,
            _ => refusal(10_u64.saturating_sub(time.as_secs() % 10)),
        }
    }
}

/// No request went out in a wait the server asked for, but those on their way with the refused one.
fn assert_quiet_in_the_waits(seen: &[Seen]) {
    for refused in seen {
        let wait = match refused.said {
            Say::Wait(seconds) => seconds.clamp(1, 60),
            Say::TooMany => 10,
            _ => 0,
        };
        let known = refused.time.saturating_add(LATENCY);
        let end = refused.time.saturating_add(Duration::from_secs(wait));
        let early = seen.iter().find(|each| (known..end).contains(&each.time));
        assert!(early.is_none(), "{early:?} in the wait of {refused:?}");
    }
}

async fn sixty_end_done(refusal: fn(u64) -> Say) {
    let api = Api::new(0, twenty_in_ten(refusal));
    let rig = app(&api);
    let numbers: Vec<u32> = (1..=60).collect();
    rig.queue(&numbers).await;
    assert_eq!(rig.drain().await, Ok(Drained::Idle));
    assert!(rig.all_done(&numbers));
    let seen = api.seen();
    assert_quiet_in_the_waits(&seen);
    let refused = seen.iter().filter(|each| each.said != Say::Serve).count();
    // The four that were on their way, at most, in each of the waits.
    assert!((1..=12).contains(&refused), "{refused}: {seen:?}");
}

#[test]
fn sixty_text_chapters_over_a_limit_of_20_in_10_s_all_end_done() {
    on_paused_time(sixty_end_done(Say::Wait));
    on_paused_time(sixty_end_done(|_| Say::TooMany));
}

#[test]
fn a_refusal_in_the_middle_of_a_book_of_images_holds_every_chapter_and_asks_for_nothing_twice() {
    on_paused_time(async {
        let refused = page(1, 3);
        let api = Api::new(5, in_turn(refused.clone(), &[Say::Wait(7)]));
        let rig = app(&api);
        rig.queue(&[1, 2, 3]).await;
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert!(rig.all_done(&[1, 2, 3]));
        assert_quiet_in_the_waits(&api.seen());
        assert_eq!(api.times(&refused), 2);
        assert_eq!(api.count(), 3 * 6 + 1, "{:?}", api.seen());
    });
}

/// The answers of the requests for `path`, one after the other, and then what was asked for.
fn in_turn(path: String, says: &'static [Say]) -> impl Fn(&[Seen], &str, Duration) -> Say {
    move |seen, asked, _| {
        let before = seen.iter().filter(|each| each.path == asked).count();
        let said = says.get(before).filter(|_| asked == path);
        said.copied().unwrap_or(Say::Serve)
    }
}

#[test]
fn a_refusal_spends_no_try_of_a_file() {
    on_paused_time(async {
        let (fails, full) = (Say::Status(500), Say::TooMany);
        let says: &[Say] = Box::leak(Box::new([fails, full, full, fails, full]));
        let api = Api::new(1, in_turn(page(1, 1), says));
        let rig = app(&api);
        rig.queue(&[1]).await;
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert!(rig.is(1, State::Done));
        assert_eq!(api.times(&page(1, 1)), 6);
    });
}

#[test]
fn a_refusal_spends_no_try_of_a_manifest_and_the_client_adds_no_request() {
    on_paused_time(async {
        let (busy, full) = (Say::Status(503), Say::TooMany);
        let says: &[Say] = Box::leak(Box::new([busy, full, busy, full, full, busy, full]));
        let api = Api::new(0, in_turn(route(1), says));
        let rig = app(&api);
        rig.queue(&[1]).await;
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert!(rig.is(1, State::Done));
        assert_eq!(api.times(&route(1)), 8);
    });
}

/// Four chapters are refused together, which is one refusal: the waits are 10, 20, 40 and then 60 s.
#[test]
fn a_server_that_never_lets_through_is_asked_by_four_once_a_minute_and_fails_nothing() {
    on_paused_time(async {
        let api = Api::new(0, |_, _, _| Say::TooMany);
        let rig = app(&api);
        rig.queue(&[1, 2, 3, 4, 5, 6]).await;
        let draining = background(&rig);
        sleep(Duration::from_secs(255)).await;
        assert_eq!(api.moments(), [0, 10, 30, 70, 130, 190, 250]);
        assert_eq!(api.count(), 7 * 4);
        let states: Vec<_> = (1..=6).filter_map(|number| rig.state(number)).collect();
        let is_waiting = |state: &State| matches!(*state, State::QUEUED | State::Running(_));
        assert!(states.len() == 6 && states.iter().all(is_waiting));
        // The run, and the service that keeps it up, lives on: it could not start again by itself.
        assert_eq!(rig.downloads.watch_work().current(), Work::Pending);
        assert!(!draining.is_finished());
        api.turn_to(|_, _, _| Say::Serve);
        assert_eq!(draining.await.expect("joined"), Ok(Drained::Idle));
        assert!(rig.all_done(&[1, 2, 3, 4, 5, 6]));
    });
}

#[test]
fn an_answer_that_is_no_refusal_ends_the_growth_of_the_waits() {
    on_paused_time(async {
        let (full, gone) = (Say::TooMany, Say::Status(404));
        let says: &[Say] = Box::leak(Box::new([full, full, gone]));
        let api = Api::new(0, in_turn(route(1), says));
        let mut setup = setup_on(&api);
        setup.limits.running = 1;
        let rig = rig(setup);
        rig.queue(&[1]).await;
        rig.drain().await.expect("drained");
        assert_eq!(api.moments(), [0, 10, 30]);
        api.turn_to(in_turn(route(2), &[Say::TooMany]));
        rig.queue(&[2]).await;
        rig.drain().await.expect("drained");
        assert_eq!(api.moments(), [0, 10, 30, 40]);
    });
}

async fn asked_again_at(named: u64) -> Vec<u64> {
    let api = Api::new(0, move |seen, _, _| match seen.len() {
        0 => Say::Wait(named),
        _ => Say::Serve,
    });
    let rig = app(&api);
    rig.queue(&[1]).await;
    assert_eq!(rig.drain().await, Ok(Drained::Idle));
    api.moments()
}

#[test]
fn a_wait_of_an_hour_is_asked_again_after_a_minute_and_one_of_0_after_a_second() {
    assert_eq!(on_paused_time(asked_again_at(3600)), [0, 60]);
    assert_eq!(on_paused_time(asked_again_at(0)), [0, 1]);
}

/// The moments at which chapter 1, with `pages` images, was asked for.
async fn moments_of(
    pages: u32,
    rule: impl Fn(&[Seen], &str, Duration) -> Say + Send + Sync + 'static,
) -> Vec<u64> {
    let api = Api::new(pages, rule);
    let mut setup = setup_on(&api);
    // A connection that is cut makes the client ask whether the server is there; that is not counted.
    setup.reach = Some(Switch::new(Link::Reachable));
    let rig = rig(setup);
    rig.queue(&[1]).await;
    assert_eq!(rig.drain().await, Ok(Drained::Idle));
    assert!(rig.is(1, State::Done));
    api.moments()
}

#[test]
fn a_wait_that_is_named_grows_too() {
    let says = &[Say::Wait(10), Say::Wait(10)];
    let moments = on_paused_time(moments_of(0, in_turn(route(1), says)));
    assert_eq!(moments, [0, 10, 30]);
}

/// A cut connection says nothing of the limit, so the wait after it grows.
#[test]
fn no_answer_does_not_end_the_growth() {
    let says = &[Say::TooMany, Say::Cut, Say::TooMany];
    let manifest = on_paused_time(moments_of(0, in_turn(route(1), says)));
    let file = on_paused_time(moments_of(1, in_turn(page(1, 1), says)));
    assert_eq!((manifest, file), (vec![0, 10, 30], vec![0, 10, 30]));
}

#[test]
fn an_error_status_of_a_file_ends_the_growth() {
    let says = &[Say::TooMany, Say::Status(500), Say::TooMany];
    let moments = on_paused_time(moments_of(1, in_turn(page(1, 1), says)));
    assert_eq!(moments, [0, 10, 20]);
}

/// Refuses each page once and then serves it.
fn each_page_once(seen: &[Seen], path: &str, _: Duration) -> Say {
    let before = seen.iter().filter(|each| each.path == path).count();
    match (path.starts_with("/s3/"), before) {
        (true, 0) => Say::TooMany,
        _ => Say::Serve,
    }
}

/// The first page is served before the second is refused.
#[test]
fn a_file_that_is_served_ends_the_growth() {
    let moments = on_paused_time(moments_of(2, each_page_once));
    assert_eq!(moments, [0, 10, 20]);
}

/// More waits than a server is given up after, and something was let through between any two.
#[test]
fn a_server_that_lets_something_through_is_never_given_up() {
    let moments = on_paused_time(moments_of(14, each_page_once));
    // The answers take a moment each, which is over a second in the end: a page each ten seconds.
    let mut tens: Vec<_> = moments.iter().map(|moment| moment / 10).collect();
    tens.dedup();
    assert_eq!(tens, (0..=14).collect::<Vec<_>>());
}

/// A wait that ended long ago says nothing of the limit now.
#[test]
fn a_refusal_a_minute_after_the_last_wait_starts_with_the_first_one() {
    on_paused_time(async {
        let api = Api::new(0, in_turn(route(1), &[Say::TooMany, Say::TooMany]));
        let rig = app(&api);
        rig.queue(&[1]).await;
        let draining = background(&rig);
        sleep(MOMENT).await;
        ask(&rig, Request::Pause, &[1]).await;
        draining.await.expect("joined").expect("drained");
        sleep(Duration::from_secs(80)).await;
        ask(&rig, Request::Resume, &[1]).await;
        rig.drain().await.expect("drained");
        assert!(rig.is(1, State::Done));
        assert_eq!(api.moments(), [0, 80, 90]);
    });
}

const AWAY: State = State::Queued(Queued::Waiting(Waiting::Connection));

fn are_all(rig: &Rig, numbers: &[u32], state: State) -> bool {
    numbers.iter().all(|number| rig.is(*number, state))
}

/// Runs the queue when it asks for it, as the shell does; how long that took.
async fn next_run(rig: &Rig) -> Duration {
    let mut work = rig.downloads.watch_work();
    while work.current() != Work::Pending {
        work.changed().await.expect("the queue");
    }
    let from = Instant::now();
    assert_eq!(rig.drain().await, Ok(Drained::Idle));
    from.elapsed()
}

async fn short_runs(rig: &Rig, times: u32) {
    for _ in 0..times {
        let took = next_run(rig).await;
        assert!(took < Duration::from_secs(1), "{took:?}");
    }
}

/// Sixty chapters given up by the first run, with the app alive.
async fn sixty_given_up() -> (Arc<Api>, Rig, Following, Vec<u32>) {
    let api = Api::new(0, |_, _, _| Say::TooMany);
    let rig = app(&api);
    let following = rig.engine.follow();
    let numbers: Vec<u32> = (1..=60).collect();
    rig.queue(&numbers).await;
    let took = next_run(&rig).await;
    assert!(took < Duration::from_mins(10), "{took:?}");
    (api, rig, following, numbers)
}

#[test]
fn a_server_that_never_lets_through_ends_the_run_with_the_whole_queue_waiting() {
    on_paused_time(async {
        let (api, rig, _following, numbers) = sixty_given_up().await;
        assert!(are_all(&rig, &numbers, AWAY));
        assert_eq!(rig.downloads.watch_work().current(), Work::HeldByConnection);
        // Ten waits and the refusal after them, of four chapters each.
        assert_eq!(api.count(), 11 * 4);
        api.turn_to(|_, _, _| Say::Serve);
        next_run(&rig).await;
        assert!(rig.all_done(&numbers));
    });
}

#[test]
fn a_server_that_was_given_up_is_asked_once_in_each_run_and_less_and_less() {
    on_paused_time(async {
        let (api, rig, _following, numbers) = sixty_given_up().await;
        short_runs(&rig, 4).await;
        assert!(are_all(&rig, &numbers, AWAY));
        assert_eq!(api.count(), 15 * 4);
        let asked = api.moments();
        let pairs = asked.windows(2).skip(10);
        let gaps: Vec<_> = pairs.map(|pair| pair[1].abs_diff(pair[0])).collect();
        assert_eq!(gaps, [60, 60, 120, 240]);
    });
}

/// A chapter that is between two files as the server is given up leaves with the others.
#[test]
fn a_chapter_with_files_left_waits_too_and_keeps_those_it_has() {
    on_paused_time(async {
        let api = Api::new(3, |seen, _, _| match seen.len() {
            3.. => Say::TooMany,
            _ => Say::Serve,
        });
        let rig = app(&api);
        let _following = rig.engine.follow();
        rig.queue(&[1]).await;
        next_run(&rig).await;
        assert!(rig.is(1, AWAY));
        api.turn_to(|_, _, _| Say::Serve);
        next_run(&rig).await;
        assert!(rig.is(1, State::Done));
        assert_eq!(api.times(&page(1, 1)), 1);
    });
}

/// What the server did hours ago does not give it up at the first refusal of a later day.
#[test]
fn a_server_given_up_long_ago_is_waited_for_again() {
    on_paused_time(async {
        let api = Api::new(0, |_, _, _| Say::TooMany);
        let rig = app(&api);
        rig.queue(&[1]).await;
        rig.drain().await.expect("drained");
        assert!(rig.is(1, AWAY));
        ask(&rig, Request::Pause, &[1]).await;
        sleep(Duration::from_hours(5)).await;
        let before = api.times(&route(1));
        api.turn_to(move |seen, _, _| match seen.len().checked_sub(before) {
            Some(0) => Say::TooMany,
            _ => Say::Serve,
        });
        ask(&rig, Request::Resume, &[1]).await;
        rig.drain().await.expect("drained");
        assert!(rig.is(1, State::Done));
    });
}

/// Another user signed in during the wait, and the run did not hear of it yet.
#[test]
fn a_session_that_changed_in_the_wait_asks_for_nothing() {
    on_paused_time(async {
        let users = Users::guest();
        users.sign_in(&user('1'));
        let api = Api::new(0, in_turn(route(1), &[Say::TooMany]));
        let mut setup = setup_on(&api);
        setup.users = Some(Arc::clone(&users));
        let rig = rig(setup);
        rig.queue(&[1]).await;
        let running = rig.start();
        sleep(MOMENT).await;
        users.sign_in_unheard(&user('2'));
        running.await.expect("joined").expect("the run ends");
        assert_eq!(api.count(), 1);
    });
}

/// The longest wait named by the requests that were on their way together is the one that counts.
#[test]
fn the_longest_of_the_waits_named_together_counts() {
    on_paused_time(async {
        let api = Api::new(0, |seen, _, _| match seen.len() {
            0 | 2 => Say::Wait(5),
            1 => Say::Wait(30),
            _ => Say::Serve,
        });
        let rig = app(&api);
        rig.queue(&[1, 2, 3]).await;
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert_eq!(api.moments(), [0, 30]);
    });
}

/// A chapter that waited for a slot as another was refused does not ask.
#[test]
fn a_chapter_that_gets_its_slot_in_the_wait_does_not_ask() {
    on_paused_time(async {
        let api = Api::new(0, |_, _, _| Say::Wait(30));
        let mut setup = setup_on(&api);
        setup.limits.planning = 1;
        let rig = rig(setup);
        rig.queue(&[1, 2, 3, 4]).await;
        let _draining = background(&rig);
        sleep(MOMENT).await;
        assert_eq!(api.count(), 1);
    });
}

/// Chapters 1 to 3, the first refused for a minute after one page.
async fn in_the_wait() -> (Arc<Api>, Rig, JoinHandle<Result<Drained, AlreadyRunning>>) {
    let api = Api::new(3, |seen, _, _| match seen.len() {
        6.. => Say::Wait(60),
        _ => Say::Serve,
    });
    let rig = app(&api);
    rig.queue(&[1, 2, 3]).await;
    let draining = background(&rig);
    sleep(MOMENT).await;
    assert!(api.seen().iter().any(|each| each.said == Say::Wait(60)));
    (api, rig, draining)
}

#[test]
fn a_delete_in_the_wait_acts_at_once() {
    on_paused_time(async {
        let (api, rig, draining) = in_the_wait().await;
        let (asked, from) = (api.count(), Instant::now());
        ask(&rig, Request::Delete, &[1, 2, 3]).await;
        assert_eq!(draining.await.expect("joined"), Ok(Drained::Idle));
        assert!(from.elapsed() < MOMENT, "{:?}", from.elapsed());
        assert!((1..=3).all(|number| rig.state(number).is_none()));
        assert!((1..=3).all(|number| !rig.has_directory(number)));
        assert!(rig.is_quiet());
        sleep(Duration::from_mins(5)).await;
        assert_eq!(api.count(), asked);
    });
}

#[test]
fn a_pause_in_the_wait_acts_at_once_and_a_resume_sits_the_rest_of_it_out() {
    on_paused_time(async {
        let (api, rig, draining) = in_the_wait().await;
        let (asked, from) = (api.count(), Instant::now());
        ask(&rig, Request::Pause, &[1, 2, 3]).await;
        assert_eq!(draining.await.expect("joined"), Ok(Drained::Idle));
        assert!(from.elapsed() < MOMENT, "{:?}", from.elapsed());
        api.turn_to(|_, _, _| Say::Serve);
        ask(&rig, Request::Resume, &[1, 2, 3]).await;
        let draining = background(&rig);
        sleep(Duration::from_secs(50)).await;
        // They wait as queued, and not as downloading.
        assert!((1..=3).all(|number| rig.is(number, State::QUEUED)));
        assert_eq!(api.count(), asked);
        assert_eq!(draining.await.expect("joined"), Ok(Drained::Idle));
        assert!(rig.all_done(&[1, 2, 3]));
    });
}

/// A sign-out cancels the run, and so does the end of the foreground service.
#[test]
fn a_cancel_in_the_wait_acts_at_once_and_the_next_run_sits_the_rest_of_it_out() {
    on_paused_time(async {
        let (api, rig, draining) = in_the_wait().await;
        let (asked, from) = (api.count(), Instant::now());
        rig.engine.cancel_and_wait().await;
        assert_eq!(draining.await.expect("joined"), Ok(Drained::Cancelled));
        assert!(from.elapsed() < MOMENT, "{:?}", from.elapsed());
        api.turn_to(|_, _, _| Say::Serve);
        let draining = background(&rig);
        sleep(Duration::from_secs(50)).await;
        assert_eq!(api.count(), asked);
        assert_eq!(draining.await.expect("joined"), Ok(Drained::Idle));
        assert!(rig.all_done(&[1, 2, 3]));
    });
}

/// The app over `api` as the next process finds what `old` left.
fn restarted(api: &Arc<Api>, old: Rig) -> Rig {
    let before = Before {
        database: old.database,
        library: old.library,
        directory: old.directory,
    };
    rig(Setup {
        before: Some(before),
        ..setup_on(api)
    })
}

#[test]
fn a_new_process_finds_the_limit_out_again_and_loses_no_chapter() {
    on_paused_time(async {
        let (api, old, draining) = in_the_wait().await;
        draining.abort();
        assert!(draining.await.is_err());
        let asked = api.count();
        api.turn_to(move |seen, _, _| match seen.len().checked_sub(asked) {
            Some(0) => Say::Wait(5),
            _ => Say::Serve,
        });
        let rig = restarted(&api, old);
        assert_eq!(rig.drain().await, Ok(Drained::Idle));
        assert!(rig.all_done(&[1, 2, 3]));
        assert_quiet_in_the_waits(&api.seen()[asked..]);
    });
}

#[test]
fn a_chapter_queued_in_the_wait_is_asked_for_after_it() {
    on_paused_time(async {
        let (api, rig, draining) = in_the_wait().await;
        let asked = api.count();
        ask(&rig, Request::Pause, &[1, 2, 3]).await;
        draining.await.expect("joined").expect("drained");
        api.turn_to(|_, _, _| Say::Serve);
        rig.queue(&[4]).await;
        let draining = background(&rig);
        sleep(Duration::from_secs(50)).await;
        assert_eq!((rig.state(4), api.count()), (Some(State::QUEUED), asked));
        draining.await.expect("joined").expect("drained");
        assert!(rig.is(4, State::Done));
    });
}

/// The chapters that were running are asked about the rule again: a wait is long enough to leave the
/// Wi-Fi.
#[test]
fn a_network_that_turns_metered_in_the_wait_leaves_the_chapters_to_their_rule() {
    on_paused_time(async {
        let (api, rig, draining) = in_the_wait().await;
        let asked = api.count();
        api.turn_to(|_, _, _| Say::Serve);
        let rule = rig
            .settings
            .set_download_rule(BookType::Other, DownloadNetwork::WifiOnly);
        rule.expect("rule");
        rig.device.set_network(NetworkKind::Metered);
        assert_eq!(draining.await.expect("joined"), Ok(Drained::Idle));
        let held = State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork));
        assert!((1..=3).all(|number| rig.is(number, held)));
        assert_eq!(api.count(), asked);
    });
}

/// The same before a manifest, which holds the whole of a text chapter.
#[test]
fn a_network_that_turns_metered_in_the_wait_of_a_manifest_asks_for_none() {
    on_paused_time(async {
        let api = Api::new(0, |_, _, _| Say::Wait(30));
        let rig = app(&api);
        rig.queue(&[1]).await;
        let draining = background(&rig);
        sleep(MOMENT).await;
        let rule = rig
            .settings
            .set_download_rule(BookType::Other, DownloadNetwork::WifiOnly);
        rule.expect("rule");
        rig.device.set_network(NetworkKind::Metered);
        assert_eq!(draining.await.expect("joined"), Ok(Drained::Idle));
        assert_eq!(api.count(), 1);
    });
}

/// Every chapter has one image, named after it.
#[derive(Debug)]
struct OneImage;

impl Manifests for OneImage {
    fn plan<'port>(
        &'port self,
        chapter: &'port ChapterId,
        _receive: Duration,
    ) -> PortFuture<'port, Result<Planned, Unplanned>> {
        let image = Source {
            name: name("pages/0001.webp"),
            url: chapter.as_str().to_owned(),
            size: None,
        };
        Box::pin(std::future::ready(Ok(vec![image].into())))
    }
}

/// A storage whose file of chapter 1 takes five seconds, and which refuses the next request.
#[derive(Debug, Default)]
struct Slow(Mutex<Vec<String>>);

#[derive(Debug)]
struct Late(Option<Vec<u8>>);

impl Late {
    async fn part(&mut self) -> Result<Option<Vec<u8>>, FetchFailure> {
        sleep(Duration::from_secs(5)).await;
        Ok(self.0.take())
    }
}

impl Body for Late {
    fn next(&mut self) -> PortFuture<'_, Result<Option<Vec<u8>>, FetchFailure>> {
        Box::pin(self.part())
    }
}

impl Slow {
    fn answer(&self, url: &str) -> Result<Incoming, FetchFailure> {
        let mut asked = locked(&self.0);
        asked.push(url.to_owned());
        let count = asked.len();
        drop(asked);
        let head = Head {
            declared: None,
            portion: Portion::Whole,
            validator: None,
            coding: Coding::Identity,
            media: None,
        };
        let body = Box::new(Late(Some(vec![7])));
        let served = Incoming { head, body };
        let wait = Some(Duration::from_secs(40));
        (count != 2)
            .then_some(served)
            .ok_or(FetchFailure::TooMany(wait))
    }
}

impl Network for Slow {
    fn open<'port>(
        &'port self,
        asked: Asked<'port>,
        _receive: Duration,
    ) -> PortFuture<'port, Result<Incoming, FetchFailure>> {
        Box::pin(std::future::ready(self.answer(asked.url)))
    }
}

#[test]
fn a_file_in_transfer_goes_on_in_the_wait() {
    on_paused_time(async {
        let api = Api::new(0, |_, _, _| Say::Serve);
        let mut setup = setup_on(&api);
        setup.manifests = Some(Arc::new(OneImage));
        setup.network = Some(Arc::<Slow>::default());
        let rig = rig(setup);
        rig.queue(&[1, 2]).await;
        let draining = background(&rig);
        sleep(Duration::from_secs(20)).await;
        let done = [1, 2].map(|number| rig.is(number, State::Done));
        assert_eq!(done.iter().filter(|done| **done).count(), 1);
        draining.await.expect("joined").expect("drained");
        assert!(rig.all_done(&[1, 2]));
    });
}
