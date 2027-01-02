//! The queries of continue reading (`READ-C27`) and the read marks.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use common::{ADA, Spec, book, chapter, chapter_ref, image, opened, progress, save, user};
use gatuno_content::ChapterKind;
use gatuno_progress::{SyncState, UserKey};

#[test]
fn the_last_read_chapter_is_the_one_saved_most_recently() {
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 1)))
        .unwrap();
    progress
        .save(&progress.as_user(&ada), &image((2, 10, 1)))
        .unwrap();
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 2)))
        .unwrap();
    let last = progress.last_read(&ada, &book(1)).unwrap().unwrap();
    assert_eq!(last.chapter, chapter(1));
    assert_eq!(progress.last_read(&ada, &book(2)).unwrap(), None);
}

#[test]
fn all_progress_of_a_book_is_listed_most_recent_first_and_only_that_book() {
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 1)))
        .unwrap();
    progress
        .save(&progress.as_user(&ada), &image((2, 10, 1)))
        .unwrap();
    progress
        .save(
            &progress.as_user(&ada),
            &save(Spec {
                book: 2,
                chapter: 3,
                kind: ChapterKind::Image,
                total_pages: Some(4),
                page: 1,
            }),
        )
        .unwrap();
    let rows = progress.book_progress(&ada, &book(1)).unwrap();
    let chapters: Vec<_> = rows.into_iter().map(|row| row.chapter).collect();
    assert_eq!(chapters, [chapter(2), chapter(1)]);
}

#[test]
fn the_recent_books_are_unique_ordered_and_at_most_ten() {
    let progress = progress();
    let ada = user(ADA);
    for number in 1..=12 {
        progress
            .save(&progress.as_user(&ada), &opened(number, number))
            .unwrap();
    }
    // Reading book 3 again brings it to the front without a second entry.
    progress
        .save(&progress.as_user(&ada), &opened(3, 40))
        .unwrap();
    let recent = progress.recent_books(&ada).unwrap();
    assert_eq!(recent.len(), 10);
    assert_eq!(recent.first(), Some(&book(3)));
    assert_eq!(recent.get(1), Some(&book(12)));
    assert!(!recent.contains(&book(1)));
}

#[test]
fn a_guest_has_the_recent_books_of_the_device() {
    let progress = progress();
    progress
        .save(&progress.as_user(&UserKey::Guest), &image((1, 10, 1)))
        .unwrap();
    assert_eq!(progress.recent_books(&UserKey::Guest).unwrap().len(), 1);
}

#[test]
fn a_read_mark_is_one_row_per_user_and_chapter_with_a_revision() {
    let progress = progress();
    let ada = user(ADA);
    let first = progress
        .mark_read(&progress.as_user(&ada), &chapter_ref(1, 1))
        .unwrap();
    assert_eq!((first.revision, first.sync), (1, SyncState::Unsynced));
    let second = progress
        .mark_read(&progress.as_user(&ada), &chapter_ref(1, 1))
        .unwrap();
    assert_eq!(second.revision, 2);
    progress
        .mark_read(&progress.as_user(&ada), &chapter_ref(1, 2))
        .unwrap();
    assert_eq!(progress.read_marks(&ada, &book(1)).unwrap().len(), 2);
    assert_eq!(progress.read_mark(&ada, &chapter(1)).unwrap(), Some(second));
    assert_eq!(progress.unsynced_read_marks(&ada).unwrap().len(), 2);
}

#[test]
fn a_signed_in_users_rows_are_queued_for_sending() {
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 1)))
        .unwrap();
    assert_eq!(progress.unsynced_progress(&ada).unwrap().len(), 1);
}

#[test]
fn a_guests_read_mark_is_stored_under_the_guest_key_and_never_queued() {
    let progress = progress();
    let mark = progress
        .mark_read(&progress.as_user(&UserKey::Guest), &chapter_ref(1, 1))
        .unwrap();
    assert_eq!(mark.revision, 1);
    assert_eq!(
        progress.read_mark(&UserKey::Guest, &chapter(1)).unwrap(),
        Some(mark)
    );
    progress
        .save(&progress.as_user(&UserKey::Guest), &image((1, 10, 1)))
        .unwrap();
    assert!(
        progress
            .unsynced_read_marks(&UserKey::Guest)
            .unwrap()
            .is_empty()
    );
    assert!(
        progress
            .unsynced_progress(&UserKey::Guest)
            .unwrap()
            .is_empty()
    );
    assert_eq!(progress.read_mark(&user(ADA), &chapter(1)).unwrap(), None);
}
