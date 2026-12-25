//! What a failed image of a text chapter logs (#785). This file is its own test binary with one
//! test: another thread that reaches a log call first, with no subscriber, would hide it.

#![cfg(test)]

use std::path::Path;
use std::sync::Arc;

use gatuno_core::{ChapterId, ServerAddress};
use gatuno_http::{Config, Http};
use gatuno_images::{Directories, Images};
use gatuno_logging::test_support::capture;
use gatuno_reader::adapters::{DiskPages, ServerAddresses};
use gatuno_reader::domain::{ImageAddresses, ImageSource, PageFailure, PageFiles};
use gatuno_store::Migrations;
use gatuno_testkit::{HttpMock, block_on, in_memory_store, signed_in_session};
use tempfile::TempDir;

/// The page cache and the addresses of a client signed in on `api`, in `root`.
fn parts(api: &HttpMock, root: &Path) -> (DiskPages, ServerAddresses) {
    let address = ServerAddress::new(&api.uri()).expect("address");
    let session = signed_in_session(address.origin()).expect("session");
    let config = Config::new(session, Some(address), "device-1");
    let http = Arc::new(Http::build(config).expect("client"));
    let directories = Directories {
        covers: root.join("covers"),
        pages: root.join("pages"),
    };
    let database = Arc::new(in_memory_store(&[Images::set()]).expect("store"));
    let images = Images::build(directories, database, Arc::clone(&http));
    (DiskPages::new(Arc::new(images)), ServerAddresses::new(http))
}

async fn failure(
    (pages, addresses): &(DiskPages, ServerAddresses),
    reference: &str,
) -> PageFailure {
    let chapter = ChapterId::new("c0000000-0000-4000-8000-000000000001").expect("id");
    let source = ImageSource::new(reference).expect("source");
    let request = addresses.address(&chapter, &source).expect("url");
    pages.fetch(&request).await.expect_err("no image")
}

/// Asks for one image the server does not have and one on a host that does not answer.
async fn failing_images(root: &Path) {
    let api = HttpMock::start().await;
    let parts = parts(&api, root);
    let gone = failure(&parts, "private.png?sig=private").await;
    assert_eq!(gone, PageFailure::Miss);
    let silent = failure(&parts, "http://127.0.0.1:1/private.png?sig=private").await;
    assert_eq!(silent, PageFailure::Unreachable);
}

#[test]
fn a_failed_image_logs_neither_its_url_nor_the_credentials() {
    let (logs, root) = (TempDir::new().expect("dir"), TempDir::new().expect("dir"));
    let run = || block_on(failing_images(root.path())).expect("runtime");
    let ((), lines) = capture(logs.path(), 1 << 20, run);
    assert!(
        lines.iter().any(|line| line.contains("image not fetched")),
        "the failure is logged: {lines:?}"
    );
    let all = lines.join("\n");
    for secret in ["private", "sid=abc", "Bearer", "device-1"] {
        assert!(!all.contains(secret), "{all}");
    }
}
