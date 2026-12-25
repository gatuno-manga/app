//! The count of the rounds, for what the downloads cannot time (#878).

#![cfg(test)]

use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use gatuno_core::{RequestScope, ServerOrigin};
use gatuno_http::{Config, Http, Reachability, ReplyFuture, WireResponse};
use gatuno_images::rounds::{ROUND_PAUSES, Rounds};
use gatuno_testkit::{block_on_paused, signed_in_session};
use http::{HeaderMap, StatusCode};
use tokio::sync::watch;
use tokio::time::Instant;

fn answer() -> ReplyFuture {
    Box::pin(async {
        Ok(WireResponse {
            status: StatusCode::OK,
            headers: HeaderMap::new(),
            body: Bytes::new(),
        })
    })
}

/// The scope of a session, and of the one after its sign-out.
fn scopes() -> (Http, RequestScope, RequestScope) {
    let origin = ServerOrigin::new("https://gatuno.example").expect("origin");
    let session = signed_in_session(&origin).expect("session");
    let config = Config::new(Arc::clone(&session), Some(origin.into()), "device-1");
    let http = Http::with_reachability(config, Reachability::Reachable, |_| answer());
    let before = http.scope();
    drop(session.detach());
    let after = http.scope();
    (http, before, after)
}

async fn pause_of(rounds: &Rounds, scope: &RequestScope) -> Duration {
    let start = Instant::now();
    rounds.pause(scope).await;
    start.elapsed()
}

#[test]
fn a_late_failure_of_the_user_before_puts_the_next_one_off_for_nothing() {
    block_on_paused(async {
        let (http, before, after) = scopes();
        let network = watch::Sender::new(0);
        let rounds = Rounds::new(http.reachability(), network.subscribe());
        let old = rounds.enter(&before);
        let new = rounds.enter(&after);
        rounds.failed(old);
        assert_eq!(pause_of(&rounds, &after).await, Duration::ZERO);
        rounds.failed(new);
        assert_eq!(pause_of(&rounds, &after).await, ROUND_PAUSES[0]);
    })
    .expect("runtime");
}
