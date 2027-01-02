//! How far the user is in books, for the cards and the book page.

use std::collections::HashMap;

use gatuno_core::BookId;

use crate::application::progress::Progress;
use crate::domain::{BookPosition, ProgressError, UserKey};

impl Progress {
    /// How far `user` is in each of `books` (#952), in one read of the store. A book with no
    /// progress is not in the answer.
    ///
    /// The one watch is [`Progress::changes`], which wakes on every save and read mark: a caller
    /// that shows positions then reads them again. What the server says comes with a list of
    /// `content`, so a caller reads the positions after it has the list.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn positions(
        &self,
        user: &UserKey,
        books: &[BookId],
    ) -> Result<HashMap<BookId, BookPosition>, ProgressError> {
        self.store.positions(user, books)
    }
}
