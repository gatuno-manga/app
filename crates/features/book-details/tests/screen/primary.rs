//! The primary action (`BOOK-C13`): start, continue at the saved page, or the next chapter.

use gatuno_book_details::domain::{Paging, Primary};

use super::common::{acting, akira, chapter, details_where, loaded, paged, rig, run, same, save};

#[test]
fn with_no_progress_the_action_starts_at_the_first_chapter() {
    run(start_run());
}

async fn start_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(
        details.primary,
        Primary::Start {
            chapter: chapter(1),
        },
    );
}

#[test]
fn a_chapter_being_read_is_continued_at_its_saved_page() {
    run(continue_run());
}

async fn continue_run() {
    let rig = rig().await;
    save(&rig, 1, (2, 10));
    save(&rig, 2, (3, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    let expected = Primary::Continue {
        chapter: chapter(2),
        page: 3,
    };
    same(details.primary, expected);
}

#[test]
fn a_completed_chapter_continues_with_the_next_one_at_its_first_page() {
    run(completed_run());
}

async fn completed_run() {
    let rig = rig().await;
    save(&rig, 1, (9, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    let expected = Primary::Continue {
        chapter: chapter(2),
        page: 0,
    };
    same(details.primary, expected);
}

#[test]
fn a_completed_chapter_whose_next_is_not_loaded_stays_until_it_is() {
    run(next_not_loaded_run());
}

async fn next_not_loaded_run() {
    let rig = rig().await;
    save(&rig, 2, (9, 10));
    let screen = rig.details.open(akira());
    let details = loaded(&screen).await;
    same(details.paging, Paging::More);
    let stays = Primary::Continue {
        chapter: chapter(2),
        page: 0,
    };
    same(details.primary, stays);
    screen.load_more();
    let details = details_where(&screen, paged(Paging::End)).await;
    let moves = Primary::Continue {
        chapter: chapter(3),
        page: 0,
    };
    same(details.primary, moves);
}

#[test]
fn a_save_moves_the_action_of_an_open_state() {
    run(moves_run());
}

async fn moves_run() {
    let rig = rig().await;
    let screen = rig.details.open(akira());
    loaded(&screen).await;
    save(&rig, 2, (4, 10));
    let expected = Primary::Continue {
        chapter: chapter(2),
        page: 4,
    };
    details_where(&screen, acting(expected)).await;
}
