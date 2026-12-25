//! An action on thousands of chapters: its end is one change of the state, and a cost that grows with the
//! chapters and not with their square.

use std::time::Duration;

use gatuno_book_details::application::Screen;
use gatuno_book_details::domain::{Details, State};
use gatuno_downloads::Request;
use gatuno_testkit::HttpMock;

use super::common::{akira, details_where, loaded, rig_listing, run};

const CHAPTERS: u32 = 1000;

/// The chapters with a download in every state published until `count` have one.
async fn counts_until(screen: &Screen, count: u32) -> Vec<u32> {
    let mut states = screen.watch();
    let mut seen = Vec::new();
    while seen.last() != Some(&count) {
        states.changed().await.expect("the screen is alive");
        let held = held(&states.borrow_and_update());
        seen.push(held);
    }
    seen
}

fn held(state: &State) -> u32 {
    let count = |details: &Details| details.shelf.removal.map_or(0, |removal| removal.chapters);
    match state {
        State::Loaded(details) => count(details),
        _ => 0,
    }
}

async fn asked(screen: &Screen, asked: Request, count: u32) {
    let counting = counts_until(screen, count);
    screen.act_on_selection(asked);
    let seen = tokio::time::timeout(Duration::from_secs(60), counting)
        .await
        .expect("carried out");
    let before = CHAPTERS.saturating_sub(count);
    let between = |each: &&u32| **each != before && **each != count;
    let parts = seen.iter().filter(between).count();
    // The command itself wakes the join, which can read the store in the middle of the work.
    assert!(parts <= 1, "{parts} states of a part of the action");
}

#[test]
fn an_action_on_a_long_list_is_not_a_change_of_the_state_for_each_chapter() {
    run(long_list_run());
}

async fn long_list_run() {
    let api = HttpMock::start().await;
    let rig = rig_listing(api, CHAPTERS).await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    screen.select_all();
    let all = |details: &Details| {
        let selected = details.shelf.selected;
        selected.is_some_and(|picked| picked.chapters == CHAPTERS)
    };
    details_where(&screen, all).await;
    asked(&screen, Request::Download, CHAPTERS).await;
    screen.select_all();
    details_where(&screen, all).await;
    asked(&screen, Request::Delete, 0).await;
}
