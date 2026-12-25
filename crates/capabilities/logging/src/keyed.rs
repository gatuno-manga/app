//! The keyed pass: replaces the value that follows the name of a secret or of an account, as
//! `password=x`, `"accessToken":"x"`, `name: Some("x")`, `UserId("x")` or `Cookie: a=1; b=2`.
//!
//! One pass from left to right: no text is read again after a separator, so a long line costs
//! what its length costs.

use crate::redact::{KeyKind, MARKER, key_kind, names_newtype};

/// Runs the pass over a text.
#[must_use]
pub fn scrub_keyed(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(next) = scrub_step(rest, &mut out) {
        rest = next;
    }
    out.push_str(rest);
    out
}

/// Copies the text up to the next separator, and the value after it when the key before it is a
/// secret one, redacted, into `out`; returns the text that is left, or `None` with no separator.
fn scrub_step<'text>(rest: &'text str, out: &mut String) -> Option<&'text str> {
    let index = rest.find(['=', ':', '('])?;
    let (head, tail) = rest.split_at_checked(index)?;
    out.push_str(head);
    let value = tail
        .strip_prefix('(')
        .map_or_else(|| after_separator(head, tail), |_| in_newtype(head, tail));
    let (kept, left) = value.unwrap_or_else(|| tail.split_at_checked(1).unwrap_or((tail, "")));
    out.push_str(kept);
    if value.is_some() {
        out.push_str(MARKER);
    }
    Some(left)
}

/// The value of `UserId("x")` with its parentheses, for the types that name an account.
fn in_newtype<'text>(head: &str, tail: &'text str) -> Option<(&'text str, &'text str)> {
    names_newtype(last_word(head)).then(|| cut(tail, 0, balanced_length(tail)))
}

/// What follows `key=` or `key:`: the text to keep before the value and the text after it.
fn after_separator<'text>(head: &str, tail: &'text str) -> Option<(&'text str, &'text str)> {
    let kind = key_kind(last_word(head.trim_end_matches([' ', '"', '\'', '\\'])))?;
    // `UserId::new` is a path, not a key.
    if tail.starts_with("::") {
        return None;
    }
    let value = tail.trim_start_matches(['=', ':', '>', ' ']);
    let shape = shape_of(value);
    // `name: title` is prose or the text of an error; `name: "Ana"` and `name=Ana` are values.
    if kind == KeyKind::Word && shape == Shape::Bare && tail.starts_with(':') {
        return None;
    }
    let (start, length) = extent(value, kind, shape);
    let lead = tail.len().saturating_sub(value.len());
    Some(cut(tail, lead.saturating_add(start), length))
}

/// Leaves `length` bytes out of `text` at `start`: the text before them and the text after.
fn cut(text: &str, start: usize, length: usize) -> (&str, &str) {
    let end = start.saturating_add(length);
    (
        text.get(..start).unwrap_or_default(),
        text.get(end..).unwrap_or_default(),
    )
}

/// The identifier a text ends with; empty when it ends with something else.
fn last_word(text: &str) -> &str {
    let start = text
        .char_indices()
        .rev()
        .take_while(|(_, character)| is_key_character(*character))
        .last();
    start
        .and_then(|(index, _)| text.get(index..))
        .unwrap_or_default()
}

/// A character of a key: `user_id`, `X-Device-Id`.
const fn is_key_character(character: char) -> bool {
    character.is_ascii_alphanumeric() || matches!(character, '_' | '-')
}

/// How a value is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    /// In quotes, each led by this many backslashes (JSON inside a quoted string).
    Quoted(usize),
    /// A list, an object, or a wrapper such as `Some("x")`.
    Wrapped,
    /// Anything else.
    Bare,
}

/// How `value` is written.
fn shape_of(value: &str) -> Shape {
    let unescaped = value.trim_start_matches('\\');
    if unescaped.starts_with(['"', '\'']) {
        return Shape::Quoted(value.len().saturating_sub(unescaped.len()));
    }
    let after_name = value.trim_start_matches(is_key_character);
    if after_name.starts_with(['(', '[', '{']) || after_name.starts_with(" {") {
        return Shape::Wrapped;
    }
    Shape::Bare
}

/// Where the secret part of a value starts and how many bytes it has.
fn extent(value: &str, kind: KeyKind, shape: Shape) -> (usize, usize) {
    match (shape, kind) {
        (Shape::Quoted(escapes), _) => {
            let start = escapes.saturating_add(1);
            (start, quoted_length(value, start))
        }
        // Header values hold spaces and separators (`Bearer abc`, `a=1; b=2`).
        (_, KeyKind::Header) => (0, value.find('\n').unwrap_or(value.len())),
        (Shape::Wrapped, _) => (0, balanced_length(value)),
        (Shape::Bare, _) => (0, value.find(is_value_end).unwrap_or(value.len())),
    }
}

/// Characters that end a value without quotes.
const fn is_value_end(character: char) -> bool {
    character.is_whitespace() || matches!(character, '&' | ',' | ';' | '"' | '\'' | '}')
}

/// Follows the backslashes of a quoted text to tell its closing quote from a quote inside it.
#[derive(Debug, Clone, Copy)]
struct Quote {
    /// The quote character.
    mark: char,
    /// The backslashes that led the opening quote.
    escapes: usize,
    /// The backslashes just before the character that comes next.
    run: usize,
}

/// Whether `character` closes the quote.
fn closes(quote: &mut Quote, character: char) -> bool {
    if character == '\\' {
        quote.run = quote.run.saturating_add(1);
        return false;
    }
    let run = std::mem::take(&mut quote.run);
    // In plain text two backslashes are one written character; a nested quote is closed by one
    // led by as many backslashes as the opening one.
    let ends = run <= quote.escapes || (quote.escapes == 0 && run.is_multiple_of(2));
    character == quote.mark && ends
}

/// The length of the quoted text whose first character is at `start`; all that is left when
/// the closing quote is missing.
fn quoted_length(value: &str, start: usize) -> usize {
    let (opening, text) = value.split_at_checked(start).unwrap_or_default();
    let mut quote = Quote {
        mark: opening.chars().next_back().unwrap_or('"'),
        escapes: start.saturating_sub(1),
        run: 0,
    };
    text.find(|character| closes(&mut quote, character))
        .unwrap_or(text.len())
}

/// The length of the text up to the bracket that closes its first one, both included; all of it
/// when that bracket is missing. Brackets inside double quotes do not count.
fn balanced_length(text: &str) -> usize {
    let mut nest = Nest::default();
    text.char_indices()
        .find(|(_, character)| ends_nest(&mut nest, *character))
        .map_or(text.len(), |(index, character)| {
            index.saturating_add(character.len_utf8())
        })
}

/// The brackets that are open.
#[derive(Debug, Default)]
struct Nest {
    /// How many.
    depth: usize,
    /// The quote that is open.
    quote: Option<Quote>,
    /// The backslashes just before the character that comes next, outside quotes.
    run: usize,
}

/// Whether `character` closes the first bracket.
fn ends_nest(nest: &mut Nest, character: char) -> bool {
    let Some(quote) = &mut nest.quote else {
        return ends_outside_quotes(nest, character);
    };
    if closes(quote, character) {
        nest.quote = None;
    }
    false
}

/// [`ends_nest`] for a character that is in no quote.
fn ends_outside_quotes(nest: &mut Nest, character: char) -> bool {
    let escapes = std::mem::take(&mut nest.run);
    match character {
        '\\' => nest.run = escapes.saturating_add(1),
        '"' => nest.quote = Some(opened(escapes)),
        '(' | '[' | '{' => nest.depth = nest.depth.saturating_add(1),
        ')' | ']' | '}' => nest.depth = nest.depth.saturating_sub(1),
        _ => (),
    }
    matches!(character, ')' | ']' | '}') && nest.depth == 0
}

/// A double quote led by this many backslashes.
const fn opened(escapes: usize) -> Quote {
    Quote {
        mark: '"',
        escapes,
        run: 0,
    }
}

#[cfg(test)]
mod tests {
    use super::scrub_keyed;

    fn becomes((raw, clean): (&str, &str)) {
        assert_eq!(scrub_keyed(raw), clean);
    }

    #[test]
    fn a_quoted_value_ends_at_its_own_quote() {
        [
            (r#"password="a, b" kept"#, r#"password="[redacted]" kept"#),
            (r#"password="a\"b" kept"#, r#"password="[redacted]" kept"#),
            (r#"password="a\\" kept"#, r#"password="[redacted]" kept"#),
            (
                r#"{"cookie":"a=1; b=2","n":1}"#,
                r#"{"cookie":"[redacted]","n":1}"#,
            ),
            (r#"password="cut"#, r#"password="[redacted]"#),
        ]
        .into_iter()
        .for_each(becomes);
    }

    #[test]
    fn json_inside_a_quoted_string_is_read_too() {
        let line = scrub_keyed(r#""{\"password\":\"a, \\\"b\",\"status\":500}""#);
        assert!(!line.contains("a, "), "{line}");
        assert!(!line.contains('b'), "{line}");
        assert!(line.contains(r#"\"status\":500}""#), "{line}");
    }

    #[test]
    fn a_wrapped_value_goes_whole() {
        [
            (
                r#"{ name: Some("A)na"), n: 1 }"#,
                "{ name: [redacted], n: 1 }",
            ),
            (
                r#""tokens":["a","b"],"n":1"#,
                r#""tokens":[redacted],"n":1"#,
            ),
            (
                r#"user: User { id: 1, sex: "b" } kept"#,
                "user: [redacted] kept",
            ),
            (r#"UserId("one") left"#, "UserId[redacted] left"),
            (r#"password: Some("cut"#, "password: [redacted]"),
        ]
        .into_iter()
        .for_each(becomes);
    }

    #[test]
    fn a_word_that_is_also_prose_needs_a_value() {
        [
            "Invalid column type Text at index: 0, name: title",
            "no such user: status 404",
            "UserId::new failed",
            "SecretStore(Unavailable)",
            "file_name=a.png host=example.org kind=book",
        ]
        .into_iter()
        .map(|kept| (kept, kept))
        .for_each(becomes);
        assert_eq!(scrub_keyed("name=Ana ok"), "name=[redacted] ok");
        assert_eq!(scrub_keyed(r#"name: "Ana Lu""#), r#"name: "[redacted]""#);
    }
}
