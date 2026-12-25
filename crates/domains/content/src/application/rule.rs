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

/// `page` under the rule, as the answer to the query `sent`: with `Hidden`, the books that pass and
/// how many others there were.
pub(super) fn guard(mut page: BookPage, sent: &ListQuery, value: SensitiveContent) -> BookPage {
    if value == SensitiveContent::Hidden {
        let answered = page.books.len();
        page.books.retain(|book| passes(book, sent));
        let hidden = answered.saturating_sub(page.books.len());
        page.hidden = u32::try_from(hidden).unwrap_or(u32::MAX);
    }
    page
}

/// A book with a class never passes. One whose classes the server did not send, as every released
/// api does up to v1.18.1, passes when the server chose it by the `Safe` filter.
fn passes(book: &Book, sent: &ListQuery) -> bool {
    book.relations.as_ref().map_or_else(
        || filtered(sent),
        |known| known.sensitive_content.is_empty(),
    )
}

/// Whether the server applied the `Safe` filter alone: it was asked to, and not in a search.
fn filtered(sent: &ListQuery) -> bool {
    let text = sent.search.as_deref().unwrap_or_default();
    sent.sensitive_content == [SAFE] && text.trim().is_empty()
}
