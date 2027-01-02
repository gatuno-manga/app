//! The cursor of the chapter list, as api v2.7.0 writes it (`chapter-list-cursor.ts`): base64url
//! of a JSON object naming the order and the language the page was asked with and the index,
//! language and id of its last chapter. The cache reads and writes the same form, so a cursor of
//! the server pages through the cached list and one of the cache is taken by the server.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::{Deserialize, Serialize};

use crate::domain::{Chapter, ChapterQuery, Order};

/// The chapter a page continues after.
#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Position {
    pub(super) index: f64,
    pub(super) language_code: String,
    #[serde(rename = "id")]
    pub(super) chapter_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Payload<'data> {
    order: &'static str,
    language_filter: Option<&'data str>,
    index: f64,
    language_code: &'data str,
    #[serde(rename = "id")]
    chapter_id: &'data str,
}

/// The language the query lists, `None` for every one.
pub(super) fn language_of(query: &ChapterQuery) -> Option<&str> {
    query.language_code.as_deref().filter(|code| *code != "all")
}

/// The cursor that follows `last` in the answer to `query`.
pub(super) fn encode(query: &ChapterQuery, last: &Chapter) -> String {
    let payload = Payload {
        order: match query.order {
            Order::Asc => "ASC",
            Order::Desc => "DESC",
        },
        language_filter: language_of(query),
        index: last.index,
        language_code: &last.language_code,
        chapter_id: last.chapter_id.as_str(),
    };
    URL_SAFE_NO_PAD.encode(serde_json::to_vec(&payload).unwrap_or_default())
}

/// The position a cursor stands for; `None` for text that is not a cursor. JSON has no infinity
/// and no NaN, so the index is a number.
pub(super) fn decode(cursor: &str) -> Option<Position> {
    let bytes = URL_SAFE_NO_PAD.decode(cursor).ok()?;
    serde_json::from_slice(&bytes).ok()
}

#[cfg(test)]
mod tests {
    use base64::Engine as _;
    use base64::engine::general_purpose::URL_SAFE_NO_PAD;

    use super::{Position, decode};

    /// `nextCursor` of `crates/testkit/recorded/chapters-first.json`.
    const RECORDED: &str = "eyJvcmRlciI6IkFTQyIsImxhbmd1YWdlRmlsdGVyIjpudWxsLCJpbmRleCI6Mi41LCJsYW5ndWFnZUNvZGUiOiJwdC1CUiIsImlkIjoiMDE5OTExMTEtMDAwMC03MDAwLTgwMDAtMDAwMDAwMDAwMDAyIn0";

    #[test]
    fn it_reads_the_cursor_the_api_answered() {
        let expected = Position {
            index: 2.5,
            language_code: "pt-BR".to_owned(),
            chapter_id: "01991111-0000-7000-8000-000000000002".to_owned(),
        };
        assert_eq!(decode(RECORDED), Some(expected));
    }

    #[test]
    fn text_that_is_not_a_cursor_is_none() {
        let encoded = |text: &str| URL_SAFE_NO_PAD.encode(text);
        let texts = [
            "!!".to_owned(),
            encoded("abc"),
            encoded("12"),
            encoded(r#"{"index":1e999,"languageCode":"en","id":"a"}"#),
            encoded(r#"{"index":"1","languageCode":"en","id":"a"}"#),
        ];
        assert_eq!(
            texts.map(|text| decode(&text)),
            [const { None::<Position> }; 5]
        );
    }
}
