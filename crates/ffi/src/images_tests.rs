//! Tests of the `images` bindings.

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{ErrorCode, ServerOrigin};
use gatuno_http::{
    Config, Http, Reachability, ReplyFuture, SentRequest, TransportFailure, WireResponse,
};
use gatuno_session::{Owner, Secret, SecretId, SecretStore, SecretStoreError, Session, TestAuth};
use gatuno_store::{Database, Migrations};
use http::{HeaderMap, StatusCode};
use tempfile::TempDir;
use tokio::runtime::{Builder, Runtime};

use super::{ImageError, ImageResource, Images};
use crate::gate::Gate;

/// Answers every request with a failed connection, unless it asks for `/a.png`.
fn png(sent: &SentRequest) -> ReplyFuture {
    let reply = if sent.url.path() == "/a.png" {
        Ok(WireResponse {
            status: StatusCode::OK,
            headers: HeaderMap::new(),
            body: Bytes::from_static(b"\x89PNG\r\n\x1a\npixels"),
        })
    } else {
        Err(TransportFailure::Offline)
    };
    Box::pin(async move { reply })
}

/// A secret store with nothing in it.
#[derive(Debug)]
struct Empty;

impl SecretStore for Empty {
    fn read(&self, _: &SecretId) -> Result<Option<Secret>, SecretStoreError> {
        Ok(None)
    }
    fn write(&self, _: &SecretId, _: &Secret) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn delete(&self, _: &SecretId) -> Result<(), SecretStoreError> {
        Ok(())
    }
    fn clear_owner(&self, _: Owner) -> Result<(), SecretStoreError> {
        Ok(())
    }
}

fn runtime() -> Runtime {
    Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap()
}

/// A runtime whose clock jumps to the next timer.
fn paused() -> Runtime {
    Builder::new_current_thread()
        .enable_time()
        .start_paused(true)
        .build()
        .unwrap()
}

fn images(runtime: &Runtime, directory: &TempDir, gate: Gate) -> Images {
    let _context = runtime.enter();
    let origin = ServerOrigin::new("https://gatuno.example").unwrap();
    let secrets = Arc::new(Empty);
    let session = Session::with_auth_state(secrets, origin.clone(), &TestAuth::SignedOut).unwrap();
    let config = Config::new(Arc::new(session), Some(origin.into()), "device-1");
    let http = Http::with_reachability(config, Reachability::Reachable, |sent| png(&sent));
    let database = Database::open_in_memory(&[gatuno_images::Images::set()]).unwrap();
    let database = Arc::new(database);
    let directories = gatuno_images::Directories {
        covers: directory.path().join("covers"),
        pages: directory.path().join("pages"),
    };
    let inner = gatuno_images::Images::build(directories, database, Arc::new(http));
    Images::over(gate, Arc::new(inner))
}

fn avatar() -> ImageResource {
    ImageResource::Url {
        source: "/a.png".to_owned(),
    }
}

#[test]
fn the_path_request_answers_a_file_of_the_cover_directory() {
    let (runtime, directory) = (runtime(), TempDir::new().unwrap());
    let gate = Gate::new(runtime.handle().clone());
    let images = images(&runtime, &directory, gate.clone());
    let path = runtime.block_on(images.path(avatar())).unwrap();
    assert!(std::path::Path::new(&path).starts_with(directory.path()));
    let offline = ImageResource::Url {
        source: "/b.png".to_owned(),
    };
    assert_eq!(
        runtime.block_on(images.path(offline)),
        Err(ImageError::Unreachable)
    );
    gate.refuse(ErrorCode::ChangingServer);
    assert_eq!(
        runtime.block_on(images.path(avatar())),
        Err(ImageError::Refused {
            code: ErrorCode::ChangingServer
        })
    );
}

#[test]
fn only_an_unanswered_image_waits_to_be_asked_again_and_a_refusing_core_starts_no_wait() {
    let (runtime, directory) = (paused(), TempDir::new().unwrap());
    let gate = Gate::new(runtime.handle().clone());
    let images = images(&runtime, &directory, gate.clone());
    // Asked for by nobody, so not unanswered.
    assert!(!runtime.block_on(images.may_ask_again(avatar())));
    let offline = ImageResource::Url {
        source: "/b.png".to_owned(),
    };
    runtime.block_on(images.path(offline.clone())).unwrap_err();
    let wait = images.may_ask_again(offline.clone());
    let wait = async { tokio::time::timeout(Duration::from_secs(3600), wait).await };
    assert!(runtime.block_on(wait).is_err());
    gate.refuse(ErrorCode::ChangingServer);
    assert!(!runtime.block_on(images.may_ask_again(offline)));
}

#[test]
fn each_failure_maps_to_its_own_typed_error() {
    use gatuno_images::ImageError as Inner;
    let mapped = [
        Inner::TooLarge,
        Inner::NotAnImage,
        Inner::Unreachable,
        Inner::Miss,
    ]
    .map(ImageError::from);
    assert_eq!(
        mapped,
        [
            ImageError::TooLarge,
            ImageError::NotAnImage,
            ImageError::Unreachable,
            ImageError::Miss,
        ]
    );
}
