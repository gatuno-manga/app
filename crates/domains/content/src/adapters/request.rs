//! The query string of the list requests.

use gatuno_core::BookId;

use crate::domain::ListQuery;

/// The path and the query of `GET /books` for `query`. A list parameter is repeated, as the
/// API's `ToArray` reads it; a filter that is not set is left out.
pub(super) fn list_target(path: &str, query: &ListQuery) -> String {
    let mut pairs = vec![
        ("page", query.page.to_string()),
        ("limit", query.effective_limit().to_string()),
        ("orderBy", query.order_by.name().to_owned()),
        ("order", query.order.name().to_owned()),
    ];
    pairs.extend(filters(query));
    joined(path, &pairs)
}

/// The path and the query of `GET /books` for the books of `ids`, on one page: the server cuts a
/// page that says no size at 10 books.
pub(super) fn ids_target(path: &str, ids: &[BookId]) -> String {
    let count = u32::try_from(ids.len()).unwrap_or(u32::MAX);
    let limit = count.max(ListQuery::MIN_LIMIT);
    let mut pairs = vec![("limit", limit.to_string())];
    pairs.extend(ids.iter().map(|each| ("ids", each.as_str().to_owned())));
    joined(path, &pairs)
}

fn joined(path: &str, pairs: &[(&'static str, String)]) -> String {
    let encoded: Vec<String> = pairs
        .iter()
        .map(|(key, value)| format!("{key}={}", encode(value)))
        .collect();
    format!("{path}?{}", encoded.join("&"))
}

fn filters(query: &ListQuery) -> Vec<(&'static str, String)> {
    let mut pairs = Vec::new();
    if let Some(text) = query.search.as_ref().filter(|text| !text.trim().is_empty()) {
        pairs.push(("search", text.clone()));
    }
    if let Some(found) = query.publication {
        pairs.push(("publication", found.year.to_string()));
        pairs.push(("publicationOperator", found.operator.name().to_owned()));
    }
    pairs.extend(
        query
            .types
            .iter()
            .map(|each| ("type", each.name().to_owned())),
    );
    pairs.extend(
        query
            .sensitive_content
            .iter()
            .map(|each| ("sensitiveContent", each.clone())),
    );
    pairs.extend(ids("tags", "tagsLogic", &query.tags));
    pairs.extend(ids("excludeTags", "excludeTagsLogic", &query.exclude_tags));
    pairs.extend(ids("authors", "authorsLogic", &query.authors));
    pairs
}

fn ids(
    key: &'static str,
    logic: &'static str,
    filter: &crate::domain::IdFilter,
) -> Vec<(&'static str, String)> {
    if filter.ids.is_empty() {
        return Vec::new();
    }
    let mut pairs: Vec<_> = filter.ids.iter().map(|each| (key, each.clone())).collect();
    pairs.push((logic, filter.logic.name().to_owned()));
    pairs
}

/// Percent-encodes everything but the unreserved characters of RFC 3986.
pub(super) fn encode(text: &str) -> String {
    text.bytes().map(escape).collect()
}

fn escape(byte: u8) -> String {
    if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
        return char::from(byte).to_string();
    }
    format!("%{byte:02X}")
}

#[cfg(test)]
mod tests {
    use super::{encode, list_target};
    use crate::domain::{
        BookType, ListQuery, Logic, Order, OrderBy, Publication, PublicationOperator,
    };

    #[test]
    fn the_default_query_asks_for_the_first_page_newest_first() {
        assert_eq!(
            list_target("/books", &ListQuery::default()),
            "/books?page=1&limit=20&orderBy=createdAt&order=DESC"
        );
    }

    #[test]
    fn filters_are_repeated_parameters_and_text_is_encoded() {
        let mut query = ListQuery {
            order_by: OrderBy::Title,
            order: Order::Asc,
            search: Some("one piece & co".to_owned()),
            publication: Some(Publication {
                year: 1997,
                operator: PublicationOperator::AtLeast,
            }),
            types: vec![BookType::Manga, BookType::Manhwa],
            sensitive_content: vec!["Safe".to_owned()],
            ..ListQuery::default()
        };
        query.tags.ids = vec!["t1".to_owned(), "t2".to_owned()];
        query.tags.logic = Logic::Any;
        assert_eq!(
            list_target("/books", &query),
            "/books?page=1&limit=20&orderBy=title&order=ASC&search=one%20piece%20%26%20co\
             &publication=1997&publicationOperator=gte&type=manga&type=manhwa\
             &sensitiveContent=Safe&tags=t1&tags=t2&tagsLogic=or"
        );
    }

    #[test]
    fn a_non_ascii_character_is_encoded_byte_by_byte() {
        assert_eq!(encode("é"), "%C3%A9");
    }
}
