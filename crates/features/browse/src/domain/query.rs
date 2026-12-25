//! What the list is asked for: the search text, the sort and the filter.

use std::time::Duration;

use gatuno_content::ListQuery;

use crate::domain::filter::Filter;
use crate::domain::sort::Sort;

/// Books per page (`BOOK-C1`).
pub const PAGE_SIZE: u32 = 20;

/// How long a change of the search text waits for another before it asks (`BOOK-G3`). v0.4.1
/// asked on every keystroke.
pub const DEBOUNCE: Duration = Duration::from_millis(300);

/// The query of the list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Query {
    /// The text the user typed, as typed.
    pub search: String,
    /// The sort.
    pub sort: Sort,
    /// The applied filter.
    pub filter: Filter,
}

impl Query {
    /// What is searched for: the text without its outer spaces.
    #[must_use]
    pub fn term(&self) -> &str {
        self.search.trim()
    }

    /// The request for `page` (from 1): the sort, the search without its outer spaces (none
    /// when nothing is left), the page size and the filter as the user applied it. The content
    /// crate applies the sensitive-content rule itself (`BOOK-C9`).
    #[must_use]
    pub fn page(&self, page: u32) -> ListQuery {
        let (order_by, order) = self.sort.order();
        let search = self.term();
        self.filter.fill(ListQuery {
            page,
            limit: PAGE_SIZE,
            order_by,
            order,
            search: (!search.is_empty()).then(|| search.to_owned()),
            ..ListQuery::default()
        })
    }
}
