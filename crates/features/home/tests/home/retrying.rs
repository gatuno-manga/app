//! `HOME-G3`, `HOME-O2`: what failed says that it is loaded again, from the start of the load to
//! its end, so that Retry can show it.

use std::sync::atomic::Ordering;

use gatuno_content::{ContentError, Origin, SensitiveContent};
use gatuno_core::{Ask, ErrorCode};
use gatuno_home::Screen;
use gatuno_home::domain::{Reach, Retry, SectionError, State, Status, Visibility};

use super::common::{ADA, run, titles, until};
use super::scripted::{Controls, asked, open, quiet, scripted, started};

const BROKEN: ContentError = ContentError::Failed(ErrorCode::ServerError);

fn retries(state: &State) -> [Retry; 3] {
    [
        &state.featured,
        &state.latest_updates,
        &state.recently_added,
    ]
    .map(|section| section.retry)
}

fn running(state: &State) -> bool {
    state.latest_updates.retry == Retry::Running && state.recently_added.retry == Retry::Running
}

fn failed(state: &State) -> bool {
    state.latest_updates.error.is_some() && !running(state)
}

/// A home whose first load failed with nothing to keep.
async fn failed_home() -> (Screen, Controls) {
    let (ports, controls) = scripted(Origin::Server, None);
    controls.script.fail_with(BROKEN);
    let screen = open(&ports);
    started(&controls.script, 2).await;
    controls.script.release(2);
    until(&screen, failed).await;
    (screen, controls)
}

#[test]
fn a_retry_runs_until_its_load_ends_and_keeps_the_error_meanwhile() {
    run(a_retry_that_works_case());
}

async fn a_retry_that_works_case() {
    let (screen, controls) = failed_home().await;
    controls.script.answer_from(Origin::Server);
    screen.retry();
    let busy = until(&screen, running).await;
    let kept = (busy.status, busy.latest_updates.error);
    let error = SectionError::Failed(ErrorCode::ServerError);
    assert_eq!(
        kept,
        (Status::Failed(ErrorCode::ServerError), Some(error)),
        "the page does not go back to loading"
    );
    started(&controls.script, 4).await;
    controls.script.release(2);
    let done = until(&screen, |state| state.status == Status::Ready).await;
    assert_eq!(retries(&done), [Retry::Idle; 3]);
}

#[test]
fn a_retry_that_fails_again_can_be_asked_again() {
    run(a_retry_that_fails_again_case());
}

async fn a_retry_that_fails_again_case() {
    let (screen, controls) = failed_home().await;
    screen.retry();
    until(&screen, running).await;
    started(&controls.script, 4).await;
    controls.script.release(2);
    let again = until(&screen, failed).await;
    assert_eq!(retries(&again), [Retry::Idle; 3]);
    screen.retry();
    until(&screen, running).await;
}

#[test]
fn a_retry_during_a_load_that_fails_runs_through_the_load_that_follows() {
    run(a_retry_during_a_load_case());
}

async fn a_retry_during_a_load_case() {
    let (screen, controls) = failed_home().await;
    screen.retry();
    started(&controls.script, 4).await;
    screen.retry();
    quiet().await;
    controls.script.release(2);
    started(&controls.script, 6).await;
    assert!(running(&screen.state()), "the second load is a retry too");
    controls.script.release(2);
    until(&screen, failed).await;
}

#[test]
fn a_silent_reload_of_a_home_with_no_error_is_no_retry() {
    run(a_silent_reload_case());
}

async fn a_silent_reload_case() {
    let (ports, controls) = scripted(Origin::Server, None);
    let screen = open(&ports);
    started(&controls.script, 2).await;
    assert_eq!(retries(&screen.state()), [Retry::Idle; 3], "the first load");
    controls.script.release(2);
    until(&screen, |state| state.status == Status::Ready).await;
    screen.reload();
    started(&controls.script, 4).await;
    let state = screen.state();
    assert_eq!(retries(&state), [Retry::Idle; 3], "the reload");
    assert_eq!(titles(&state.latest_updates).len(), 1);
}

#[test]
fn a_change_of_the_setting_during_a_retry_goes_back_to_the_first_load() {
    run(a_change_of_the_setting_case());
}

async fn a_change_of_the_setting_case() {
    let (screen, controls) = failed_home().await;
    screen.retry();
    until(&screen, running).await;
    controls.rule.set(SensitiveContent::Hidden);
    let reset = until(&screen, |state| {
        state.latest_updates.visibility == Visibility::Loading
    })
    .await;
    assert_eq!(retries(&reset), [Retry::Idle; 3]);
}

#[test]
fn a_closed_object_does_not_say_that_a_retry_runs() {
    run(a_closed_object_case());
}

async fn a_closed_object_case() {
    let (screen, _controls) = failed_home().await;
    screen.close();
    quiet().await;
    screen.retry();
    quiet().await;
    assert_eq!(retries(&screen.state()), [Retry::Idle; 3]);
}

#[test]
fn a_retry_of_continue_reading_says_so_on_that_section_alone() {
    run(continue_reading_case());
}

async fn continue_reading_case() {
    let (screen, controls) = failed_continue().await;
    controls.recents_broken.store(false, Ordering::Release);
    screen.retry();
    let busy = until(&screen, |state| continuing(state).0 == Retry::Running).await;
    assert_eq!(retries(&busy), [Retry::Idle; 3]);
    asked(&controls, 2).await;
    controls.recents.add_permits(1);
    let done = until(&screen, |state| state.continue_reading.error.is_none()).await;
    assert_eq!(continuing(&done), (Retry::Idle, 1));
}

/// The retry of continue reading and how many books it has.
fn continuing(state: &State) -> (Retry, usize) {
    let section = &state.continue_reading;
    (section.retry, section.books.len())
}

/// A home that shows its lists and whose recent progress could not be read.
async fn failed_continue() -> (Screen, Controls) {
    let (ports, controls) = scripted(Origin::Server, Some(ADA));
    controls.recents_broken.store(true, Ordering::Release);
    let screen = open(&ports);
    controls.script.release(2);
    controls.recents.add_permits(1);
    let wanted =
        |state: &State| state.continue_reading.error.is_some() && state.status == Status::Ready;
    until(&screen, wanted).await;
    (screen, controls)
}

#[test]
fn a_reload_and_a_retry_ask_the_server_and_the_app_on_its_own_takes_what_is_saved() {
    run(asks_case());
}

async fn asks_case() {
    let (screen, controls) = failed_home().await;
    let first = controls.script.last_asks(2);
    screen.retry();
    let retry = fails_again(&screen, &controls, 4).await;
    screen.reload();
    let reload = fails_again(&screen, &controls, 6).await;
    controls.link.set(Reach::Unreachable);
    controls.link.set(Reach::Reachable);
    let reconnect = fails_again(&screen, &controls, 8).await;
    let (saved, server) = (vec![Ask::Saved; 2], vec![Ask::Server; 2]);
    let wanted = [saved.clone(), server.clone(), server, saved];
    assert_eq!([first, retry, reload, reconnect], wanted);
}

/// Waits for the load that makes `reads` in all and lets it fail. How far it went for the server.
async fn fails_again(screen: &Screen, controls: &Controls, reads: usize) -> Vec<Ask> {
    started(&controls.script, reads).await;
    controls.script.release(2);
    until(screen, failed).await;
    quiet().await;
    controls.script.last_asks(2)
}

#[test]
fn saved_books_of_a_server_that_is_there_offer_retry_until_it_is_found_away() {
    run(saved_books_case());
}

async fn saved_books_case() {
    let (ports, controls) = scripted(Origin::Cache, None);
    let screen = open(&ports);
    started(&controls.script, 2).await;
    controls.script.release(2);
    let state = until(&screen, |state| state.status == Status::Ready).await;
    let slow = Some(SectionError::Failed(ErrorCode::Transient));
    assert_eq!(errors(&state), [slow; 2]);
    assert_eq!(titles(&state.latest_updates).len(), 1, "the books stay");
    controls.link.set(Reach::Unreachable);
    let away = until(&screen, |state| state.latest_updates.error.is_none()).await;
    assert_eq!(errors(&away), [None; 2], "the banner says it");
    assert_eq!(titles(&away.latest_updates).len(), 1);
}

fn errors(state: &State) -> [Option<SectionError>; 2] {
    [state.latest_updates.error, state.recently_added.error]
}
