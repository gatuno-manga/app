//! The order of the rows.
//!
//! The size of a book grows while it downloads, so a list that is sorted at every change would move
//! its rows under the finger. The rows on the page keep their order: a book that appears goes to its
//! place among them, and the whole is sorted again only when the user asks for an order or comes
//! back to the page.

use std::cmp::Reverse;
use std::collections::HashMap;

use gatuno_core::BookId;

use crate::domain::page::Item;

/// How the rows are sorted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sort {
    /// What takes the most first.
    #[default]
    Largest,
    /// By title, from A to Z; a book with no title known is last.
    Title,
    /// The book a chapter was queued for last first.
    Newest,
}

/// The order the rows have now.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Arrangement {
    sort: Sort,
    shown: Vec<BookId>,
}

/// What an item is sorted by: its size, whether its title is not known, the title, and its place
/// among the newest.
type Key = (Reverse<u64>, bool, String, usize);

fn key(sort: Sort, (place, item): (usize, &Item)) -> Key {
    // Folded as the title order of the books list is.
    let title = item.title().unwrap_or_default().to_lowercase();
    let size = item.holding.size.get();
    match sort {
        Sort::Largest => (Reverse(size), item.face.is_none(), title, place),
        Sort::Title => (Reverse(0), item.face.is_none(), title, place),
        Sort::Newest => (Reverse(0), false, String::new(), place),
    }
}

impl Arrangement {
    /// The order of `sort`, which the next [`Arrangement::arrange`] gives.
    #[must_use]
    pub const fn by(sort: Sort) -> Self {
        Self {
            sort,
            shown: Vec::new(),
        }
    }

    /// How the rows are sorted.
    #[must_use]
    pub const fn sort(&self) -> Sort {
        self.sort
    }

    /// Puts `items`, which come with the newest first, in order, and keeps that order.
    pub fn arrange(&mut self, items: Vec<Item>) -> Vec<Item> {
        let shown = self.shown.iter().enumerate();
        let places: HashMap<&BookId, usize> = shown.map(|(place, book)| (book, place)).collect();
        let keyed = items.into_iter().enumerate();
        let keyed = keyed.map(|(place, item)| (key(self.sort, (place, &item)), item));
        let (mut rows, mut new): (Vec<_>, Vec<_>) =
            keyed.partition(|(_, item)| places.contains_key(&item.holding.book));
        rows.sort_by_key(|(_, item)| places.get(&item.holding.book).copied());
        new.sort_by(|(one, _), (other, _)| one.cmp(other));
        let rows = new.into_iter().fold(rows, insert);
        let arranged: Vec<Item> = rows.into_iter().map(|(_, item)| item).collect();
        let books = arranged.iter().map(|item| item.holding.book.clone());
        self.shown = books.collect();
        arranged
    }
}

/// Puts `new` before the first of `rows` that sorts after it.
fn insert(mut rows: Vec<(Key, Item)>, new: (Key, Item)) -> Vec<(Key, Item)> {
    let place = rows.iter().position(|(key, _)| *key > new.0);
    rows.insert(place.unwrap_or(rows.len()), new);
    rows
}
