//! The sensitive-content rule on a list query and on its answer (`BOOK-C9`).
//!
//! With the value at hidden the query asks for the `Safe` class only. That is the only filter
//! the rule ever sends, so the class ids the server also takes (#708) never come into it; with
//! the value at shown the caller's filter goes through unchanged.
//!
//! The answer is checked too: the server ignores the filter when the query has a search text
//! (gatuno-manga/api#138), and the value can change while the request runs.

use std::borrow::Cow;

use gatuno_preferences::SensitiveContent;

use crate::domain::{Book, BookPage, ListQuery};

/// What a hidden value asks for.
const SAFE: &str = "Safe";

/// `query` under the rule: with `Hidden`, the same query whose sensitive-content filter is
/// `Safe` alone, whatever the caller put there.
pub(super) fn apply(query: &ListQuery, value: SensitiveContent) -> Cow<'_, ListQuery> {
    match value {
        SensitiveContent::Shown => Cow::Borrowed(query),
        SensitiveContent::Hidden => Cow::Owned(ListQuery {
            sensitive_content: vec![SAFE.to_owned()],
            ..query.clone()
        }),
    }
}

/// `page` under the rule: with `Hidden`, the books the `Safe` filter lets through
/// ([`Book::is_safe`]), and how many others there were.
pub(super) fn guard(mut page: BookPage, value: SensitiveContent) -> BookPage {
    if value == SensitiveContent::Hidden {
        let answered = page.books.len();
        page.books.retain(Book::is_safe);
        let hidden = answered.saturating_sub(page.books.len());
        page.hidden = u32::try_from(hidden).unwrap_or(u32::MAX);
    }
    page
}
