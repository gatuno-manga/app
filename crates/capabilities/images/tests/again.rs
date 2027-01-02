//! When an image that got no answer may be asked for again, over the scripted transport (#865,
//! #878).

#![cfg(test)]

use std::future::Future;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::ServerOrigin;
use gatuno_http::{
    Config, Http, Reachability, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_images::rounds::{FORGOTTEN_AFTER, ROUND_PAUSES};
use gatuno_images::unanswered::MAX_UNANSWERED;
use gatuno_images::{
    Directories, ImageError, ImageResource, Images, MAX_LIMITED_DOWNLOADS, Pace, PageResource,
};
use gatuno_store::Migrations;
use gatuno_testkit::{block_on_paused, in_memory_store, signed_in_session};
use http::{HeaderMap, StatusCode};
use tempfile::TempDir;
use tokio::task::JoinSet;
use tokio::time::{Instant, sleep, timeout};

/// Longer than every probe and stable period of the monitor. The clock of the tests is paused.
const LONG: Duration = Duration::from_secs(3600);

/// How long a request for an image takes.
const SLOW: Duration = Duration::from_secs(10);

/// How long the health check misses after a request for an image that overloaded the server.
const CHOKED: Duration = Duration::from_secs(1);

/// How long the monitor takes to find such a server again: one backoff step and the stable
/// period.
const BACK: Duration = Duration::from_secs(4);

/// The path of the image that a server in [`Mode::OneDead`] never answers.
const DEAD: &str = "/image/dead";

/// The other host the tests take images from.
const ELSEWHERE: &str = "elsewhere.example";

/// How the scripted server treats a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// It answers everything.
    Answering,
    /// Nothing connects.
    Away,
    /// Nothing connects behind a gateway that answers 503.
    Gateway,
    /// It answers, but images time out.
    SlowImages,
    /// It answers, but [`DEAD`] times out.
    OneDead,
    /// Images time out, and each makes the health check miss for [`CHOKED`].
    Overloaded,
    /// It answers, but images are gone.
    Refusing,
    /// It answers, but images are texts.
    NoImages,
}

/// The scripted server and what it saw.
struct Server {
    mode: Mutex<Mode>,
    /// How the other host treats a request, when not as the server does.
    elsewhere: Mutex<Option<Mode>>,
    /// Until when the health check misses.
    choked: Mutex<Option<Instant>>,
    /// When each request for an image came.
    starts: Mutex<Vec<Instant>>,
    /// The requests for images, answered or not.
    asked: AtomicUsize,
    running: AtomicUsize,
    /// The most requests for images that ran at once.
    most: AtomicUsize,
}

impl Server {
    fn in_mode(mode: Mode) -> Self {
        Self {
            mode: Mutex::new(mode),
            elsewhere: Mutex::new(None),
            choked: Mutex::new(None),
            starts: Mutex::new(Vec::new()),
            asked: AtomicUsize::new(0),
            running: AtomicUsize::new(0),
            most: AtomicUsize::new(0),
        }
    }

    fn mode(&self) -> Mode {
        *self.mode.lock().expect("mode")
    }

    fn turn(&self, mode: Mode) {
        *self.mode.lock().expect("mode") = mode;
    }

    /// How the host of `sent` treats it.
    fn mode_for(&self, host: Option<&str>) -> Mode {
        let elsewhere = *self.elsewhere.lock().expect("elsewhere");
        let elsewhere = elsewhere.filter(|_| host == Some(ELSEWHERE));
        elsewhere.unwrap_or_else(|| self.mode())
    }

    fn choke(&self) {
        *self.choked.lock().expect("choked") = Instant::now().checked_add(CHOKED);
    }

    fn is_choked(&self) -> bool {
        let choked = *self.choked.lock().expect("choked");
        choked.is_some_and(|until| until > Instant::now())
    }

    /// The time between each request for an image and the next.
    fn gaps(&self) -> Vec<Duration> {
        let starts = self.starts.lock().expect("starts").clone();
        let pairs = starts.iter().zip(starts.iter().skip(1));
        pairs.map(|(one, next)| next.duration_since(*one)).collect()
    }

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

/// Counts a request that runs until it is answered or dropped.
struct Running(Arc<Server>);

impl Running {
    fn new(server: Arc<Server>) -> Self {
        server.asked.fetch_add(1, Ordering::SeqCst);
        server.starts.lock().expect("starts").push(Instant::now());
        let running = server.running.fetch_add(1, Ordering::SeqCst);
        server
            .most
            .fetch_max(running.saturating_add(1), Ordering::SeqCst);
        Self(server)
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.0.running.fetch_sub(1, Ordering::SeqCst);
    }
}

fn reply(status: StatusCode, body: &'static [u8]) -> WireResponse {
    WireResponse {
        status,
        headers: HeaderMap::new(),
        body: Bytes::from_static(body),
    }
}

const PNG: &[u8] = b"\x89PNG\r\n\x1a\npixels";

fn image_answer(mode: Mode) -> Result<WireResponse, TransportFailure> {
    match mode {
        Mode::SlowImages | Mode::Overloaded => Err(TransportFailure::Transient),
        Mode::Refusing => Ok(reply(StatusCode::NOT_FOUND, b"")),
        Mode::NoImages => Ok(reply(StatusCode::OK, b"a text")),
        Mode::Answering | Mode::OneDead | Mode::Away | Mode::Gateway => health_answer(mode),
    }
}

fn health_answer(mode: Mode) -> Result<WireResponse, TransportFailure> {
    match mode {
        Mode::Away => Err(TransportFailure::Offline),
        Mode::Gateway => Ok(reply(StatusCode::SERVICE_UNAVAILABLE, b"")),
        _ => Ok(reply(StatusCode::OK, PNG)),
    }
}

/// An image is answered as the server is when the answer is due, after [`SLOW`].
async fn serve_image(
    server: Arc<Server>,
    sent: SentRequest,
) -> Result<WireResponse, TransportFailure> {
    let _running = Running::new(Arc::clone(&server));
    sleep(SLOW).await;
    let mode = match (server.mode_for(sent.url.host_str()), sent.url.path()) {
        (Mode::OneDead, DEAD) => Mode::SlowImages,
        (mode, _) => mode,
    };
    if mode == Mode::Overloaded {
        server.choke();
    }
    image_answer(mode)
}

fn serve(server: &Arc<Server>, sent: SentRequest) -> ReplyFuture {
    if sent.url.path().starts_with("/image") {
        return Box::pin(serve_image(Arc::clone(server), sent));
    }
    let health = if server.is_choked() {
        Err(TransportFailure::Transient)
    } else {
        health_answer(server.mode())
    };
    Box::pin(std::future::ready(health))
}

struct Scene {
    server: Arc<Server>,
    /// Ends the session, as a sign-out does.
    sign_out: Box<dyn Fn() + Send + Sync>,
    http: Arc<Http>,
    images: Arc<Images>,
    _directory: TempDir,
}

fn images_over(directory: &TempDir, http: Arc<Http>) -> Arc<Images> {
    let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
    let directories = Directories {
        covers: directory.path().join("covers"),
        pages: directory.path().join("pages"),
    };
    Arc::new(Images::build(directories, database, http))
}

fn scene(mode: Mode) -> Scene {
    let directory = TempDir::new().expect("directory");
    let origin = ServerOrigin::new("https://gatuno.example").expect("origin");
    let session = signed_in_session(&origin).expect("session");
    let config = Config::new(Arc::clone(&session), Some(origin.into()), "device-1");
    let server = Arc::new(Server::in_mode(mode));
    let seen = Arc::clone(&server);
    let script = move |sent: SentRequest| serve(&seen, sent);
    let http = Http::with_reachability(config, Reachability::Reachable, script);
    let http = Arc::new(http);
    Scene {
        server,
        sign_out: Box::new(move || drop(session.detach())),
        images: images_over(&directory, Arc::clone(&http)),
        http,
        _directory: directory,
    }
}

fn image(name: &str) -> ImageResource {
    ImageResource::Url {
        source: format!("/image/{name}"),
    }
}

fn image_elsewhere(name: &str) -> ImageResource {
    ImageResource::Url {
        source: format!("https://{ELSEWHERE}/image/{name}"),
    }
}

async fn loads(images: Arc<Images>, name: String) -> bool {
    images.path(image(&name)).await.is_ok()
}

/// Runs one test on a paused clock.
fn run(test: impl Future<Output = ()>) {
    block_on_paused(test).expect("runtime");
}

impl Scene {
    /// An image that failed while the server was away, which answers again.
    async fn answering_again() -> Self {
        let scene = scene(Mode::Away);
        assert_eq!(scene.ask("a").await, Err(ImageError::Unreachable));
        assert_eq!(scene.again("a").await, None);
        scene.server.turn(Mode::Answering);
        assert_eq!(scene.again("a").await, Some(true));
        scene
    }

    async fn ask(&self, name: &str) -> Result<(), ImageError> {
        self.images.path(image(name)).await.map(drop)
    }

    /// Whether the image may be asked for again, or `None` when nothing is said for [`LONG`].
    async fn again(&self, name: &str) -> Option<bool> {
        let wait = self.images.may_ask_again(image(name));
        timeout(LONG, wait).await.ok()
    }

    /// Asks for as many images as a long screen shows, at once.
    fn screen(&self) -> JoinSet<bool> {
        let mut screen = JoinSet::new();
        let shown = (0..40).map(|number| loads(Arc::clone(&self.images), number.to_string()));
        shown.for_each(|image| drop(screen.spawn(image)));
        screen
    }
}

async fn offline_then_loaded() {
    let scene = Scene::answering_again().await;
    scene.ask("a").await.expect("answered");
    scene.http.set_reachability(Reachability::Unreachable);
    // The file is there, so nothing has to be waited for and nothing is asked of the server.
    assert_eq!(scene.again("a").await, Some(true));
    assert_eq!(scene.ask("a").await, Ok(()));
    assert_eq!(scene.server.asked(), 2);
}

#[test]
fn an_image_that_failed_offline_is_asked_again_after_the_reconnection_and_never_once_it_loaded() {
    run(offline_then_loaded());
}

async fn gateway() {
    let scene = scene(Mode::Gateway);
    assert_eq!(scene.ask("a").await, Err(ImageError::Miss));
    assert_eq!(scene.again("a").await, None);
    scene.server.turn(Mode::Answering);
    assert_eq!(scene.again("a").await, Some(true));
}

#[test]
fn a_gateway_that_answers_for_a_server_that_is_away_is_no_answer() {
    run(gateway());
}

async fn refused(mode: Mode, error: ImageError) {
    let scene = scene(mode);
    assert_eq!(scene.ask("a").await, Err(error));
    assert_eq!(scene.again("a").await, Some(false));
}

#[test]
fn an_image_that_was_refused_or_is_none_is_never_asked_again() {
    run(refused(Mode::Refusing, ImageError::Miss));
    run(refused(Mode::NoImages, ImageError::NotAnImage));
}

async fn refused_after() {
    let scene = scene(Mode::Away);
    scene.ask("a").await.expect_err("away");
    scene.server.turn(Mode::Refusing);
    assert_eq!(scene.again("a").await, Some(true));
    assert_eq!(scene.ask("a").await, Err(ImageError::Miss));
    assert_eq!(scene.again("a").await, Some(false));
}

#[test]
fn an_image_refused_after_the_reconnection_is_not_asked_a_third_time() {
    run(refused_after());
}

async fn slow_image() {
    let scene = scene(Mode::SlowImages);
    assert_eq!(scene.ask("a").await, Err(ImageError::Unreachable));
    assert_eq!(scene.again("a").await, None);
    assert_eq!(scene.server.asked(), 1);
}

#[test]
fn a_timeout_on_a_server_that_answers_makes_no_loop() {
    run(slow_image());
}

async fn flap(scene: &Scene) {
    scene.http.set_reachability(Reachability::Unreachable);
    assert_eq!(scene.again("a").await, Some(true));
    scene.ask("a").await.expect_err("slow");
    assert_eq!(scene.again("a").await, None);
}

async fn flapping() {
    let scene = scene(Mode::SlowImages);
    scene.ask("a").await.expect_err("slow");
    flap(&scene).await;
    flap(&scene).await;
    flap(&scene).await;
    assert_eq!(scene.server.asked(), 4);
}

#[test]
fn a_server_that_comes_and_goes_gives_one_request_per_reconnection() {
    run(flapping());
}

async fn quick_flap(http: &Http) {
    sleep(Duration::from_secs(1)).await;
    http.set_reachability(Reachability::Unreachable);
    http.set_reachability(Reachability::Reachable);
}

async fn reconnection_meanwhile() {
    let scene = scene(Mode::SlowImages);
    let (asked, ()) = tokio::join!(scene.ask("a"), quick_flap(&scene.http));
    assert_eq!(asked, Err(ImageError::Unreachable));
    assert_eq!(scene.again("a").await, Some(true));
}

#[test]
fn a_reconnection_while_the_request_still_runs_counts() {
    run(reconnection_meanwhile());
}

async fn a_few_at_a_time() {
    let scene = scene(Mode::Away);
    assert_eq!(scene.screen().join_all().await, [false; 40]);
    scene.server.most.store(0, Ordering::SeqCst);
    scene.server.turn(Mode::Answering);
    assert_eq!(scene.again("0").await, Some(true));
    assert_eq!(scene.screen().join_all().await, [true; 40]);
    let most = scene.server.most.load(Ordering::SeqCst);
    assert_eq!((most, scene.server.asked()), (MAX_LIMITED_DOWNLOADS, 80));
}

#[test]
fn a_screen_of_failed_images_is_asked_again_a_few_at_a_time() {
    run(a_few_at_a_time());
}

async fn off_screen() {
    let scene = scene(Mode::Away);
    scene.screen().join_all().await;
    scene.server.turn(Mode::Answering);
    assert_eq!(scene.again("0").await, Some(true));
    let screen = scene.screen();
    sleep(Duration::from_secs(1)).await;
    drop(screen);
    sleep(LONG).await;
    assert_eq!(scene.server.asked(), 40 + MAX_LIMITED_DOWNLOADS);
    // The places are free again.
    scene.ask("9").await.expect("answered");
}

#[test]
fn the_images_that_leave_the_screen_while_they_wait_are_not_asked() {
    run(off_screen());
}

async fn user_change_while_away() {
    let scene = scene(Mode::Away);
    scene.ask("a").await.expect_err("away");
    (scene.sign_out)();
    scene.server.turn(Mode::Answering);
    assert_eq!(scene.again("a").await, Some(false));
}

#[test]
fn a_change_of_user_drops_the_wait_for_the_reconnection() {
    run(user_change_while_away());
}

async fn user_change_in_the_queue() {
    let scene = scene(Mode::Away);
    scene.screen().join_all().await;
    scene.server.turn(Mode::Answering);
    assert_eq!(scene.again("0").await, Some(true));
    let screen = scene.screen();
    sleep(Duration::from_secs(1)).await;
    (scene.sign_out)();
    assert_eq!(screen.join_all().await, [false; 40]);
    assert_eq!(scene.server.asked(), 40 + MAX_LIMITED_DOWNLOADS);
}

#[test]
fn a_change_of_user_drops_the_images_that_wait_for_a_place() {
    run(user_change_in_the_queue());
}

fn has_no_credential(sent: &SentRequest) -> bool {
    let secret = ["authorization", "cookie", "x-device-id"];
    secret.iter().all(|name| !sent.headers.contains_key(*name))
}

async fn other_host() {
    let scene = scene(Mode::Away);
    let other = ImageResource::Url {
        source: format!("https://{ELSEWHERE}/image/a"),
    };
    let failed = scene.images.path(other.clone()).await;
    assert_eq!(failed, Err(ImageError::Unreachable));
    // The server is not known to be away, so there is no reconnection to wait for yet.
    let wait = scene.images.may_ask_again(other.clone());
    assert!(timeout(LONG, wait).await.is_err());
    asked_after_the_server(&scene, other).await;
}

async fn asked_after_the_server(scene: &Scene, other: ImageResource) {
    scene.http.set_reachability(Reachability::Unreachable);
    scene.server.turn(Mode::Answering);
    assert!(scene.images.may_ask_again(other.clone()).await);
    assert!(scene.images.path(other).await.is_ok());
    let sent = scene.http.recorded();
    let host = Some(ELSEWHERE);
    let mut sent = sent.iter().filter(|sent| sent.url.host_str() == host);
    assert!(sent.all(has_no_credential));
}

#[test]
fn an_image_of_another_host_waits_for_the_server_and_carries_no_credential() {
    run(other_host());
}

/// What an image atom does: it asks, and asks again each time it is let.
async fn tile(images: Arc<Images>, resource: ImageResource) {
    let mut goes_on = true;
    while goes_on {
        let failed = images.path(resource.clone()).await.is_err();
        goes_on = failed && images.may_ask_again(resource.clone()).await;
    }
}

impl Scene {
    fn tile(&self, resource: ImageResource) -> impl Future<Output = ()> + Send + 'static {
        tile(Arc::clone(&self.images), resource)
    }

    async fn fails(&self, name: &str) {
        assert_eq!(self.ask(name).await, Err(ImageError::Unreachable));
    }

    async fn refused(&self, name: &str) {
        assert_eq!(self.ask(name).await, Err(ImageError::Miss));
    }

    /// How long the failed image waits until it may be asked for again.
    async fn wait_of(&self, name: &str) -> Duration {
        let before = Instant::now();
        assert_eq!(self.again(name).await, Some(true));
        before.elapsed()
    }

    /// The wiring of the app: the client is told first.
    fn change_network(&self) {
        self.http.network_changed();
        self.images.network_changed();
    }
}

fn after(pause: Duration) -> Duration {
    pause.checked_add(SLOW).expect("a gap")
}

async fn overloaded() {
    let scene = scene(Mode::Overloaded);
    let shown = scene.tile(image("a"));
    timeout(LONG, shown).await.expect_err("never answered");
    let gaps = scene.server.gaps();
    // The first reconnection is not waited on.
    let mut expected = vec![after(BACK)];
    expected.extend(ROUND_PAUSES.map(after));
    assert_eq!(gaps.get(..7), Some(&*expected));
    let longest = after(*ROUND_PAUSES.last().expect("a pause"));
    assert!(gaps.iter().skip(7).all(|gap| *gap == longest), "{gaps:?}");
}

#[test]
fn a_server_that_the_images_overload_is_asked_ever_more_rarely() {
    run(overloaded());
}

/// The requests of the first minutes for `shown` images on an overloaded server.
async fn rounds_of(shown: usize) -> usize {
    let scene = scene(Mode::Overloaded);
    let mut tiles = JoinSet::new();
    for number in 0..shown {
        tiles.spawn(scene.tile(image(&number.to_string())));
    }
    sleep(Duration::from_secs(90)).await;
    scene.server.asked()
}

#[test]
fn the_pause_is_one_for_the_round_and_not_one_per_image() {
    run(async {
        let rounds = rounds_of(1).await;
        let shown = MAX_LIMITED_DOWNLOADS;
        assert_eq!(rounds_of(shown).await, rounds.saturating_mul(shown));
    });
}

/// Fails "a", and then `rounds` rounds of it.
async fn fail_rounds(scene: &Scene, rounds: usize) {
    scene.server.turn(Mode::Overloaded);
    scene.fails("a").await;
    for _ in 0..rounds {
        scene.wait_of("a").await;
        scene.fails("a").await;
    }
}

/// Fails "a" and answers how long it waits then.
async fn next_wait(scene: &Scene) -> Duration {
    scene.server.turn(Mode::Overloaded);
    scene.fails("a").await;
    scene.wait_of("a").await
}

async fn answered_round() {
    let scene = scene(Mode::Overloaded);
    fail_rounds(&scene, 3).await;
    scene.wait_of("a").await;
    let grown = next_wait(&scene).await;
    scene.server.turn(Mode::Refusing);
    scene.refused("a").await;
    // The next outage starts as if there had been none.
    let waits = [grown, next_wait(&scene).await, next_wait(&scene).await];
    assert_eq!(waits, [ROUND_PAUSES[3], BACK, ROUND_PAUSES[0]]);
}

#[test]
fn a_round_that_succeeds_ends_the_pauses() {
    run(answered_round());
}

async fn long_quiet() {
    let scene = scene(Mode::Overloaded);
    fail_rounds(&scene, 4).await;
    scene.server.turn(Mode::SlowImages);
    sleep(FORGOTTEN_AFTER).await;
    assert_eq!(scene.wait_of("a").await, Duration::ZERO);
    fail_rounds(&scene, 0).await;
    assert_eq!(scene.wait_of("a").await, ROUND_PAUSES[0]);
}

#[test]
fn rounds_that_failed_long_ago_put_nothing_off() {
    run(long_quiet());
}

async fn mixed_round() {
    let scene = scene(Mode::Overloaded);
    fail_rounds(&scene, 1).await;
    scene.fails("b").await;
    // Both are let into one round.
    scene.wait_of("a").await;
    scene.wait_of("b").await;
    scene.server.turn(Mode::Refusing);
    scene.refused("b").await;
    assert_eq!(next_wait(&scene).await, ROUND_PAUSES[1]);
}

#[test]
fn a_round_that_lost_the_server_has_failed_whatever_was_answered() {
    run(mixed_round());
}

async fn new_network() {
    let scene = scene(Mode::SlowImages);
    scene.fails("a").await;
    let before = scene.again("a").await;
    scene.change_network();
    let changed = scene.again("a").await;
    scene.fails("a").await;
    // Once per change.
    let answers = [before, changed, scene.again("a").await];
    assert_eq!(answers, [None, Some(true), None]);
    assert_eq!(scene.server.asked(), 2);
}

#[test]
fn a_change_of_network_is_a_reason_to_ask_again_once() {
    run(new_network());
}

async fn change_meanwhile() {
    let scene = scene(Mode::SlowImages);
    let (asked, ()) = tokio::join!(scene.ask("a"), async {
        sleep(Duration::from_secs(1)).await;
        scene.change_network();
    });
    asked.expect_err("slow");
    assert_eq!(scene.again("a").await, Some(true));
}

#[test]
fn a_change_of_network_that_breaks_the_request_counts() {
    run(change_meanwhile());
}

async fn refused_and_new_network() {
    let scene = scene(Mode::Refusing);
    scene.ask("a").await.expect_err("refused");
    scene.change_network();
    assert_eq!(scene.again("a").await, Some(false));
}

#[test]
fn a_refused_image_is_not_asked_again_on_another_network() {
    run(refused_and_new_network());
}

async fn network_without_the_server() {
    let scene = scene(Mode::SlowImages);
    scene.ask("a").await.expect_err("slow");
    scene.server.turn(Mode::Away);
    scene.change_network();
    assert_eq!(scene.again("a").await, None);
    scene.server.turn(Mode::Answering);
    assert_eq!(scene.again("a").await, Some(true));
}

#[test]
fn a_new_network_on_which_the_server_is_away_waits_for_the_server() {
    run(network_without_the_server());
}

async fn hopping() {
    let scene = scene(Mode::SlowImages);
    let shown = tokio::spawn(scene.tile(image("a")));
    // Ten minutes.
    for _ in 0..120 {
        sleep(Duration::from_secs(5)).await;
        scene.change_network();
    }
    shown.abort();
    // The first request, the first change and one round after each pause that fits.
    assert_eq!(scene.server.asked(), 7);
}

#[test]
fn a_phone_that_hops_between_networks_makes_no_loop() {
    run(hopping());
}

async fn second_slot() {
    let scene = scene(Mode::SlowImages);
    scene.ask("a").await.expect_err("slow");
    let waiting = scene.again("a");
    let (again, ()) = tokio::join!(waiting, async {
        sleep(Duration::from_secs(1)).await;
        scene.server.turn(Mode::Answering);
        scene.ask("a").await.expect("the second slot");
        // Later than the second slot, as the wait of the first starts after its failure.
        assert_eq!(scene.again("a").await, Some(true));
    });
    assert_eq!(again, Some(true));
    assert_eq!(scene.ask("a").await, Ok(()));
    assert_eq!(scene.server.asked(), 2);
}

#[test]
fn a_slot_shows_the_file_that_another_slot_of_the_image_loaded() {
    run(second_slot());
}

/// The images `names` fail, all asked for at once.
async fn all_fail(scene: &Scene, names: impl Iterator<Item = String>) {
    let mut all = JoinSet::new();
    names.for_each(|name| drop(all.spawn(loads(Arc::clone(&scene.images), name))));
    assert!(!all.join_all().await.contains(&true));
}

async fn many_failures() {
    let scene = scene(Mode::Away);
    scene.fails("waited").await;
    let images = Arc::clone(&scene.images);
    let waited = tokio::spawn(async move { images.may_ask_again(image("waited")).await });
    scene.fails("oldest").await;
    all_fail(&scene, (0..MAX_UNANSWERED).map(|number| number.to_string())).await;
    assert_eq!(scene.again("oldest").await, Some(false));
    scene.server.turn(Mode::Answering);
    assert!(waited.await.expect("the one waited for"));
}

#[test]
fn only_so_many_failed_images_are_remembered_and_the_one_on_screen_is_kept() {
    run(many_failures());
}

impl Scene {
    /// Shows `shown` images of the other host, which gives no answer while the server may.
    fn show_elsewhere(&self, shown: usize) -> JoinSet<()> {
        *self.server.elsewhere.lock().expect("elsewhere") = Some(Mode::SlowImages);
        let mut tiles = JoinSet::new();
        let names = (0..shown).map(|number| image_elsewhere(&number.to_string()));
        names.for_each(|image| drop(tiles.spawn(self.tile(image))));
        tiles
    }
}

async fn host_that_is_down() {
    let scene = scene(Mode::Away);
    scene.fails("a").await;
    let _tiles = scene.show_elsewhere(12);
    sleep(Duration::from_secs(20)).await;
    scene.server.turn(Mode::Answering);
    scene.wait_of("a").await;
    // The images of the other host are asked again now, and hold their own places.
    sleep(Duration::from_secs(1)).await;
    let before = Instant::now();
    assert_eq!(scene.ask("a").await, Ok(()));
    assert_eq!(before.elapsed(), SLOW);
}

#[test]
fn a_host_that_is_down_holds_no_place_of_the_server() {
    run(host_that_is_down());
}

async fn rounds_elsewhere() {
    let scene = scene(Mode::Answering);
    let _tiles = scene.show_elsewhere(1);
    sleep(SLOW.saturating_mul(2)).await;
    for _ in 0..4 {
        scene.change_network();
        sleep(Duration::from_secs(60)).await;
    }
    scene.server.turn(Mode::SlowImages);
    scene.fails("a").await;
    scene.change_network();
    assert_eq!(scene.wait_of("a").await, Duration::ZERO);
}

#[test]
fn the_failures_of_another_host_put_no_cover_off() {
    run(rounds_elsewhere());
}

/// One outage of a minute, in which the cover `name` fails: how long it waits after the server
/// is there again.
async fn outage(scene: &Scene, name: &str) -> Duration {
    scene.server.turn(Mode::Away);
    scene.fails(name).await;
    scene.server.turn(Mode::OneDead);
    scene.http.set_reachability(Reachability::Reachable);
    let wait = scene.wait_of(name).await;
    assert_eq!(scene.ask(name).await, Ok(()));
    sleep(Duration::from_secs(40)).await;
    wait
}

async fn dead_image() {
    let scene = scene(Mode::OneDead);
    let _dead = tokio::spawn(scene.tile(image("dead")));
    sleep(Duration::from_secs(30)).await;
    let mut waits = Vec::new();
    for number in 0..15 {
        waits.push(outage(&scene, &number.to_string()).await);
    }
    assert_eq!(waits, [Duration::ZERO; 15]);
    let dead = scene.http.recorded().into_iter();
    let dead = dead.filter(|sent| sent.url.path() == DEAD).count();
    // The first request, one at once, and one after each pause of its own that fits.
    assert!((4..=8).contains(&dead), "{dead} requests");
}

#[test]
fn an_image_that_never_answers_puts_off_itself_and_no_healthy_cover() {
    run(dead_image());
}

async fn stored_in_the_pause() {
    let scene = scene(Mode::Overloaded);
    fail_rounds(&scene, 4).await;
    let start = Instant::now();
    let (again, ()) = tokio::join!(scene.again("a"), async {
        // The server is there again, and the first slot waits out the pause of 80 s.
        sleep(Duration::from_secs(20)).await;
        scene.server.turn(Mode::Answering);
        scene.ask("a").await.expect("the second slot");
    });
    assert_eq!(again, Some(true));
    assert_eq!(start.elapsed(), Duration::from_secs(30));
}

#[test]
fn a_slot_in_the_pause_shows_the_file_that_another_slot_loaded() {
    run(stored_in_the_pause());
}

async fn next_user_waits_for_nothing() {
    let scene = scene(Mode::Overloaded);
    fail_rounds(&scene, 4).await;
    (scene.sign_out)();
    // The server is there again before the first request of the next user ends.
    assert_eq!(next_wait(&scene).await, Duration::ZERO);
}

#[test]
fn the_pauses_of_a_user_are_not_those_of_the_next() {
    run(next_user_waits_for_nothing());
}

async fn all_waited_for() {
    let scene = scene(Mode::Away);
    let mut tiles = JoinSet::new();
    for number in 0..MAX_UNANSWERED {
        tiles.spawn(scene.tile(image(&number.to_string())));
    }
    sleep(SLOW.saturating_mul(2)).await;
    scene.fails("newest").await;
    scene.server.turn(Mode::Answering);
    assert_eq!(scene.again("newest").await, Some(true));
}

#[test]
fn the_newest_failure_is_kept_when_every_other_is_waited_for() {
    run(all_waited_for());
}

async fn newcomer() {
    let scene = scene(Mode::Overloaded);
    fail_rounds(&scene, 3).await;
    // It failed only once itself, and that took a part of the pause of the round.
    scene.fails("b").await;
    assert_eq!(
        scene.wait_of("b").await,
        ROUND_PAUSES[2].saturating_sub(SLOW)
    );
}

#[test]
fn an_overloaded_server_puts_off_the_images_that_just_failed_too() {
    run(newcomer());
}

fn page(name: &str) -> PageResource {
    PageResource {
        resource_id: name.to_owned(),
        source: format!("/image/{name}"),
        pace: Pace::Free,
    }
}

impl Scene {
    /// Whether the page may be asked for again, or `None` when nothing is said for [`LONG`].
    async fn page_again(&self, name: &str) -> Option<bool> {
        let wait = self.images.may_ask_page_again(page(name));
        timeout(LONG, wait).await.ok()
    }
}

/// A page whose request got no answer, and one refused because the server was known to be away.
async fn pages_after_the_reconnection() {
    let scene = scene(Mode::Away);
    scene.fails_away("a").await;
    scene.fails_away("b").await;
    scene.still_waits("a").await;
    scene.still_waits("b").await;

    scene.server.turn(Mode::Answering);
    scene.http.set_reachability(Reachability::Reachable);

    scene.is_let_and_loads("a").await;
    scene.is_let_and_loads("b").await;
}

impl Scene {
    async fn fails_away(&self, name: &str) {
        let answer = self.images.page(page(name)).await;
        assert_eq!(answer.map(drop), Err(ImageError::Unreachable));
    }

    async fn still_waits(&self, name: &str) {
        assert_eq!(self.page_again(name).await, None);
    }

    async fn is_let_and_loads(&self, name: &str) {
        assert_eq!(self.page_again(name).await, Some(true));
        assert!(self.images.page(page(name)).await.is_ok());
    }
}

#[test]
fn a_page_that_got_no_answer_is_asked_again_after_the_reconnection() {
    run(pages_after_the_reconnection());
}

async fn refused_page() {
    let scene = scene(Mode::Refusing);
    assert!(scene.images.page(page("a")).await.is_err());
    assert_eq!(scene.page_again("a").await, Some(false));
}

#[test]
fn a_refused_page_is_not_asked_again() {
    run(refused_page());
}
