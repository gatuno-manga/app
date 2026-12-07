//! Redaction: the field-name rule and the scrubber that every line passes before a sink.

/// What replaces a secret value.
pub const MARKER: &str = "[redacted]";
/// What replaces the query string of a URL.
const QUERY_MARKER: &str = "?[redacted]";

/// A key whose value is a secret, and whether the value runs to the end of the line (a header)
/// or to the next delimiter.
struct SecretKey {
    /// Lowercase name, matched anywhere in a name (`accessToken` holds `token`).
    name: &'static str,
    /// Where its value ends.
    end: End,
}

/// Where the value of a secret key ends.
#[derive(Debug, Clone, Copy)]
enum End {
    /// Header values hold spaces (`Authorization: Bearer abc`), so they end with the line.
    Line,
    /// Other values end at the next delimiter.
    Delimiter,
}

const SECRET_KEYS: [SecretKey; 7] = [
    SecretKey {
        name: "authorization",
        end: End::Line,
    },
    SecretKey {
        name: "cookie",
        end: End::Line,
    },
    SecretKey {
        name: "token",
        end: End::Delimiter,
    },
    SecretKey {
        name: "password",
        end: End::Delimiter,
    },
    SecretKey {
        name: "passwd",
        end: End::Delimiter,
    },
    SecretKey {
        name: "secret",
        end: End::Delimiter,
    },
    SecretKey {
        name: "email",
        end: End::Delimiter,
    },
];

/// Field names that hold a whole request or response body.
const BODY_FIELDS: [&str; 3] = ["body", "payload", "headers"];

/// Whether the value of a structured field must be replaced whole, by its name.
#[must_use]
pub fn is_secret_field(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    SECRET_KEYS.iter().any(|key| lower.contains(key.name))
        || BODY_FIELDS.iter().any(|field| lower == *field)
}

/// Runs both passes over a formatted line.
#[must_use]
pub fn scrub(line: &str) -> String {
    scrub_words(&scrub_keyed(line))
}

/// Replaces the value that follows a secret key (`password=x`, `"accessToken":"x"`,
/// `Cookie: a=1; b=2`) by the marker.
fn scrub_keyed(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(next) = scrub_step(rest, &mut out) {
        rest = next;
    }
    out.push_str(rest);
    out
}

/// Copies the text up to the next secret key and its value, redacted, into `out`; returns the
/// text after the value, or `None` when no key is left.
fn scrub_step<'text>(rest: &'text str, out: &mut String) -> Option<&'text str> {
    let (index, key) = next_key(rest)?;
    let (head, tail) = rest.split_at_checked(index)?;
    let (name, after) = tail.split_at_checked(key.name.len())?;
    out.push_str(head);
    out.push_str(name);
    Some(redact_value(after, key, out))
}

/// The earliest secret key in the text, matched without case.
fn next_key(text: &str) -> Option<(usize, &'static SecretKey)> {
    let lower = text.to_ascii_lowercase();
    SECRET_KEYS
        .iter()
        .filter_map(|key| lower.find(key.name).map(|index| (index, key)))
        .min_by_key(|(index, _)| *index)
}

/// Writes what follows a key into `out`, with the value replaced when a separator follows,
/// and returns the text after the value.
fn redact_value<'text>(after: &'text str, key: &SecretKey, out: &mut String) -> &'text str {
    let Some(separated) = after
        .trim_start_matches(['"', '\'', ' '])
        .strip_prefix(['=', ':'])
    else {
        return after;
    };
    let value = separated.trim_start_matches([' ', '"', '\'']);
    let kept = after.len().saturating_sub(value.len());
    out.push_str(after.get(..kept).unwrap_or_default());
    out.push_str(MARKER);
    let end = match key.end {
        End::Line => value.find('\n'),
        End::Delimiter => value.find(is_value_end),
    };
    end.and_then(|index| value.get(index..)).unwrap_or_default()
}

/// Characters that end an unquoted value.
const fn is_value_end(character: char) -> bool {
    character.is_whitespace() || matches!(character, '&' | ',' | ';' | '"' | '\'' | '}')
}

/// Characters that separate words for the per-word rules.
const fn is_word_break(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            '"' | '\'' | '<' | '>' | '(' | ')' | ',' | ';' | '[' | ']' | '{' | '}'
        )
}

/// Applies the per-word rules: emails, URLs, bearer and basic credentials, JWT-shaped tokens.
fn scrub_words(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut expect = Expect::Word;
    for chunk in input.split_inclusive(is_word_break) {
        let (text, next) = scrub_chunk(chunk, expect);
        out.push_str(&text);
        expect = next;
    }
    out
}

/// What the next word is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Expect {
    /// An ordinary word.
    Word,
    /// The credential after `Bearer` or `Basic`.
    Credential,
}

/// Rewrites a word and its trailing separator, and says what the next word is.
fn scrub_chunk(chunk: &str, expect: Expect) -> (String, Expect) {
    let word = chunk.trim_end_matches(is_word_break);
    let separator = chunk.get(word.len()..).unwrap_or_default();
    let body = if expect == Expect::Credential && !word.is_empty() {
        MARKER.to_owned()
    } else {
        scrub_word(word)
    };
    let waiting = is_scheme(word) || (expect == Expect::Credential && word.is_empty());
    let next = if waiting {
        Expect::Credential
    } else {
        Expect::Word
    };
    (format!("{body}{separator}"), next)
}

/// A word that announces a credential in the next one.
const fn is_scheme(word: &str) -> bool {
    word.eq_ignore_ascii_case("bearer") || word.eq_ignore_ascii_case("basic")
}

/// Rewrites one word, or returns it unchanged.
fn scrub_word(word: &str) -> String {
    if word.contains("://") {
        return scrub_url(word);
    }
    if is_jwt(word) || is_email(word) {
        return MARKER.to_owned();
    }
    word.to_owned()
}

/// Drops the query string and the fragment of a URL, and the whole URL when it carries a
/// user name and password.
fn scrub_url(word: &str) -> String {
    if word.contains('@') {
        return MARKER.to_owned();
    }
    word.find(['?', '#']).map_or_else(
        || word.to_owned(),
        |index| format!("{}{QUERY_MARKER}", word.get(..index).unwrap_or_default()),
    )
}

/// Three base64url parts joined by dots, the first starting with `eyJ`.
fn is_jwt(word: &str) -> bool {
    word.starts_with("eyJ") && word.matches('.').count() == 2
}

/// `local@domain.tld` with something on each side of the `@` and of the dot.
fn is_email(word: &str) -> bool {
    word.split_once('@').is_some_and(|(local, domain)| {
        !local.is_empty()
            && domain
                .split_once('.')
                .is_some_and(|(host, tld)| !host.is_empty() && !tld.is_empty())
    })
}

#[cfg(test)]
mod tests {
    use super::{is_secret_field, scrub};

    #[test]
    fn keyed_values_are_replaced() {
        let line = scrub(r#"body {"password":"hunter2","accessToken":"abc.def"} tail"#);
        assert!(!line.contains("hunter2"));
        assert!(!line.contains("abc.def"));
        assert!(line.ends_with("} tail"));
    }

    #[test]
    fn headers_run_to_the_end_of_the_line() {
        let line = scrub("Authorization: Bearer abc123\nCookie: a=1; b=2\nkept");
        assert!(!line.contains("abc123"));
        assert!(!line.contains("a=1"));
        assert!(!line.contains("b=2"));
        assert!(line.ends_with("kept"));
    }

    #[test]
    fn bearer_and_jwt_words_are_replaced() {
        let line = scrub("sent Bearer sometoken and eyJhbGci.eyJzdWIi.sig done");
        assert!(!line.contains("sometoken"));
        assert!(!line.contains("eyJ"));
        assert!(line.ends_with("done"));
    }

    #[test]
    fn emails_are_replaced() {
        assert!(!scrub("user a.b@example.com signed in").contains("example.com"));
        assert_eq!(scrub("a @ b and 3@4"), "a @ b and 3@4");
    }

    #[test]
    fn url_queries_become_a_marker() {
        let line = scrub("GET https://cdn.example/a/b.png?X-Sig=secret&e=1#frag ok");
        assert!(line.contains("https://cdn.example/a/b.png?[redacted] ok"));
        assert!(!scrub("https://user:pw@host/x").contains("pw"));
    }

    #[test]
    fn clean_lines_pass_unchanged() {
        let line = "INFO gatuno_http: GET /books 200 in 12ms";
        assert_eq!(scrub(line), line);
    }

    #[test]
    fn secret_fields_are_named() {
        assert!(is_secret_field("accessToken"));
        assert!(is_secret_field("Set-Cookie"));
        assert!(is_secret_field("body"));
        assert!(!is_secret_field("status"));
    }
}
