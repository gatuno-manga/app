//! When an image that got no answer may be asked for again, over the scripted transport (#865).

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
use gatuno_images::{Directories, ImageError, ImageResource, Images, MAX_LIMITED_DOWNLOADS};
use gatuno_store::Migrations;
use gatuno_testkit::{block_on_paused, in_memory_store, signed_in_session};
use http::{HeaderMap, StatusCode};
use tempfile::TempDir;
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

/// Longer than every probe and stable period of the monitor. The clock of the tests is paused.
const LONG: Duration = Duration::from_secs(3600);

/// How long a request for an image takes.
const SLOW: Duration = Duration::from_secs(10);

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
    /// It answers, but images are gone.
    Refusing,
    /// It answers, but images are texts.
    NoImages,
}

/// The scripted server and what it saw.
struct Server {
    mode: Mutex<Mode>,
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

    fn asked(&self) -> usize {
        self.asked.load(Ordering::SeqCst)
    }
}

/// Counts a request that runs until it is answered or dropped.
struct Running(Arc<Server>);

impl Running {
    fn new(server: Arc<Server>) -> Self {
        server.asked.fetch_add(1, Ordering::SeqCst);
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
        Mode::SlowImages => Err(TransportFailure::Transient),
        Mode::Refusing => Ok(reply(StatusCode::NOT_FOUND, b"")),
        Mode::NoImages => Ok(reply(StatusCode::OK, b"a text")),
        Mode::Answering | Mode::Away | Mode::Gateway => health_answer(mode),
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
async fn serve_image(server: Arc<Server>) -> Result<WireResponse, TransportFailure> {
    let _running = Running::new(Arc::clone(&server));
    sleep(SLOW).await;
    image_answer(server.mode())
}

fn serve(server: &Arc<Server>, sent: &SentRequest) -> ReplyFuture {
    if sent.url.path().starts_with("/image") {
        return Box::pin(serve_image(Arc::clone(server)));
    }
    Box::pin(std::future::ready(health_answer(server.mode())))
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
    let script = move |sent: SentRequest| serve(&seen, &sent);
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
    assert_eq!(scene.again("a").await, Some(false));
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
        source: "https://elsewhere.example/image/a".to_owned(),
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
    let host = Some("elsewhere.example");
    let mut sent = sent.iter().filter(|sent| sent.url.host_str() == host);
    assert!(sent.all(has_no_credential));
}

#[test]
fn an_image_of_another_host_waits_for_the_server_and_carries_no_credential() {
    run(other_host());
}
