//! The sensitive-content rule on a list query (`BOOK-C9`).
//!
//! With the value at hidden the query asks for the `Safe` class only. That is the only filter
//! the rule ever sends, so the class ids the server also takes (#708) never come into it; with
//! the value at shown the caller's filter goes through unchanged.

use std::borrow::Cow;

use gatuno_preferences::SensitiveContent;

use crate::domain::ListQuery;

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
