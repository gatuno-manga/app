//! Shared downloads and their cancel, over the scripted transport.

#![cfg(test)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bytes::Bytes;
use gatuno_core::ServerOrigin;
use gatuno_http::{Config, Http, Reachability, ReplyFuture, SentRequest, WireResponse};
use gatuno_images::{Directories, ImageError, ImageResource, Images, Pace, PageResource};
use gatuno_store::Migrations;
use gatuno_testkit::{block_on_paused, in_memory_store, signed_in_session};
use http::header::CONTENT_TYPE;
use http::{HeaderMap, HeaderValue, StatusCode};
use tempfile::TempDir;
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// What the scripted server has seen.
#[derive(Default)]
struct Server {
    started: AtomicUsize,
    stopped: AtomicUsize,
    release: Notify,
}

/// Counts a download that ends, answered or dropped.
struct Ending(Arc<Server>);

impl Drop for Ending {
    fn drop(&mut self) {
        self.0.stopped.fetch_add(1, Ordering::SeqCst);
    }
}

fn answer(server: Arc<Server>) -> ReplyFuture {
    server.started.fetch_add(1, Ordering::SeqCst);
    Box::pin(async move {
        let _ending = Ending(Arc::clone(&server));
        server.release.notified().await;
        Ok(png(Bytes::from_static(b"png")))
    })
}

fn scripted(
    directory: &TempDir,
    script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
) -> Arc<Images> {
    signed_in(directory, script).0
}

/// The images, and what ends the session as a sign-out does.
fn signed_in(
    directory: &TempDir,
    script: impl Fn(SentRequest) -> ReplyFuture + Send + Sync + 'static,
) -> (Arc<Images>, impl Fn()) {
    let origin = ServerOrigin::new("https://gatuno.example").expect("origin");
    let session = signed_in_session(&origin).expect("session");
    let config = Config::new(Arc::clone(&session), Some(origin.into()), "device-1");
    let http = Http::with_reachability(config, Reachability::Reachable, script);
    let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
    let directories = Directories {
        covers: directory.path().to_path_buf(),
        pages: directory.path().join("pages"),
    };
    let images = Images::build(directories, database, Arc::new(http));
    (Arc::new(images), move || drop(session.detach()))
}

fn images(directory: &TempDir, server: &Arc<Server>) -> Arc<Images> {
    let seen = Arc::clone(server);
    scripted(directory, move |_| answer(Arc::clone(&seen)))
}

fn png(body: Bytes) -> WireResponse {
    let typed = (CONTENT_TYPE, HeaderValue::from_static("image/png"));
    WireResponse {
        status: StatusCode::OK,
        headers: HeaderMap::from_iter([typed]),
        body,
    }
}

fn whole(body: Bytes) -> ReplyFuture {
    let reply = Ok(png(body));
    Box::pin(async move { reply })
}

type Asked = JoinHandle<bool>;

fn ask(images: &Arc<Images>) -> Asked {
    let images = Arc::clone(images);
    let source = "/a.png".to_owned();
    tokio::spawn(async move { images.path(ImageResource::Url { source }).await.is_ok() })
}

fn ask_page(images: &Arc<Images>) -> Asked {
    let images = Arc::clone(images);
    let page = PageResource {
        resource_id: "page".to_owned(),
        source: "/a.png".to_owned(),
        pace: Pace::Free,
    };
    tokio::spawn(async move { images.page(page).await.is_ok() })
}

/// Lets every ready task run.
async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

fn count(value: &AtomicUsize) -> usize {
    value.load(Ordering::SeqCst)
}

/// The downloads started and ended.
fn seen(server: &Server) -> (usize, usize) {
    (count(&server.started), count(&server.stopped))
}

fn files(directory: &TempDir) -> usize {
    std::fs::read_dir(directory.path()).map_or(0, Iterator::count)
}

/// Which of two callers of one image is cancelled.
#[derive(Clone, Copy)]
enum Cancelled {
    First,
    Second,
}

async fn two_callers(images: &Arc<Images>, cancelled: Cancelled) -> (Asked, Asked) {
    let first = ask(images);
    settle().await;
    let second = ask(images);
    settle().await;
    match cancelled {
        Cancelled::First => (first, second),
        Cancelled::Second => (second, first),
    }
}

async fn one_of_two_cancels(which: Cancelled) {
    let (directory, server) = (TempDir::new().expect("directory"), Arc::default());
    let images = images(&directory, &server);
    let (cancelled, waiting) = two_callers(&images, which).await;
    cancelled.abort();
    settle().await;
    assert_eq!(seen(&server), (1, 0));
    server.release.notify_one();
    assert!(waiting.await.expect("waiting caller"));
    assert_eq!((count(&server.started), files(&directory)), (1, 1));
}

#[test]
fn cancelling_one_caller_leaves_the_download_to_the_other() {
    block_on_paused(async {
        one_of_two_cancels(Cancelled::First).await;
        one_of_two_cancels(Cancelled::Second).await;
    })
    .expect("runtime");
}

#[test]
fn the_last_caller_leaving_stops_the_download_and_leaves_nothing() {
    block_on_paused(async {
        let (directory, server) = (TempDir::new().expect("directory"), Arc::default());
        let images = images(&directory, &server);
        let (first, second) = (ask(&images), ask(&images));
        settle().await;
        first.abort();
        second.abort();
        settle().await;
        assert_eq!(seen(&server), (1, 1));
        assert_eq!(files(&directory), 0);
        let again = ask(&images);
        settle().await;
        assert_eq!(count(&server.started), 2);
        server.release.notify_one();
        assert!(again.await.expect("new download"));
    })
    .expect("runtime");
}

/// The error of a response of one byte over the limit, with no `Content-Length`.
async fn over_size_with_no_length() -> Option<ImageError> {
    let directory = TempDir::new().expect("directory");
    let limit = usize::try_from(gatuno_images::MAX_FILE_BYTES).expect("usize");
    let body = Bytes::from(vec![0; limit.saturating_add(1)]);
    let images = scripted(&directory, move |_| whole(body.clone()));
    let source = "/a.png".to_owned();
    let answer = images.path(ImageResource::Url { source }).await;
    assert_eq!(files(&directory), 0);
    answer.err()
}

#[test]
fn an_over_size_response_with_no_length_is_too_large_and_not_stored() {
    block_on_paused(async {
        assert_eq!(over_size_with_no_length().await, Some(ImageError::TooLarge));
    })
    .expect("runtime");
}

async fn next_user(ask: fn(&Arc<Images>) -> Asked) {
    let (directory, server) = (TempDir::new().expect("directory"), Arc::<Server>::default());
    let seen = Arc::clone(&server);
    let (images, sign_out) = signed_in(&directory, move |_| answer(Arc::clone(&seen)));
    let previous = ask(&images);
    settle().await;
    sign_out();
    let next = ask(&images);
    settle().await;
    assert_eq!(self::seen(&server), (2, 0));
    server.release.notify_waiters();
    assert!(!previous.await.expect("previous user"));
    assert!(next.await.expect("next user"));
}

#[test]
fn a_user_who_signs_in_does_not_join_the_download_of_the_one_before() {
    block_on_paused(async {
        next_user(ask).await;
        next_user(ask_page).await;
    })
    .expect("runtime");
}
