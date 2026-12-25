//! `USER-O1`: what a failed fetch of the profile logs. This file is its own test binary with one
//! test: another thread that reaches a log call first, with no subscriber, would hide it.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::time::Duration;

use gatuno_account::Origin;
use gatuno_logging::test_support::capture;
use gatuno_testkit::wiremock::ResponseTemplate;
use tempfile::TempDir;
use tokio::runtime::Builder;

use common::{
    ANA, ANA_TOKEN, PROFILE, Rig, ana, ana_json, closed_port, get, serve, serve_once, server,
    shows, signed_in, started, taken,
};

/// One refresh the server refuses, with the profile in the text of its answer. Answers the rig,
/// whose store holds the profile.
async fn refused() -> Rig {
    let api = server().await;
    serve_once(&api, get(PROFILE), taken(&ana_json())).await;
    let refusal = ResponseTemplate::new(500).set_body_json(ana_json());
    serve(&api, get(PROFILE), refusal).await;
    let rig = Rig::on(api, Some(ANA_TOKEN));
    let shown = shows(&rig.account, &signed_in(ANA, Some(ana()))).await;
    let failed = rig.account.refresh().await.is_err();
    assert_eq!((shown, failed), (true, true));
    rig
}

/// [`refused`], then a start on a server that cannot be reached: its own fetch and one refresh,
/// both answered from the cache.
async fn failed_fetches() {
    let rig = refused().await;
    let (_session, away) = started(&closed_port(), &rig.database, Some(ANA_TOKEN));
    let loaded = away.refresh().await.expect("cached");
    assert_eq!(loaded.origin, Origin::Cache);
    // The fetch of the start has no end a test can see.
    tokio::time::sleep(Duration::from_millis(500)).await;
}

#[test]
fn each_failed_fetch_logs_its_typed_error_once_and_nothing_of_the_user() {
    let logs = TempDir::new().expect("dir");
    // One thread: the lines are captured on it, and the fetch of a start is a task of its own.
    let runtime = Builder::new_current_thread().enable_all().build();
    let run = || runtime.expect("runtime").block_on(failed_fetches());
    let ((), lines) = capture(logs.path(), 1 << 20, run);
    let own: Vec<&String> = lines
        .iter()
        .filter(|line| line.contains("gatuno_account"))
        .collect();
    let with = |error: &str| own.iter().filter(|line| line.contains(error)).count();
    let counts = (
        with("Failed(ServerError)"),
        with("Failed(Offline)"),
        own.len(),
    );
    assert_eq!(counts, (1, 2, 3), "{lines:?}");
    let user = ana();
    let name = user.name.expect("name");
    for secret in [ANA, &user.email, &name, PROFILE, "http", "127.0.0.1"] {
        assert!(own.iter().all(|line| !line.contains(secret)), "{own:?}");
    }
}
