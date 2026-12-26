//! Closing the object ends its watches and every load; a closed object reloads no more.

use gatuno_content::Origin;
use gatuno_home::Screen;
use gatuno_home::domain::Reach;
use gatuno_http::Reachability;
use gatuno_preferences::SensitiveContent;

use super::common::{Kept, Rig, list_requests, run, safe, serve_lists, server, settled, until};
use super::scripted::{open, quiet, scripted, started, unwatched};

#[test]
fn a_closed_object_reloads_no_more() {
    run(a_closed_object_reloads_no_more_case());
}

async fn a_closed_object_reloads_no_more_case() {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Shown));
    let screen = rig.home.open();
    let state = settled(&screen).await;
    let before = list_requests(&api).await;
    screen.close();
    everything_that_reloads(&rig, &screen);
    quiet().await;
    let after = (list_requests(&api).await, screen.state());
    assert_eq!(
        after,
        (before, state),
        "nothing reloads and the state stays"
    );
}

/// Every event and command that reloads an open object.
fn everything_that_reloads(rig: &Rig, screen: &Screen) {
    rig.http.set_reachability(Reachability::Unreachable);
    rig.http.set_reachability(Reachability::Reachable);
    rig.settings
        .set_sensitive_content(SensitiveContent::Hidden)
        .expect("value");
    screen.reload();
    screen.retry();
}

/// An abort does not stop the step a task is in, and the task takes what it was told since.
#[test]
fn a_close_in_the_middle_of_a_step_of_the_load_ends_it_too() {
    run(a_close_in_the_middle_of_a_step_of_the_load_ends_it_too_case());
}

async fn a_close_in_the_middle_of_a_step_of_the_load_ends_it_too_case() {
    let (ports, controls) = scripted(Origin::Cache, None);
    let screen = open(&ports);
    started(&controls.script, 2).await;
    let task = controls.script.brake();
    controls.script.release(2);
    task.arrived();
    screen.close();
    let state = screen.state();
    screen.reload();
    task.resume();
    quiet().await;
    assert_eq!(controls.script.started(), 2, "nothing reloads");
    assert_eq!(screen.state(), state, "the state stays");
}

#[test]
fn closing_ends_the_watches_and_a_dropped_object_closes() {
    run(closing_ends_the_watches_and_a_dropped_object_closes_case());
}

async fn closing_ends_the_watches_and_a_dropped_object_closes_case() {
    let (ports, controls) = scripted(Origin::Server, None);
    let screen = open(&ports);
    started(&controls.script, 2).await;
    assert_eq!(controls.link.watchers(), 1);
    drop(screen);
    unwatched(&controls).await;
    controls.link.set(Reach::Reachable);
    quiet().await;
    assert_eq!(controls.script.started(), 2, "nothing reloads");
}

#[test]
fn the_state_a_late_subscriber_gets_is_the_current_one() {
    run(the_state_a_late_subscriber_gets_is_the_current_one_case());
}

async fn the_state_a_late_subscriber_gets_is_the_current_one_case() {
    let api = server().await;
    serve_lists(&api, &safe(1, 3), &safe(4, 6)).await;
    let rig = Rig::over(&api.uri(), &Kept::new(SensitiveContent::Shown));
    let screen = rig.home.open();
    let state = settled(&screen).await;
    let late = screen.watch();
    assert_eq!(*late.borrow(), state);
    until(&screen, |_| true).await;
}
