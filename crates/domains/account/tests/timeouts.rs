//! The timeouts of an upload (`USER-C10`), on the paused-time runner with the scripted
//! transport of `gatuno-http`: the fixtures are not used under paused time.

#![cfg(test)]

use std::sync::Arc;
use std::time::Duration;

use gatuno_account::{Account, ImageKind, UploadError, Wiring};
use gatuno_core::{ServerAddress, UserId};
use gatuno_http::{Config, Http, Reachability, SentRequest};
use gatuno_session::{Session, TestAuth};
use gatuno_store::Migrations;
use gatuno_testkit::time::{Instant, timeout};
use gatuno_testkit::{FakeSecretStore, block_on_paused, in_memory_store};
use tempfile::TempDir;
use tokio::runtime::Handle;

const SERVER: &str = "https://gatuno.example";
const USER: &str = "123e4567-e89b-12d3-a456-426614174000";
/// Only reached when the upload has no timeout of its own.
const BOUND: Duration = Duration::from_secs(3600);

/// An account object of a signed-in user whose server never answers.
fn on_a_silent_server() -> (Account, Arc<Http>) {
    let address = ServerAddress::new(SERVER).expect("address");
    let auth = TestAuth::SignedIn {
        user_id: UserId::new(USER).expect("id"),
        roles: Vec::new(),
        expires_at: 4_000_000_000,
    };
    let secrets = Arc::new(FakeSecretStore::new());
    let session = Session::with_auth_state(secrets, address.origin().clone(), &auth);
    let session = Arc::new(session.expect("session"));
    let config = Config::new(Arc::clone(&session), Some(address), "device-1");
    let silent =
        |_sent: SentRequest| -> gatuno_http::ReplyFuture { Box::pin(std::future::pending()) };
    let http = Arc::new(Http::with_reachability(
        config,
        Reachability::Reachable,
        silent,
    ));
    let database = Arc::new(in_memory_store(&[Account::set()]).expect("store"));
    let wiring = Wiring {
        database,
        session,
        http: Arc::clone(&http),
    };
    (Account::build(wiring, &Handle::current()), http)
}

/// What an upload to a server that never answers ends with, how long it waited, and how many
/// uploads were sent.
async fn an_unanswered_upload() -> (Option<UploadError>, Duration, usize) {
    let directory = TempDir::new().expect("directory");
    let file = directory.path().join("avatar.png");
    std::fs::write(&file, b"\x89PNG\r\n\x1a\npixels").expect("written");
    let (account, http) = on_a_silent_server();
    let start = Instant::now();
    // Bounded far above the timeouts, so that an upload with none fails the test instead of
    // hanging it.
    let ended = timeout(BOUND, account.upload(ImageKind::Avatar, &file)).await;
    let ended = ended.ok().and_then(Result::err);
    let waited = start.elapsed();
    let sent = http.recorded();
    let uploads = sent.iter().filter(|request| request.method == "PATCH");
    (ended, waited, uploads.count())
}

#[test]
fn an_upload_gives_up_after_sixty_seconds_to_send_and_thirty_to_receive() {
    let seen = block_on_paused(an_unanswered_upload()).expect("runtime");
    // The client cannot tell the two waits apart before the answer starts: their sum bounds it.
    assert_eq!(
        seen,
        (Some(UploadError::Network), Duration::from_secs(90), 1)
    );
}
