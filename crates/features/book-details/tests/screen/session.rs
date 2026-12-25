//! A screen belongs to the session it was opened in: nothing is shown, kept or read across a
//! sign-out or a user.

use gatuno_book_details::domain::{Failure, Reading, State};
use gatuno_core::ErrorCode;

use super::common::{
    akira, alive_tasks, chapter, idle, loaded, rig_signed_in, run, same, save, until, watch_ended,
};

#[test]
fn a_sign_out_ends_the_screen_and_it_reads_and_takes_nothing_after() {
    run(sign_out_run());
}

async fn sign_out_run() {
    let rig = rig_signed_in().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    let running = alive_tasks();
    let _detached = rig.session.detach();
    let ended = until(&screen, |state| matches!(state, State::Failed(_))).await;
    same(
        ended.clone(),
        State::Failed(Failure::Code(ErrorCode::SessionEnded)),
    );
    save(&rig, 1, (2, 10));
    screen.load_more();
    screen.retry();
    idle().await;
    same(screen.state(), ended);
    watch_ended(running).await;
}

#[test]
fn the_progress_of_a_user_is_not_shown_to_the_next_screen_of_a_guest() {
    run(next_screen_run());
}

async fn next_screen_run() {
    let rig = rig_signed_in().await;
    save(&rig, 1, (9, 10));
    let screen = rig.details.open(akira());
    let own = loaded(&screen).await;
    let reading = |details: &gatuno_book_details::domain::Details| {
        details.chapters.first().map(|row| row.reading)
    };
    same(reading(&own), Some(Reading::Completed { page: 9 }));
    let _detached = rig.session.detach();
    let next = rig.details.open(akira());
    let guest = loaded(&next).await;
    same(reading(&guest), Some(Reading::Unread));
    let first = guest.chapters.first().map(|row| row.chapter_id.clone());
    same(first, Some(chapter(1)));
}
