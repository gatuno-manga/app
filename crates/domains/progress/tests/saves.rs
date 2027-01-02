//! The local save rules and the read rule.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use common::{ADA, Fixture, Spec, chapter, image, progress, save, user};
use gatuno_content::ChapterKind;
use gatuno_progress::{ChapterProgress, Completion, Scope, SyncState, UserKey, counts_as_read};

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
fn the_newest_save_wins_also_with_a_lower_page() {
    let progress = progress();
    let ada = user(ADA);
    let scope = progress.as_user(&ada);
    progress.save(&scope, &image((1, 12, 9))).unwrap();
    let back = progress.save(&scope, &image((1, 12, 3))).unwrap();
    assert_eq!(
        (back.page, back.revision, back.sync),
        (3, 2, SyncState::Unsynced)
    );
    assert_eq!(progress.progress(&ada, &chapter(1)).unwrap(), Some(back));
    let forward = progress.save(&scope, &image((1, 12, 7))).unwrap();
    assert_eq!(forward.page, 7);
}

#[test]
fn a_last_page_that_came_and_went_completes_the_chapter_and_the_later_page_is_kept() {
    let progress = progress();
    let ada = user(ADA);
    let scope = progress.as_user(&ada);
    let burst = |page, furthest| gatuno_progress::Save {
        furthest,
        ..image((1, 20, page))
    };
    let short = progress.save(&scope, &burst(3, 18)).unwrap();
    assert_eq!((short.page, short.completion), (3, Completion::Reading));
    let row = progress.save(&scope, &burst(17, 19)).unwrap();
    assert_eq!((row.page, row.completion), (17, Completion::Completed));
    assert!(!row.is_finished(), "it goes on at page 17");
}

#[test]
fn an_open_stores_the_first_page_once_and_never_replaces_a_row() {
    let progress = progress();
    let ada = user(ADA);
    let scope = progress.as_user(&ada);
    let first = progress.open(&scope, &image((1, 10, 0))).unwrap();
    assert_eq!(first.map(|row| (row.page, row.revision)), Some((0, 1)));
    let moved = progress.save(&scope, &image((1, 10, 6))).unwrap();
    assert_eq!(progress.open(&scope, &image((1, 10, 0))).unwrap(), None);
    assert_eq!(progress.progress(&ada, &chapter(1)).unwrap(), Some(moved));
    let other = progress.as_user(&user(common::BOB));
    let own = progress.open(&other, &image((1, 10, 2))).unwrap();
    assert_eq!(own.map(|row| row.page), Some(2), "a row is the user's own");
}

#[test]
fn an_open_over_a_row_wakes_nobody_and_one_of_an_old_scope_stores_nothing() {
    let progress = progress();
    let ada = user(ADA);
    let scope = progress.as_user(&ada);
    progress.open(&scope, &image((1, 10, 0))).unwrap();
    let mut changes = progress.changes();
    progress.open(&scope, &image((1, 10, 4))).unwrap();
    let short = std::time::Duration::from_millis(100);
    let quiet = gatuno_testkit::block_on(async {
        tokio::time::timeout(short, changes.changed())
            .await
            .is_err()
    });
    assert!(quiet.unwrap());
    progress.set(&common::scope_at(1, &ada));
    assert!(progress.open(&scope, &image((2, 10, 0))).is_err());
    assert_eq!(progress.progress(&ada, &chapter(2)).unwrap(), None);
}

#[test]
fn a_chapter_is_finished_at_its_last_page_or_completed_with_no_known_total() {
    let row = |page, total_pages, completion| ChapterProgress {
        page,
        total_pages,
        completion,
        ..ChapterProgress::after(None, &image((1, 10, 0)))
    };
    let (reading, completed) = (Completion::Reading, Completion::Completed);
    let cases = [
        (row(9, Some(10), completed), true),
        (row(9, Some(10), reading), true),
        (row(12, Some(10), reading), true),
        (row(8, Some(10), reading), false),
        // Completed and read again.
        (row(3, Some(10), completed), false),
        (row(0, None, completed), true),
        (row(4, Some(0), completed), true),
        (row(4, None, reading), false),
    ];
    for (kept, finished) in cases {
        assert_eq!(kept.is_finished(), finished, "{kept:?}");
    }
    assert_eq!(row(9, Some(10), completed).resume_page(), 0);
    assert_eq!(row(0, None, completed).resume_page(), 0);
    assert_eq!(row(3, Some(10), completed).resume_page(), 3);
    assert_eq!(row(4, None, reading).resume_page(), 4);
}

#[test]
fn a_save_keeps_the_stamp_of_the_server() {
    let stamped = ChapterProgress {
        server_stamp: Some("2027-01-02T03:04:05.678Z".to_owned()),
        sync: SyncState::Synced,
        ..ChapterProgress::after(None, &image((1, 10, 4)))
    };
    let next = ChapterProgress::after(Some(&stamped), &image((1, 10, 2)));
    assert_eq!(next.server_stamp, stamped.server_stamp);
    assert_eq!(next.sync, SyncState::Unsynced);
}

#[test]
fn an_open_that_stores_wakes_the_changes() {
    let progress = progress();
    let scope = progress.as_user(&user(ADA));
    let mut changes = progress.changes();
    progress.open(&scope, &image((1, 10, 0))).unwrap();
    let wait = std::time::Duration::from_secs(5);
    let woken =
        gatuno_testkit::block_on(async { tokio::time::timeout(wait, changes.changed()).await });
    assert_eq!(woken.unwrap().unwrap(), Some(()));
}

#[test]
fn the_number_of_pages_of_the_chapter_says_where_it_resumes() {
    let row = |page, total_pages, completion| ChapterProgress {
        page,
        total_pages,
        completion,
        ..ChapterProgress::after(None, &image((1, 10, 0)))
    };
    let (reading, completed) = (Completion::Reading, Completion::Completed);
    let cases = [
        // It grew: the row was finished and the chapter is not.
        (row(9, Some(10), completed), 14, 9),
        // The row does not know the total, or has another one.
        (row(9, Some(0), reading), 10, 0),
        (row(9, None, reading), 10, 0),
        (row(3, Some(0), completed), 10, 3),
        (row(9, Some(20), reading), 10, 0),
        // It became shorter: the end for who was not finished, the top for who was.
        (row(7, Some(10), reading), 5, 4),
        (row(9, Some(10), completed), 5, 0),
        // Nothing to count.
        (row(4, Some(10), reading), 0, 4),
        (row(0, None, completed), 0, 0),
    ];
    for (kept, pages, page) in cases {
        assert_eq!(kept.resume_page_in(pages), page, "{kept:?} in {pages}");
    }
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
    assert_eq!(back.page, 1);
}

#[test]
fn a_text_chapter_is_not_completed_on_open() {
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
    assert_eq!(row.completion, Completion::Reading);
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
    assert!(
        !other.unwrap().counts_as_read(),
        "back at the start; the read mark is what stays"
    );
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

fn without_total(page: u32) -> gatuno_progress::Save {
    save(Spec {
        book: 1,
        chapter: 1,
        kind: ChapterKind::Image,
        total_pages: None,
        page,
    })
}

#[test]
fn the_last_page_completes_over_the_stored_total_when_the_save_omits_it() {
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 1)))
        .unwrap();
    let before = progress
        .save(&progress.as_user(&ada), &without_total(8))
        .unwrap();
    assert_eq!(before.completion, Completion::Reading);
    let last = progress
        .save(&progress.as_user(&ada), &without_total(9))
        .unwrap();
    assert_eq!(
        (last.total_pages, last.completion),
        (Some(10), Completion::Completed)
    );
}

#[test]
fn a_total_in_the_save_wins_over_the_stored_one() {
    let progress = progress();
    let ada = user(ADA);
    progress
        .save(&progress.as_user(&ada), &image((1, 10, 1)))
        .unwrap();
    let row = progress
        .save(&progress.as_user(&ada), &image((1, 5, 4)))
        .unwrap();
    assert_eq!(
        (row.total_pages, row.completion),
        (Some(5), Completion::Completed)
    );
}

#[test]
fn the_read_rule_boundary_at_a_large_total() {
    // 1000 pages: 800 pages read is exactly 80%, which is index 799; index 798 is 79.9%.
    assert!(!counts_as_read(798, 1000, Completion::Reading));
    assert!(counts_as_read(799, 1000, Completion::Reading));
    let progress = progress();
    let ada = user(ADA);
    let short = progress
        .save(&progress.as_user(&ada), &image((1, 1000, 798)))
        .unwrap();
    assert!(!short.counts_as_read());
    let enough = progress
        .save(&progress.as_user(&ada), &image((1, 1000, 799)))
        .unwrap();
    assert!(enough.counts_as_read());
    assert_eq!(enough.completion, Completion::Reading);
}

#[test]
fn the_revision_saturates_instead_of_wrapping() {
    let existing = ChapterProgress::after(None, &image((1, 10, 1)));
    let worn = ChapterProgress {
        revision: u64::MAX,
        ..existing
    };
    let next = ChapterProgress::after(Some(&worn), &image((1, 10, 2)));
    assert_eq!(next.revision, u64::MAX);
    assert_eq!(next.sync, SyncState::Unsynced);
}

const THREADS: u32 = 4;
const PER_THREAD: u32 = 25;

fn hammer(progress: &Fixture, scope: &Scope, thread: u32) {
    (0..PER_THREAD).for_each(|step| {
        let page = thread.saturating_mul(PER_THREAD).saturating_add(step);
        progress.save(scope, &image((1, 1000, page))).unwrap();
    });
}

#[test]
fn concurrent_saves_lose_no_revision_and_keep_the_last_page_of_a_thread() {
    let progress = progress();
    let ada = user(ADA);
    let scope = progress.as_user(&ada);
    let (shared, scope) = (&progress, &scope);
    std::thread::scope(|threads| {
        (0..THREADS).for_each(|thread| drop(threads.spawn(move || hammer(shared, scope, thread))));
    });
    let row = progress.progress(&ada, &chapter(1)).unwrap().unwrap();
    assert_eq!(row.revision, u64::from(THREADS.saturating_mul(PER_THREAD)));
    // The save stored last is the last one of its thread.
    assert_eq!(row.page % PER_THREAD, PER_THREAD.saturating_sub(1));
}

#[test]
fn a_stored_save_or_read_mark_wakes_the_changes_and_a_refused_one_does_not() {
    let progress = progress();
    let ada = user(ADA);
    let scope = progress.as_user(&ada);
    let mut changes = progress.changes();
    progress.save(&scope, &image((1, 10, 0))).unwrap();
    progress
        .mark_read(&scope, &common::chapter_ref(1, 1))
        .unwrap();
    progress.set(&common::scope_at(1, &ada));
    assert!(progress.save(&scope, &image((1, 10, 1))).is_err());
    let (woken, quiet) = gatuno_testkit::block_on(async {
        let wait = std::time::Duration::from_secs(5);
        let woken = tokio::time::timeout(wait, changes.changed()).await;
        // The two stored writes are one wake: the revision is read at the latest, and the
        // refused save adds none.
        let short = std::time::Duration::from_millis(100);
        (woken, tokio::time::timeout(short, changes.changed()).await)
    })
    .unwrap();
    assert_eq!(woken.unwrap(), Some(()));
    assert!(quiet.is_err(), "a stale save changes nothing");
}

#[test]
fn a_text_chapter_is_completed_by_its_end_and_not_by_its_last_page() {
    let save = |furthest| {
        let mut save = common::image((1, 5, 4));
        save.target.kind = gatuno_content::ChapterKind::Text;
        save.furthest = furthest;
        save
    };
    let last_page = ChapterProgress::after(None, &save(4));
    assert_eq!(last_page.completion, Completion::Reading);
    assert_eq!((last_page.page, last_page.is_finished()), (4, true));
    let end = ChapterProgress::after(None, &save(5));
    assert_eq!((end.page, end.completion), (4, Completion::Completed));
}
