//! The address pass: URLs with credentials, query strings, and the path of an account
//! (`users/<id>/...`), which the api uses for its topics.

use crate::redact::MARKER;

/// What replaces the query string of a URL.
const QUERY_MARKER: &str = "?[redacted]";
/// The path segment before the id of an account.
const USERS: &str = "users/";
/// The segment that stands for the signed-in user and names nobody.
const SELF_SEGMENT: &str = "me";

/// Runs the pass over a text. An address runs to the next space, double quote or angle bracket:
/// a password and a query value may hold a comma, a parenthesis or an apostrophe.
#[must_use]
pub fn scrub_addresses(input: &str) -> String {
    input.split_inclusive(ends_address).map(scrub_run).collect()
}

/// Characters no address holds.
const fn ends_address(character: char) -> bool {
    character.is_whitespace() || matches!(character, '"' | '<' | '>')
}

/// Rewrites one run of characters and keeps the one that ended it.
fn scrub_run(run: &str) -> String {
    let text = run.trim_end_matches(ends_address);
    let end = run.get(text.len()..).unwrap_or_default();
    format!("{}{end}", scrub_accounts(&scrub_url(text)))
}

/// Drops the query string and the fragment of a URL, and the whole URL when it carries a user
/// name and password. A path without a host loses its query string too.
fn scrub_url(text: &str) -> String {
    let Some(colon) = text.find("://") else {
        return cut_at(text, path_query(text), QUERY_MARKER);
    };
    let after = text.get(colon..).unwrap_or_default();
    if after.contains('@') {
        return cut_at(text, Some(scheme_start(text, colon)), MARKER);
    }
    let query = after
        .find(['?', '#'])
        .map(|index| colon.saturating_add(index));
    cut_at(text, query, QUERY_MARKER)
}

/// Replaces the text from `start` by the marker.
fn cut_at(text: &str, start: Option<usize>, marker: &str) -> String {
    start
        .and_then(|index| text.get(..index))
        .map_or_else(|| text.to_owned(), |head| format!("{head}{marker}"))
}

/// Where the scheme that ends at `colon` starts.
fn scheme_start(text: &str, colon: usize) -> usize {
    let head = text.get(..colon).unwrap_or_default();
    head.trim_end_matches(|character: char| {
        character.is_ascii_alphanumeric() || matches!(character, '+' | '-' | '.')
    })
    .len()
}

/// Where the query string of `/path?key=value` starts.
fn path_query(text: &str) -> Option<usize> {
    let (path, query) = text.split_once('?')?;
    (path.contains('/') && query.contains('=')).then_some(path.len())
}

/// Replaces the segment after each `users/`, unless it is `me`.
fn scrub_accounts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((head, tail)) = rest.split_once(USERS) {
        let (segment, left) = first_segment(tail);
        out.extend([head, USERS, shown(head, segment)]);
        rest = left;
    }
    out.push_str(rest);
    out
}

/// What the log shows for the segment after `head` and `users/`.
fn shown<'text>(head: &str, segment: &'text str) -> &'text str {
    if names_nobody(segment) || ends_word(head) {
        return segment;
    }
    MARKER
}

/// Whether what follows `head` goes on with its last word, as the `users/` of `superusers/`.
fn ends_word(head: &str) -> bool {
    head.ends_with(|last: char| last.is_ascii_alphanumeric())
}

/// Splits a path after its first segment.
fn first_segment(path: &str) -> (&str, &str) {
    let end = path.find(|character: char| {
        !(character.is_alphanumeric() || matches!(character, '-' | '_' | '.' | '%' | '~' | '@'))
    });
    path.split_at_checked(end.unwrap_or(path.len()))
        .unwrap_or((path, ""))
}

/// Whether a segment after `users/` is not an id.
fn names_nobody(segment: &str) -> bool {
    segment.is_empty() || segment == SELF_SEGMENT
}

#[cfg(test)]
mod tests {
    use super::scrub_addresses;

    fn becomes((raw, clean): (&str, &str)) {
        assert_eq!(scrub_addresses(raw), clean);
    }

    #[test]
    fn an_address_with_a_comma_goes_whole() {
        [
            "to https://ana:hun,ter2@host.example/x ok",
            "to https://ana:hun(ter;2'@host.example/x ok",
            "to mqtts://ana@host.example ok",
        ]
        .into_iter()
        .map(|raw| (raw, "to [redacted] ok"))
        .for_each(becomes);
    }

    #[test]
    fn a_query_with_a_comma_goes_whole() {
        [
            (
                "https://h.example/a?q=one,two#f 200",
                "https://h.example/a?[redacted] 200",
            ),
            (
                "(url=https://h.example/a) 200",
                "(url=https://h.example/a) 200",
            ),
            ("GET /books?search=one,two 200", "GET /books?[redacted] 200"),
            ("retry and/or? yes", "retry and/or? yes"),
        ]
        .into_iter()
        .for_each(becomes);
    }

    #[test]
    fn the_id_after_users_is_replaced() {
        [
            ("users/1-a/progress", "users/[redacted]/progress"),
            (
                r#"["users/1-a/b","users/2"]"#,
                r#"["users/[redacted]/b","users/[redacted]"]"#,
            ),
            (
                "https://h/users/1/avatar",
                "https://h/users/[redacted]/avatar",
            ),
            ("GET /users/me/avatar 200", "GET /users/me/avatar 200"),
            ("superusers/1", "superusers/1"),
        ]
        .into_iter()
        .for_each(becomes);
    }
}
