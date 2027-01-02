//! The reading history, in pages.

use crate::application::progress::Progress;
use crate::domain::{HistoryPage, HistoryQuery, ProgressError, UserKey};

impl Progress {
    /// The history of `user` (#132), newest first: one entry per book and day, in whole days, at
    /// least `query.wanted` entries unless the history ends.
    ///
    /// A signed-in user also reads the guest's rows that a first pull would adopt, as every other
    /// read does. No other account's row is read.
    ///
    /// # Errors
    /// [`ProgressError`] when the store failed.
    pub fn history(
        &self,
        user: &UserKey,
        query: HistoryQuery,
    ) -> Result<HistoryPage, ProgressError> {
        self.store.history(user, query)
    }
}
