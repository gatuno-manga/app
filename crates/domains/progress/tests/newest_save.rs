//! The newest save wins, for any saves in any order, and no clock decides which one that is.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

use std::collections::HashMap;

use common::{ADA, book, chapter, image, progress, user};
use gatuno_content::ChapterKind;
use gatuno_progress::{ChapterProgress, Completion, SyncState};
use proptest::prelude::*;

const PAGES: u32 = 12;

/// Pages of one chapter of [`PAGES`], in the order they are saved.
fn pages() -> impl Strategy<Value = Vec<u32>> {
    proptest::collection::vec(0..PAGES, 1..30)
}

/// Saves of four chapters of one book: the chapter and the page, in the order they are saved.
fn saves() -> impl Strategy<Value = Vec<(u32, u32)>> {
    proptest::collection::vec((1_u32..5, 0..PAGES), 1..30)
}

fn applied(pages: &[u32]) -> ChapterProgress {
    let after = |row: Option<ChapterProgress>, page: &u32| {
        Some(ChapterProgress::after(
            row.as_ref(),
            &image((1, PAGES, *page)),
        ))
    };
    pages.iter().fold(None, after).unwrap()
}

proptest! {
    #[test]
    fn a_row_has_the_page_of_the_save_applied_last(pages in pages()) {
        let row = applied(&pages);
        prop_assert_eq!(Some(&row.page), pages.last());
        prop_assert_eq!(row.revision, u64::try_from(pages.len()).unwrap());
        prop_assert_eq!(row.sync, SyncState::Unsynced);
    }

    #[test]
    fn completed_stays_once_the_last_page_was_saved_and_is_never_invented(pages in pages()) {
        let row = applied(&pages);
        let reached = pages.contains(&(PAGES - 1));
        prop_assert_eq!(row.completion == Completion::Completed, reached);
        prop_assert_eq!(row.is_finished(ChapterKind::Image), row.page == PAGES - 1);
    }

    /// The saves come within one tick of any clock, and a clock set back between two of them
    /// could not be told: the order in which the store took them is the only one there is. So
    /// each row has its own last page and the book lists the chapter saved last first.
    #[test]
    fn the_order_of_the_store_decides_and_not_a_time(saves in saves()) {
        let progress = progress();
        let ada = user(ADA);
        let scope = progress.as_user(&ada);
        let mut newest = HashMap::new();
        for (position, (number, page)) in saves.iter().enumerate() {
            progress.save(&scope, &image((*number, PAGES, *page))).unwrap();
            newest.insert(*number, (position, *page));
        }
        let mut expected: Vec<_> = newest.into_iter().collect();
        expected.sort_by_key(|(_, (position, _))| std::cmp::Reverse(*position));
        let expected: Vec<_> = expected
            .into_iter()
            .map(|(number, (_, page))| (chapter(number), page))
            .collect();
        let rows = progress.book_progress(&ada, &book(1)).unwrap();
        let listed: Vec<_> = rows.into_iter().map(|row| (row.chapter, row.page)).collect();
        prop_assert_eq!(listed, expected);
    }
}
