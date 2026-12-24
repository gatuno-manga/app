//! The cursor of the chapter list: the server gives the index of the last chapter of a page as
//! base64 text (`BookQueryService.getChapters`), and the cache reads and writes the same form, so
//! a cursor from the server pages through the cached list.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;

/// The cursor that follows a chapter of this index.
pub(super) fn encode(index: f64) -> String {
    STANDARD.encode(index.to_string())
}

/// The index a cursor stands for. `None` for text that is not a cursor, which the server reads
/// as no cursor too.
pub(super) fn decode(cursor: &str) -> Option<f64> {
    let bytes = STANDARD.decode(cursor).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    // `f64::parse` takes "inf" and "NaN", which are not an index (JS `Number` reads "inf" as NaN).
    text.parse::<f64>().ok().filter(|index| index.is_finite())
}

#[cfg(test)]
mod tests {
    use super::{decode, encode};

    #[test]
    fn it_reads_the_cursor_of_the_api_docs() {
        assert_eq!(encode(100.0), "MTAw");
        assert_eq!(decode("MTAwLjA="), Some(100.0));
    }

    #[test]
    fn an_index_survives_the_round_trip() {
        let indexes = [1.0, 12.0, 100.5, 0.25, 1234.0];
        assert_eq!(
            indexes.map(|index| decode(&encode(index))),
            indexes.map(Some)
        );
    }

    #[test]
    fn text_that_is_not_a_cursor_is_none() {
        assert_eq!(decode("!!"), None);
        assert_eq!(decode("YWJj"), None);
        // "inf", "-inf" and "NaN".
        assert_eq!(decode("aW5m"), None);
        assert_eq!(decode("LWluZg=="), None);
        assert_eq!(decode("TmFO"), None);
    }
}
