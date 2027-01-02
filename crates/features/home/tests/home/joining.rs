//! `HOME-C12`, `HOME-O4`: joining a load in flight, and dropping a read that is no longer valid.
//!
//! A load in flight is joined, or followed by one fresh load when it only read the cache; a
//! Retry and a reconnect together fetch once. A read that started under another user or another
//! value of the setting is not published.
//!
//! The reads are scripted and held, so each test decides what is in flight when the second
//! trigger comes.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use gatuno_content::{Origin, SensitiveContent};
use gatuno_home::domain::Reach;
use gatuno_progress::UserKey;

use super::common::{ADA, BOB, run, titles, until, user};
use super::scripted::{Controls, Untold, asked, open, quiet, scripted, started};

#[test]
fn a_reload_while_a_load_that_reads_the_server_is_in_flight_joins_it() {
    run(a_reload_while_a_load_that_reads_the_server_is_in_flight_joins_it_case());
}

async fn a_reload_while_a_load_that_reads_the_server_is_in_flight_joins_it_case() {
    let (ports, controls) = scripted(Origin::Server, None);
    let screen = open(&ports);
    started(&controls.script, 2).await;
    screen.reload();
    controls.link.set(Reach::Unreachable);
    controls.link.set(Reach::Reachable);
    quiet().await;
    controls.script.release(2);
    until(&screen, |state| !state.latest_updates.books.is_empty()).await;
    quiet().await;
    assert_eq!(controls.script.started(), 2, "one read per list, no more");
}

#[test]
fn a_retry_and_a_reconnect_together_fetch_once() {
    run(a_retry_and_a_reconnect_together_fetch_once_case());
}

async fn a_retry_and_a_reconnect_together_fetch_once_case() {
    let (ports, controls) = scripted(Origin::Server, None);
    let screen = open(&ports);
    started(&controls.script, 2).await;
    controls.script.release(2);
    until(&screen, |state| !state.latest_updates.books.is_empty()).await;
    controls.script.answer_from(Origin::Server);
    screen.reload();
    started(&controls.script, 4).await;
    screen.reload();
    controls.link.set(Reach::Unreachable);
    controls.link.set(Reach::Reachable);
    quiet().await;
    controls.script.release(2);
    quiet().await;
    assert_eq!(
        controls.script.started(),
        4,
        "the second and third triggers joined"
    );
}

#[test]
fn a_reload_while_a_load_that_only_reads_the_cache_is_in_flight_is_followed_by_a_fresh_one() {
    run(a_reload_while_a_load_that_only_reads_the_cache_is_in_flight_is_followed_by_a_fresh_one_case());
}

async fn a_reload_while_a_load_that_only_reads_the_cache_is_in_flight_is_followed_by_a_fresh_one_case()
 {
    let (ports, controls) = scripted(Origin::Cache, None);
    let screen = open(&ports);
    started(&controls.script, 2).await;
    controls.link.set(Reach::Unreachable);
    controls.link.set(Reach::Reachable);
    quiet().await;
    controls.script.release(2);
    started(&controls.script, 4).await;
    controls.script.release(2);
    until(&screen, |state| titles(&state.latest_updates) == ["Book 3"]).await;
    quiet().await;
    assert_eq!(
        controls.script.started(),
        4,
        "followed by one, not for ever"
    );
}

#[test]
fn a_change_of_the_setting_drops_the_read_in_flight_and_loads_again() {
    run(a_change_of_the_setting_case());
}

async fn a_change_of_the_setting_case() {
    let (ports, controls) = scripted(Origin::Server, None);
    let screen = open(&ports);
    started(&controls.script, 2).await;
    controls.rule.set(SensitiveContent::Hidden);
    started(&controls.script, 4).await;
    controls.script.release(4);
    let state = until(&screen, |state| !state.latest_updates.books.is_empty()).await;
    quiet().await;
    let settled = screen.state();
    let read = (
        titles(&state.latest_updates),
        titles(&settled.latest_updates),
    );
    assert_eq!(read, (vec!["Book 3".to_owned()], vec!["Book 3".to_owned()]));
}

#[test]
fn another_user_drops_the_continue_read_in_flight_and_publishes_the_new_one_only() {
    run(another_user_case());
}

async fn another_user_case() {
    let (ports, controls) = scripted(Origin::Server, Some(ADA));
    let screen = open(&ports);
    asked(&controls, 1).await;
    controls.who.set(UserKey::User(user(BOB)));
    asked(&controls, 2).await;
    controls.recents.add_permits(2);
    let state = until(&screen, |state| !state.continue_reading.books.is_empty()).await;
    quiet().await;
    let read = (
        titles(&state.continue_reading),
        titles(&screen.state().continue_reading),
    );
    assert_eq!(read, (vec!["Book 2".to_owned()], vec!["Book 2".to_owned()]));
}

#[test]
fn another_user_sends_the_lists_back_to_loading_and_never_shows_the_old_books() {
    run(lists_for_another_user_case());
}

async fn lists_for_another_user_case() {
    let (ports, controls) = scripted(Origin::Server, Some(ADA));
    let screen = open(&ports);
    started(&controls.script, 2).await;
    controls.script.release(2);
    until(&screen, |state| !state.latest_updates.books.is_empty()).await;
    controls.who.set(UserKey::User(user(BOB)));
    let reset = until(&screen, |state| state.latest_updates.books.is_empty()).await;
    started(&controls.script, 4).await;
    controls.script.release(2);
    let after = until(&screen, |state| !state.latest_updates.books.is_empty()).await;
    assert_eq!(
        reset.latest_updates.visibility,
        gatuno_home::domain::Visibility::Loading
    );
    assert_eq!(titles(&after.latest_updates), vec!["Book 3".to_owned()]);
}

#[test]
fn the_books_of_the_user_before_are_not_shown_before_the_change_is_told() {
    run(untold_case());
}

async fn untold_case() {
    let (mut ports, controls) = scripted(Origin::Server, Some(ADA));
    let told = controls.who.clone();
    let now = super::scripted::Knob::new(told.get());
    ports.accounts = Arc::new(Untold {
        now: now.clone(),
        told,
    });
    let screen = open(&ports);
    asked(&controls, 1).await;
    now.set(UserKey::User(user(BOB)));
    controls.recents.add_permits(1);
    quiet().await;
    assert_eq!(
        titles(&screen.state().continue_reading),
        Vec::<String>::new()
    );
}

/// How often the recent books are read when the server comes back during a first load whose
/// books come from `origin`.
async fn reads_of_the_row(origin: Origin) -> usize {
    let (ports, controls) = scripted(origin, Some(ADA));
    let _screen = open(&ports);
    asked(&controls, 1).await;
    comes_back(&controls).await;
    controls.recents.add_permits(2);
    quiet().await;
    controls.recents_asked.load(Ordering::Acquire)
}

async fn comes_back(controls: &Controls) {
    controls.link.set(Reach::Unreachable);
    controls.link.set(Reach::Reachable);
    quiet().await;
}

#[test]
fn a_row_from_the_cache_is_asked_for_again_when_the_server_came_back_meanwhile() {
    assert_eq!(run(reads_of_the_row(Origin::Cache)), 2);
    assert_eq!(run(reads_of_the_row(Origin::Server)), 1);
}
