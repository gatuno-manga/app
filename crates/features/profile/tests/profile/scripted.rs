//! Scripted ports: an upload that reads its file for as long as the test wants and holds bytes
//! the test can watch.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::Duration;

use gatuno_account::{ImageKind, ProfileState, UploadError};
use gatuno_core::UserId;
use gatuno_profile::domain::{
    Admission, PortFuture, Profiles, Reach, Refreshed, ServerReach, UploadStatus, Users, Watcher,
    Watching,
};
use gatuno_profile::{Ports, Screen};
use gatuno_testkit::block_on_paused;
use tokio::runtime::Handle;
use tokio::sync::{Semaphore, watch};

use super::rig::{ANA, BRUNO, LIMIT, quiet, real};

/// A value the test sets and a port watches.
#[derive(Debug)]
struct Knob<T>(watch::Sender<T>);

#[derive(Debug)]
struct Watched<T>(watch::Receiver<T>);

impl<T: Clone + Send + Sync + std::fmt::Debug> Watching<T> for Watched<T> {
    fn current(&self) -> T {
        self.0.borrow().clone()
    }

    fn changed(&mut self) -> PortFuture<'_, Option<T>> {
        Box::pin(next(&mut self.0))
    }
}

async fn next<T: Clone + Send + Sync>(receiver: &mut watch::Receiver<T>) -> Option<T> {
    receiver.changed().await.ok()?;
    Some(receiver.borrow_and_update().clone())
}

impl Users for Knob<Option<UserId>> {
    fn current(&self) -> Option<UserId> {
        self.0.borrow().clone()
    }

    fn watch(&self) -> Watcher<Option<UserId>> {
        Box::new(Watched(self.0.subscribe()))
    }
}

impl ServerReach for Knob<Reach> {
    fn watch(&self) -> Watcher<Reach> {
        Box::new(Watched(self.0.subscribe()))
    }
}

/// The uploads: each reads its bytes until the test lets it, then counts as sent.
#[derive(Debug)]
struct Uploads {
    profile: watch::Sender<ProfileState>,
    bytes: Mutex<Weak<Vec<u8>>>,
    read: Semaphore,
    sent: AtomicUsize,
}

impl Uploads {
    async fn send(&self) -> Result<(), UploadError> {
        let bytes = Arc::new(vec![0; 16]);
        *self.bytes.lock().unwrap_or_else(PoisonError::into_inner) = Arc::downgrade(&bytes);
        self.read.acquire().await.expect("open").forget();
        self.sent.fetch_add(bytes.len().min(1), Ordering::AcqRel);
        Ok(())
    }

    /// How many hold the bytes of the last upload.
    fn holders(&self) -> usize {
        let bytes = self.bytes.lock().unwrap_or_else(PoisonError::into_inner);
        bytes.strong_count()
    }
}

impl Profiles for Uploads {
    fn current(&self) -> ProfileState {
        self.profile.borrow().clone()
    }

    fn watch(&self) -> Watcher<ProfileState> {
        Box::new(Watched(self.profile.subscribe()))
    }

    fn refresh(&self) -> PortFuture<'_, Refreshed> {
        Box::pin(std::future::ready(Refreshed::Settled))
    }

    fn upload<'port>(
        &'port self,
        _kind: ImageKind,
        _path: &'port Path,
    ) -> PortFuture<'port, Result<(), UploadError>> {
        Box::pin(self.send())
    }
}

fn user(text: &str) -> UserId {
    UserId::new(text).expect("id")
}

/// A page of Ana whose avatar upload reads its bytes.
async fn reading() -> (Arc<Uploads>, Arc<Knob<Option<UserId>>>, Screen) {
    let uploads = Arc::new(Uploads {
        profile: watch::Sender::new(ProfileState::Guest),
        bytes: Mutex::default(),
        read: Semaphore::new(0),
        sent: AtomicUsize::new(0),
    });
    let users = Arc::new(Knob(watch::Sender::new(Some(user(ANA)))));
    let profiles: Arc<dyn Profiles> = uploads.clone();
    let signed: Arc<dyn Users> = users.clone();
    let ports = Ports {
        profiles,
        users: signed,
        server: Arc::new(Knob(watch::Sender::new(Reach::Reachable))),
    };
    let screen = Screen::open(&ports, &Handle::current());
    let started = screen.upload(ImageKind::Avatar, "picked.jpg".into());
    assert!(matches!(started, Admission::Started(_)));
    holders(&uploads, 1).await;
    (uploads, users, screen)
}

/// Waits until `count` hold the bytes.
async fn holders(uploads: &Uploads, count: usize) {
    let reached = tokio::time::timeout(LIMIT, held_by(uploads, count));
    reached.await.expect("reached");
}

async fn held_by(uploads: &Uploads, count: usize) {
    while uploads.holders() != count {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
}

#[test]
fn closing_or_dropping_the_screen_frees_the_bytes_of_its_upload() {
    real(async {
        let (uploads, _users, screen) = reading().await;
        screen.close();
        holders(&uploads, 0).await;
        let (uploads, _users, screen) = reading().await;
        drop(screen);
        holders(&uploads, 0).await;
    });
}

#[test]
fn an_image_picked_by_one_user_is_not_sent_for_the_next() {
    real(async {
        let (uploads, users, screen) = reading().await;
        // The file is read and the user changes, both before the upload runs on.
        users.0.send_replace(Some(user(BRUNO)));
        uploads.read.add_permits(1);
        holders(&uploads, 0).await;
        quiet().await;
        assert_eq!(uploads.sent.load(Ordering::Acquire), 0);
        assert_eq!(screen.state().avatar_upload, UploadStatus::Idle);
        assert_eq!(screen.state().failure, None);
    });
}

/// A profile whose every refresh is refused for too many requests.
#[derive(Debug)]
struct Refused {
    profile: watch::Sender<ProfileState>,
    asked: AtomicUsize,
}

impl Profiles for Refused {
    fn current(&self) -> ProfileState {
        self.profile.borrow().clone()
    }

    fn watch(&self) -> Watcher<ProfileState> {
        Box::new(Watched(self.profile.subscribe()))
    }

    fn refresh(&self) -> PortFuture<'_, Refreshed> {
        self.asked.fetch_add(1, Ordering::AcqRel);
        Box::pin(std::future::ready(Refreshed::Limited))
    }

    fn upload<'port>(
        &'port self,
        _kind: ImageKind,
        _path: &'port Path,
    ) -> PortFuture<'port, Result<(), UploadError>> {
        Box::pin(std::future::ready(Ok(())))
    }
}

/// How often a page has asked after each wait.
async fn asked_of_a_refusing_server() -> [usize; 3] {
    let refused = Arc::new(Refused {
        profile: watch::Sender::new(ProfileState::Guest),
        asked: AtomicUsize::new(0),
    });
    let profiles: Arc<dyn Profiles> = refused.clone();
    let ports = Ports {
        profiles,
        users: Arc::new(Knob(watch::Sender::new(Some(user(ANA))))),
        server: Arc::new(Knob(watch::Sender::new(Reach::Reachable))),
    };
    let screen = Screen::open(&ports, &Handle::current());
    let mut asked = [0; 3];
    for (seen, wait) in asked.iter_mut().zip([59, 2, 600]) {
        tokio::time::sleep(Duration::from_secs(wait)).await;
        *seen = refused.asked.load(Ordering::Acquire);
    }
    drop(screen);
    asked
}

#[test]
fn a_refresh_refused_for_too_many_requests_is_tried_once_more_after_a_minute() {
    let asked = block_on_paused(asked_of_a_refusing_server()).expect("runtime");
    assert_eq!(asked, [1, 2, 2]);
}
