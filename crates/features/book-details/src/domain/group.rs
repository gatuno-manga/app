//! The chapters of one number in several languages, as one group (#1044).
//!
//! The rows stay one list in the order of the server, which puts the languages of a number one
//! after the other, also across pages. The first row of a group says what its heading draws; a
//! row that changes changes no other one.

use std::collections::HashSet;

use crate::domain::model::ChapterRow;
use crate::domain::shelf::Pick;

/// Where a group stands in the selection: what the box of its heading shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupPick {
    /// No chapter of it can be picked.
    Unavailable,
    /// None of those that can be is picked.
    Unpicked,
    /// Some of them are.
    Mixed,
    /// Every one of them is.
    Picked,
}

/// Where a row stands among the chapters of its number.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub enum Group {
    /// The number is in one language: a row of its own.
    #[default]
    Single,
    /// The first row of a group, which the heading goes over.
    Head {
        /// The languages of the group, each once, in the order of the rows.
        languages: Vec<String>,
        /// The box of the heading.
        pick: GroupPick,
    },
    /// One more row of the group of the head before it.
    Member,
}

/// Whether two rows are of one number.
#[must_use]
pub fn same_number(left: f64, right: f64) -> bool {
    left.total_cmp(&right).is_eq()
}

/// `rows`, in the order of the list, with their groups marked. The pick of each row must be set.
#[must_use]
pub fn grouped(mut rows: Vec<ChapterRow>) -> Vec<ChapterRow> {
    for number in rows.chunk_by_mut(|left, right| same_number(left.index, right.index)) {
        mark(number);
    }
    rows
}

fn mark(number: &mut [ChapterRow]) {
    let languages = languages_of(number);
    if languages.len() < 2 {
        return;
    }
    let pick = pick_of(number);
    let mut rows = number.iter_mut();
    if let Some(head) = rows.next() {
        head.group = Group::Head { languages, pick };
    }
    rows.for_each(|row| row.group = Group::Member);
}

fn languages_of(number: &[ChapterRow]) -> Vec<String> {
    let mut seen = HashSet::new();
    let first = number.iter().filter(|row| seen.insert(&row.language_code));
    first.map(|row| row.language_code.clone()).collect()
}

fn pick_of(number: &[ChapterRow]) -> GroupPick {
    let picked = number.iter().filter(|row| row.pick == Pick::Picked).count();
    let unpicked = number
        .iter()
        .filter(|row| row.pick == Pick::Unpicked)
        .count();
    match (picked, unpicked) {
        (0, 0) => GroupPick::Unavailable,
        (0, _) => GroupPick::Unpicked,
        (_, 0) => GroupPick::Picked,
        _ => GroupPick::Mixed,
    }
}
