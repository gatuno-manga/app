//! The reading history (#132): one entry per book and day, in pages of whole days.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::time::{SystemTime, UNIX_EPOCH};

use common::{ADA, BOB, Fixture, chapter, opened, progress, user};
use gatuno_progress::{HistoryCursor, HistoryEntry, HistoryPage, HistoryQuery, UserKey, Zone};

const UTC: Zone = Zone::Offset { minutes: 0 };
const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
/// 2027-01-02T00:00:00Z, and its day number.
const MIDNIGHT: i64 = 1_798_848_000_000;
const TODAY: i64 = 20_820;

/// Saves a chapter of a book for `user`, read at `millis`.
fn read(progress: &Fixture, user: &UserKey, (book, number, millis): (u32, u32, i64)) {
    let scope = progress.as_user(user);
    progress.save(&scope, &opened(book, number)).unwrap();
    progress.read_at((user, number), millis);
}

fn query(before: Option<HistoryCursor>, wanted: usize, zone: Zone) -> HistoryQuery {
    HistoryQuery {
        before,
        wanted,
        zone,
    }
}

fn page(progress: &Fixture, user: &UserKey, zone: Zone) -> HistoryPage {
    progress.history(user, query(None, 100, zone)).unwrap()
}

/// The chapter, the day and the others of each entry.
fn told(entries: &[HistoryEntry]) -> Vec<(String, i64, u32)> {
    let each = |entry: &HistoryEntry| {
        let chapter = entry.row.chapter.as_str().to_owned();
        (chapter, entry.day, entry.others)
    };
    entries.iter().map(each).collect()
}

fn entry(number: u32, day: i64, others: u32) -> (String, i64, u32) {
    (chapter(number).as_str().to_owned(), day, others)
}

#[test]
fn a_day_has_one_entry_per_book_with_the_chapter_read_last_and_the_count_of_the_others() {
    let progress = progress();
    let ada = user(ADA);
    read(&progress, &ada, (1, 1, MIDNIGHT + HOUR));
    read(&progress, &ada, (2, 2, MIDNIGHT + 2 * HOUR));
    read(&progress, &ada, (1, 3, MIDNIGHT + 3 * HOUR));
    read(&progress, &ada, (1, 4, MIDNIGHT + HOUR / 2));
    // The same book on the day before is another entry.
    read(&progress, &ada, (1, 5, MIDNIGHT - HOUR));

    let found = page(&progress, &ada, UTC);

    assert_eq!(
        told(&found.entries),
        [
            entry(3, TODAY, 2),
            entry(2, TODAY, 0),
            entry(5, TODAY - 1, 0)
        ]
    );
    assert_eq!(found.next, None);
}

#[test]
fn midnight_of_the_zone_cuts_the_day() {
    let progress = progress();
    let ada = user(ADA);
    read(&progress, &ada, (1, 1, MIDNIGHT - 60_000));
    read(&progress, &ada, (1, 2, MIDNIGHT + 60_000));

    let utc = page(&progress, &ada, UTC);
    assert_eq!(
        told(&utc.entries),
        [entry(2, TODAY, 0), entry(1, TODAY - 1, 0)]
    );
    // Three hours west, both are on the evening before.
    let west = page(&progress, &ada, Zone::Offset { minutes: -180 });
    assert_eq!(told(&west.entries), [entry(2, TODAY - 1, 1)]);
    // Three hours east, both are on this day.
    let east = page(&progress, &ada, Zone::Offset { minutes: 180 });
    assert_eq!(told(&east.entries), [entry(2, TODAY, 1)]);
}

#[test]
fn a_save_takes_the_time_of_the_device() {
    let progress = progress();
    let ada = user(ADA);
    let now = || {
        let since = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        i64::try_from(since.as_millis()).unwrap()
    };
    let before = now();
    progress
        .save(&progress.as_user(&ada), &opened(1, 1))
        .unwrap();
    let after = now();

    let found = page(&progress, &ada, UTC);

    let read_at = found.entries[0].read_at_millis;
    // SQLite and the test round to a millisecond on their own.
    let window = before - 5..=after + 5;
    assert!(window.contains(&read_at), "{before} {read_at} {after}");
}

/// Every page of `wanted` entries, together, with the size of each.
fn every_page(
    progress: &Fixture,
    user: &UserKey,
    wanted: usize,
) -> (Vec<HistoryEntry>, Vec<usize>) {
    let mut found = progress.history(user, query(None, wanted, UTC)).unwrap();
    let mut sizes = vec![found.entries.len()];
    let mut paged = std::mem::take(&mut found.entries);
    while let Some(before) = found.next {
        found = progress
            .history(user, query(Some(before), wanted, UTC))
            .unwrap();
        sizes.push(found.entries.len());
        paged.append(&mut found.entries);
    }
    (paged, sizes)
}

#[test]
fn pages_end_with_a_whole_day_and_together_are_the_whole_history() {
    let progress = progress();
    let ada = user(ADA);
    // Five days with two books each, and a second chapter of the first book.
    for day in 0..5_u32 {
        let noon = MIDNIGHT - i64::from(day) * DAY;
        read(&progress, &ada, (1, day * 3 + 1, noon + HOUR));
        read(&progress, &ada, (2, day * 3 + 2, noon + 2 * HOUR));
        read(&progress, &ada, (1, day * 3 + 3, noon + 3 * HOUR));
    }
    let all = page(&progress, &ada, UTC).entries;
    assert_eq!(all.len(), 10);

    let (paged, sizes) = every_page(&progress, &ada, 3);
    // Three wanted, and the second day is finished.
    assert_eq!(sizes, [4, 4, 2]);
    assert_eq!(paged, all);
}

#[test]
fn rows_of_one_millisecond_are_not_lost_between_pages() {
    let progress = progress();
    let ada = user(ADA);
    read(&progress, &ada, (1, 1, MIDNIGHT + HOUR));
    read(&progress, &ada, (2, 2, MIDNIGHT - HOUR));
    read(&progress, &ada, (3, 3, MIDNIGHT - HOUR));

    let first = progress.history(&ada, query(None, 1, UTC)).unwrap();
    let rest = progress.history(&ada, query(first.next, 10, UTC)).unwrap();

    assert_eq!(told(&first.entries), [entry(1, TODAY, 0)]);
    assert_eq!(
        told(&rest.entries),
        [entry(3, TODAY - 1, 0), entry(2, TODAY - 1, 0)]
    );
}

#[test]
fn no_row_of_another_account_is_in_the_history() {
    let progress = progress();
    let (ada, bob) = (user(ADA), user(BOB));
    read(&progress, &ada, (1, 1, MIDNIGHT));
    read(&progress, &bob, (2, 2, MIDNIGHT));

    assert_eq!(
        told(&page(&progress, &ada, UTC).entries),
        [entry(1, TODAY, 0)]
    );
    assert_eq!(
        told(&page(&progress, &bob, UTC).entries),
        [entry(2, TODAY, 0)]
    );
    assert!(page(&progress, &UserKey::Guest, UTC).entries.is_empty());
}

#[test]
fn a_user_also_reads_the_guests_rows_where_they_have_none() {
    let progress = progress();
    let ada = user(ADA);
    read(&progress, &UserKey::Guest, (1, 1, MIDNIGHT + HOUR));
    read(&progress, &UserKey::Guest, (2, 2, MIDNIGHT + 2 * HOUR));
    read(&progress, &ada, (2, 2, MIDNIGHT + 3 * HOUR));

    let found = page(&progress, &ada, UTC).entries;

    assert_eq!(
        told(&found),
        [entry(2, TODAY, 0), entry(1, TODAY, 0)],
        "their own row of chapter 2, the guest's of chapter 1"
    );
    assert_eq!(found[0].read_at_millis, MIDNIGHT + 3 * HOUR);
    assert_eq!(page(&progress, &UserKey::Guest, UTC).entries.len(), 2);
}
