//! The watched profile, its cache and its fetch (`USER-C2`, `USER-C4` to `USER-C6`,
//! `USER-C15`), over the real `gatuno-http` and `gatuno-session` on `HttpMock`.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::sync::Arc;

use gatuno_account::{Loaded, Origin, ProfileState, ProfileSummary, RefreshError};
use gatuno_core::ErrorCode;
use gatuno_store::{Migrations, Tier};
use gatuno_testkit::wiremock::{Request, ResponseTemplate};
use gatuno_testkit::{RefusedPort, SilentPort, block_on};

use common::{
    ANA, ANA_TOKEN, AVATAR_URL, BRUNO, BRUNO_TOKEN, Hold, PROFILE, Rig, ana, ana_json,
    ana_json_with_avatar, ana_with_avatar, closed_port, get, held, serve, serve_once, server,
    shows, signed_in, started, store, taken,
};

const NEW_AVATAR: &str = "https://cdn.example/ana-2.png";

/// The user and the avatar of each cached row.
type Rows = Vec<(String, Option<String>)>;

/// The row of the store that holds [`ana`].
fn ana_row() -> Rows {
    vec![(ANA.to_owned(), Some(AVATAR_URL.to_owned()))]
}

fn failing() -> ResponseTemplate {
    ResponseTemplate::new(500)
}

#[test]
fn the_set_is_the_crates_own_in_the_domain_tier_after_no_other_set() {
    let set = gatuno_account::Account::set();
    assert_eq!(
        (set.name(), set.tier(), set.after().len()),
        ("gatuno-account", Tier::Domain, 0)
    );
}

/// What a guest sees, what a refresh answers a guest, and the requests for the profile.
async fn as_a_guest() -> (ProfileState, ProfileSummary, Option<RefreshError>, usize) {
    let api = server().await;
    serve(&api, get(PROFILE), taken(&ana_json())).await;
    let rig = Rig::on(api, None);
    let refreshed = rig.account.refresh().await.err();
    let state = rig.account.profile().current();
    let summary = rig.account.summary().current();
    (
        state,
        summary,
        refreshed,
        rig.requests("GET", PROFILE).await.len(),
    )
}

#[test]
fn a_guest_is_the_guest_user_and_nothing_is_fetched() {
    let seen = block_on(as_a_guest()).expect("runtime");
    let guest = (
        ProfileState::Guest,
        ProfileSummary::Guest,
        Some(RefreshError::SignedOut),
        0,
    );
    assert_eq!(seen, guest);
}

/// Whether the request carries the access token of Ana.
fn authorised(request: &Request) -> bool {
    let bearer = format!("Bearer {ANA_TOKEN}");
    let sent = request.headers.get("authorization");
    sent.is_some_and(|sent| sent.as_bytes() == bearer.as_bytes())
}

/// Whether the profile shows after a sign-in that no screen follows up, the summary then, the
/// requests for the profile that carried the token, and the cached rows.
async fn after_a_sign_in() -> (bool, ProfileSummary, Vec<bool>, Rows) {
    let api = server().await;
    serve(&api, get(PROFILE), taken(&ana_json())).await;
    let rig = Rig::on(api, None);
    rig.sign_in(ANA_TOKEN);
    let shown = shows(&rig.account, &signed_in(ANA, Some(ana()))).await;
    let summary = rig.account.summary().current();
    let requests = rig.requests("GET", PROFILE).await;
    let carried = requests.iter().map(authorised).collect();
    (shown, summary, carried, rig.rows())
}

#[test]
fn a_sign_in_fetches_the_profile_once_shows_every_field_and_caches_it() {
    let seen = block_on(after_a_sign_in()).expect("runtime");
    let summary = ProfileSummary::SignedIn {
        display_name: Some("Ana Lima".to_owned()),
        avatar_url: Some(AVATAR_URL.to_owned()),
    };
    assert_eq!(seen, (true, summary, vec![true], ana_row()));
}

/// What shows for a user who is signed in when the app starts while the server still holds
/// the answer back, the summary then, whether the profile shows once it comes, and the
/// requests for the profile.
async fn signed_in_at_start() -> (ProfileState, ProfileSummary, bool, usize) {
    let api = server().await;
    let (answer, hold) = held(taken(&ana_json()));
    serve(&api, get(PROFILE), answer).await;
    let rig = Rig::on(api, Some(ANA_TOKEN));
    let (hold, waiting) = hold.arrived().await;
    let first = rig.account.profile().current();
    let summary = rig.account.summary().current();
    hold.open();
    let shown = waiting && shows(&rig.account, &signed_in(ANA, Some(ana()))).await;
    (
        first,
        summary,
        shown,
        rig.requests("GET", PROFILE).await.len(),
    )
}

#[test]
fn a_user_signed_in_at_start_gets_one_fetch_and_shows_with_no_profile_until_it_answers() {
    let seen = block_on(signed_in_at_start()).expect("runtime");
    let unknown = ProfileSummary::SignedIn {
        display_name: None,
        avatar_url: None,
    };
    assert_eq!(seen, (signed_in(ANA, None), unknown, true, 1));
}

/// A rig whose store holds the profile of Ana, on a server that fails from then on.
async fn with_a_cached_profile() -> Rig {
    let api = server().await;
    serve_once(&api, get(PROFILE), taken(&ana_json())).await;
    serve(&api, get(PROFILE), failing()).await;
    let rig = Rig::on(api, Some(ANA_TOKEN));
    assert!(shows(&rig.account, &signed_in(ANA, Some(ana()))).await);
    rig
}

/// What a later start shows at once for `token`, what a refresh then fails with, and what
/// shows after it.
async fn a_later_start(token: &str) -> (ProfileState, Option<RefreshError>, ProfileState) {
    let rig = with_a_cached_profile().await;
    let (_session, account) = rig.restarted(Some(token));
    let first = account.profile().current();
    let refreshed = account.refresh().await.err();
    (first, refreshed, account.profile().current())
}

#[test]
fn the_cached_profile_shows_at_once_and_a_failed_fetch_keeps_it() {
    let (first, refreshed, after) = block_on(a_later_start(ANA_TOKEN)).expect("runtime");
    assert_eq!(first, signed_in(ANA, Some(ana())));
    assert_eq!(
        refreshed,
        Some(RefreshError::Failed(ErrorCode::ServerError))
    );
    assert_eq!(after, signed_in(ANA, Some(ana())));
}

#[test]
fn the_cached_profile_of_one_user_is_not_shown_to_another() {
    let (first, _refreshed, after) = block_on(a_later_start(BRUNO_TOKEN)).expect("runtime");
    assert_eq!(first, signed_in(BRUNO, None));
    assert_eq!(after, signed_in(BRUNO, None));
}

/// What a refresh answers when the server cannot be reached, with and without a cached
/// profile of the user.
async fn unreachable() -> (Result<Loaded, RefreshError>, Result<Loaded, RefreshError>) {
    let rig = with_a_cached_profile().await;
    let server = closed_port();
    let (_session, cached) = started(&server, &rig.database, Some(ANA_TOKEN));
    let (_other, empty) = started(&server, &store(), Some(ANA_TOKEN));
    (cached.refresh().await, empty.refresh().await)
}

#[test]
fn offline_a_refresh_answers_the_cached_profile_or_the_typed_offline_error() {
    let (cached, empty) = block_on(unreachable()).expect("runtime");
    let from_cache = Loaded {
        profile: ana(),
        origin: Origin::Cache,
    };
    assert_eq!(cached, Ok(from_cache));
    assert_eq!(empty, Err(RefreshError::Failed(ErrorCode::Offline)));
}

/// The same on a port that drops connections, as a server on a network the device left does.
async fn silent() -> (Result<Loaded, RefreshError>, Result<Loaded, RefreshError>) {
    let rig = with_a_cached_profile().await;
    let port = SilentPort::deaf(RefusedPort::bind().expect("port")).expect("silent");
    let (_session, cached) = started(&port.uri(), &rig.database, Some(ANA_TOKEN));
    let (_other, empty) = started(&port.uri(), &store(), Some(ANA_TOKEN));
    tokio::join!(cached.refresh(), empty.refresh())
}

#[test]
fn a_refresh_that_times_out_answers_the_cached_profile_or_the_typed_offline_error() {
    let (cached, empty) = block_on(silent()).expect("runtime");
    let from_cache = Loaded {
        profile: ana(),
        origin: Origin::Cache,
    };
    assert_eq!(cached, Ok(from_cache));
    assert_eq!(empty, Err(RefreshError::Failed(ErrorCode::Offline)));
}

/// What a refresh answers from the server, whether the old and then the new profile showed,
/// and the cached rows after it.
async fn refreshed() -> (Result<Loaded, RefreshError>, bool, Rows) {
    let api = server().await;
    serve_once(&api, get(PROFILE), taken(&ana_json())).await;
    serve(&api, get(PROFILE), taken(&ana_json_with_avatar(NEW_AVATAR))).await;
    let rig = Rig::on(api, Some(ANA_TOKEN));
    let old = shows(&rig.account, &signed_in(ANA, Some(ana()))).await;
    let loaded = rig.account.refresh().await;
    let new = signed_in(ANA, Some(ana_with_avatar(NEW_AVATAR)));
    (loaded, old && shows(&rig.account, &new).await, rig.rows())
}

#[test]
fn a_refresh_shows_and_caches_what_the_server_answers() {
    let (loaded, shown, rows) = block_on(refreshed()).expect("runtime");
    let from_server = Loaded {
        profile: ana_with_avatar(NEW_AVATAR),
        origin: Origin::Server,
    };
    assert!(shown);
    assert_eq!(loaded, Ok(from_server));
    assert_eq!(rows, vec![(ANA.to_owned(), Some(NEW_AVATAR.to_owned()))]);
}

/// The rows before and after a clear while signed in, what shows after it, and what a later
/// start shows.
async fn cleared() -> (usize, usize, ProfileState, ProfileState) {
    let rig = with_a_cached_profile().await;
    let before = rig.rows().len();
    rig.account.clear().expect("cleared");
    let shown = rig.account.profile().current();
    let (_session, later) = rig.restarted(Some(ANA_TOKEN));
    (before, rig.rows().len(), shown, later.profile().current())
}

#[test]
fn a_clear_removes_the_cached_profile() {
    let seen = block_on(cleared()).expect("runtime");
    let none = signed_in(ANA, None);
    assert_eq!(seen, (1, 0, none.clone(), none));
}

/// What shows right after the two steps of the sign-out sequence, the summary, and the rows.
async fn signed_out() -> (ProfileState, ProfileSummary, usize) {
    let rig = with_a_cached_profile().await;
    drop(rig.session.detach());
    rig.account.clear().expect("cleared");
    let state = rig.account.profile().current();
    (state, rig.account.summary().current(), rig.rows().len())
}

#[test]
fn the_sign_out_sequence_leaves_the_guest_and_no_row() {
    let seen = block_on(signed_out()).expect("runtime");
    assert_eq!(seen, (ProfileState::Guest, ProfileSummary::Guest, 0));
}

/// Whether a sign-out alone, with no clear, turns the watched profile to the guest.
async fn detached() -> bool {
    let rig = with_a_cached_profile().await;
    drop(rig.session.detach());
    shows(&rig.account, &ProfileState::Guest).await
}

#[test]
fn a_sign_out_turns_the_profile_to_the_guest() {
    assert!(block_on(detached()).expect("runtime"));
}

/// The rows left after a sign-out alone, with no clear: the follower deletes the row of the
/// user who left.
async fn rows_after_detach() -> Vec<(String, Option<String>)> {
    let rig = with_a_cached_profile().await;
    assert_eq!(rig.rows().len(), 1);
    drop(rig.session.detach());
    assert!(shows(&rig.account, &ProfileState::Guest).await);
    rig.rows()
}

#[test]
fn a_sign_out_deletes_the_cached_profile_row_of_the_user_who_left() {
    assert_eq!(block_on(rows_after_detach()).expect("runtime"), vec![]);
}

/// A rig that shows Ana, whose next answers for the profile are held back and carry a new
/// avatar.
async fn with_held_answers() -> (Arc<Rig>, Hold) {
    let api = server().await;
    serve_once(&api, get(PROFILE), taken(&ana_json())).await;
    let (answer, hold) = held(taken(&ana_json_with_avatar(NEW_AVATAR)));
    serve(&api, get(PROFILE), answer).await;
    let rig = Rig::on(api, Some(ANA_TOKEN));
    assert!(shows(&rig.account, &signed_in(ANA, Some(ana()))).await);
    (Arc::new(rig), hold)
}

async fn refresh_of(rig: Arc<Rig>) -> Result<Loaded, RefreshError> {
    rig.account.refresh().await
}

/// What a refresh answers when the user signs out while the server holds its answer back,
/// whether the guest shows, and the cached rows.
async fn a_sign_out_during_a_fetch() -> (Option<RefreshError>, bool, Rows) {
    let (rig, hold) = with_held_answers().await;
    let flight = tokio::spawn(refresh_of(Arc::clone(&rig)));
    let (hold, waiting) = hold.arrived().await;
    drop(rig.session.detach());
    hold.open();
    let late = flight.await.expect("joined").err();
    let guest = shows(&rig.account, &ProfileState::Guest).await;
    (late, waiting && guest, rig.rows())
}

#[test]
fn a_result_that_arrives_after_a_sign_out_is_dropped() {
    let seen = block_on(a_sign_out_during_a_fetch()).expect("runtime");
    // The sign-out deleted the row of Ana, and the late answer was not written back.
    assert_eq!(seen, (Some(RefreshError::SignedOut), true, vec![]));
}

/// The same with another user signed in before the answer comes: what the late refresh
/// answers, whether the other user shows with no profile, and the cached rows.
async fn another_user_during_a_fetch() -> (Option<RefreshError>, bool, Rows) {
    let (rig, hold) = with_held_answers().await;
    let flight = tokio::spawn(refresh_of(Arc::clone(&rig)));
    let (hold, waiting) = hold.arrived().await;
    drop(rig.session.detach());
    rig.sign_in(BRUNO_TOKEN);
    hold.open();
    let late = flight.await.expect("joined").err();
    // The server of the test answers the profile of Ana to everybody: it is refused for Bruno.
    let own = rig.account.refresh().await.err();
    let refused = own == Some(RefreshError::Failed(ErrorCode::ServerError));
    let shown = shows(&rig.account, &signed_in(BRUNO, None)).await;
    (late, waiting && refused && shown, rig.rows())
}

#[test]
fn a_result_for_another_user_is_dropped() {
    let seen = block_on(another_user_during_a_fetch()).expect("runtime");
    // The row of Ana is gone, and nothing was written for her or for Bruno.
    assert_eq!(seen, (Some(RefreshError::SignedOut), true, vec![]));
}

/// What a refresh answers from a server that refuses everything, and how often it was asked.
async fn throttled() -> (Result<Loaded, RefreshError>, usize) {
    let rig = with_a_cached_profile().await;
    rig.api.reset().await.expect("reset");
    serve(&rig.api, get(PROFILE), ResponseTemplate::new(429)).await;
    let refreshed = rig.account.refresh().await;
    (refreshed, rig.requests("GET", PROFILE).await.len())
}

#[test]
fn a_throttled_refresh_answers_the_cached_profile_after_one_repeat() {
    let (refreshed, asked) = block_on(throttled()).expect("runtime");
    let limited = Loaded {
        profile: ana(),
        origin: Origin::Limited,
    };
    assert_eq!((refreshed, asked), (Ok(limited), 2));
}
