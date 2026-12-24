//! The local save rules and the read rule.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use common::{ADA, Spec, chapter, image, progress, save, user};
use gatuno_content::ChapterKind;
use gatuno_progress::{Completion, SyncState, UserKey, counts_as_read};

#[test]
fn a_first_save_is_revision_one_and_unsynced() {
    let progress = progress();
    let ada = user(ADA);
    let row = progress
        .save(&progress.as_user(&ada), &image((1, 10, 0)))
        .unwrap();
    assert_eq!((row.page, row.revision), (0, 1));
    assert_eq!(row.sync, SyncState::Unsynced);
    assert_eq!(row.completion, Completion::Reading);
    assert_eq!(row.server_stamp, None);
    assert_eq!(progress.progress(&ada, &chapter(1)).unwrap(), Some(row));
}

#[test]
fn every_save_bumps_the_revision_and_unsyncs_the_row() {
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 2)))
        .unwrap();
    let again = progress
        .save(&progress.as_user(&ada), &image((1, 10, 2)))
        .unwrap();
    assert_eq!(again.revision, 2);
    assert_eq!(again.sync, SyncState::Unsynced);
    assert_eq!(
        progress
            .save(&progress.as_user(&ada), &image((1, 10, 3)))
            .unwrap()
            .revision,
        3
    );
}

#[test]
fn the_highest_page_wins() {
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 6)))
        .unwrap();
    let back = progress
        .save(&progress.as_user(&ada), &image((1, 10, 2)))
        .unwrap();
    assert_eq!(back.page, 6);
    let forward = progress
        .save(&progress.as_user(&ada), &image((1, 10, 7)))
        .unwrap();
    assert_eq!(forward.page, 7);
}

#[test]
fn completed_never_goes_back_to_reading() {
    let progress = progress();
    let ada = user(ADA);
    let last = progress
        .save(&progress.as_user(&ada), &image((1, 10, 9)))
        .unwrap();
    assert_eq!(last.completion, Completion::Completed);
    let back = progress
        .save(&progress.as_user(&ada), &image((1, 10, 1)))
        .unwrap();
    assert_eq!(back.completion, Completion::Completed);
    assert_eq!(back.page, 9);
}

#[test]
fn a_text_chapter_is_completed_on_open() {
    let progress = progress();
    let ada = user(ADA);
    let row = progress
        .save(
            &progress.as_user(&ada),
            &save(Spec {
                book: 1,
                chapter: 1,
                kind: ChapterKind::Text,
                total_pages: None,
                page: 0,
            }),
        )
        .unwrap();
    assert_eq!(row.completion, Completion::Completed);
}

#[test]
fn the_last_page_of_an_image_chapter_is_completed_and_the_one_before_is_not() {
    let progress = progress();
    let ada = user(ADA);
    let before = progress
        .save(&progress.as_user(&ada), &image((1, 5, 3)))
        .unwrap();
    assert_eq!(before.completion, Completion::Reading);
    let last = progress
        .save(&progress.as_user(&ada), &image((1, 5, 4)))
        .unwrap();
    assert_eq!(last.completion, Completion::Completed);
}

#[test]
fn a_chapter_with_no_known_total_is_never_completed_by_a_page() {
    let progress = progress();
    let ada = user(ADA);
    let row = progress
        .save(
            &progress.as_user(&ada),
            &save(Spec {
                book: 1,
                chapter: 1,
                kind: ChapterKind::Image,
                total_pages: None,
                page: 40,
            }),
        )
        .unwrap();
    assert_eq!(row.completion, Completion::Reading);
}

#[test]
fn the_total_is_kept_when_a_later_save_does_not_know_it() {
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 1)))
        .unwrap();
    let row = progress
        .save(
            &progress.as_user(&ada),
            &save(Spec {
                book: 1,
                chapter: 1,
                kind: ChapterKind::Image,
                total_pages: None,
                page: 2,
            }),
        )
        .unwrap();
    assert_eq!(row.total_pages, Some(10));
}

#[test]
fn the_read_rule_is_eighty_percent_in_integers() {
    // 10 pages: page index 7 is page 8 of 10 = 80%, the boundary; index 6 is 70%.
    assert!(counts_as_read(7, 10, Completion::Reading));
    assert!(!counts_as_read(6, 10, Completion::Reading));
    // 3 pages: 2 of 3 is 66%, 3 of 3 is 100%.
    assert!(!counts_as_read(1, 3, Completion::Reading));
    assert!(counts_as_read(2, 3, Completion::Reading));
    // 5 pages: page 4 of 5 is exactly 80%.
    assert!(counts_as_read(3, 5, Completion::Reading));
    assert!(!counts_as_read(2, 5, Completion::Reading));
}

#[test]
fn the_read_rule_counts_completed_and_ignores_an_unknown_total() {
    assert!(counts_as_read(0, 100, Completion::Completed));
    assert!(!counts_as_read(50, 0, Completion::Reading));
    assert!(counts_as_read(0, 0, Completion::Completed));
    assert!(counts_as_read(u32::MAX, 1, Completion::Reading));
}

#[test]
fn a_saved_row_answers_the_read_rule() {
    let progress = progress();
    let ada = user(ADA);
    let row = progress
        .save(&progress.as_user(&ada), &image((1, 10, 7)))
        .unwrap();
    assert!(row.counts_as_read());
    let other = progress.save(&progress.as_user(&ada), &image((1, 10, 0)));
    assert!(other.unwrap().counts_as_read());
    let fresh = progress
        .save(&progress.as_user(&ada), &image((2, 10, 0)))
        .unwrap();
    assert!(!fresh.counts_as_read());
}

#[test]
fn a_guest_saves_the_same_way() {
    let progress = progress();
    let row = progress
        .save(&progress.as_user(&UserKey::Guest), &image((1, 10, 4)))
        .unwrap();
    assert_eq!(row.page, 4);
    assert_eq!(
        progress.progress(&UserKey::Guest, &chapter(1)).unwrap(),
        Some(row)
    );
}
