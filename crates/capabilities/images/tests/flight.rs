//! Shared downloads and their cancel, over the scripted transport.

#![cfg(test)]

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use bytes::Bytes;
use gatuno_core::ServerOrigin;
use gatuno_http::{Config, Http, Reachability, ReplyFuture, WireResponse};
use gatuno_images::{ImageResource, Images};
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
        Ok(WireResponse {
            status: StatusCode::OK,
            headers: HeaderMap::from_iter([(CONTENT_TYPE, HeaderValue::from_static("image/png"))]),
            body: Bytes::from_static(b"png"),
        })
    })
}

fn images(directory: &TempDir, server: &Arc<Server>) -> Arc<Images> {
    let origin = ServerOrigin::new("https://gatuno.example").expect("origin");
    let session = signed_in_session(&origin).expect("session");
    let config = Config::new(session, Some(origin), "device-1");
    let seen = Arc::clone(server);
    let http = Http::with_reachability(config, Reachability::Reachable, move |_| {
        answer(Arc::clone(&seen))
    });
    let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
    Arc::new(Images::build(directory.path(), database, Arc::new(http)))
}

type Asked = JoinHandle<bool>;

fn ask(images: &Arc<Images>) -> Asked {
    let images = Arc::clone(images);
    let source = "/a.png".to_owned();
    tokio::spawn(async move { images.path(ImageResource::Url { source }).await.is_ok() })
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
