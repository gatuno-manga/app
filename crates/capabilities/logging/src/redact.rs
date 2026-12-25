//! Redaction: the field-name rule and the scrubber that every line passes before a sink.
//!
//! A line of the log names no account and holds no credential. Error codes, statuses, times,
//! the host and the ids of books and chapters stay.

use crate::address::scrub_addresses;
use crate::keyed::scrub_keyed;

/// What replaces a secret value.
pub const MARKER: &str = "[redacted]";
/// What the name of a key says about its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    /// A header: its value runs to the end of the line unless it is quoted.
    Header,
    /// A name with no other use: its value is always replaced.
    Secret,
    /// An ordinary word that is also the name of a field (`name`, `user`).
    Word,
}

/// Names matched anywhere in a key (`accessToken` holds `token`), as [`simplified`] writes them.
const HEADERS: [&str; 2] = ["authorization", "cookie"];
/// As [`HEADERS`], for the values that end at the next delimiter.
const SECRETS: [&str; 9] = [
    "token", "password", "passwd", "secret", "email", "username", "userid", "deviceid", "clientid",
];
/// Names that must be the whole key: `file_name` and `user_agent` name nobody.
const WORDS: [&str; 9] = [
    "name",
    "user",
    "login",
    "nickname",
    "displayname",
    "firstname",
    "lastname",
    "fullname",
    "sub",
];
/// The types whose `Debug` text, `UserId("x")`, names an account.
const NEWTYPES: [&str; 5] = ["userid", "deviceid", "username", "email", "password"];

/// Field names that hold a whole request or response body, or a topic with the id of its user.
const WHOLE_FIELDS: [&str; 5] = ["body", "payload", "headers", "topic", "topics"];

/// A name without case and separators: `user_id`, `userId` and `User-Id` are one name.
fn simplified(name: &str) -> String {
    name.chars()
        .filter(|character| !matches!(character, '_' | '-' | '.'))
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

/// What a key says about its value, or `None` when the value is not a secret.
#[must_use]
pub fn key_kind(name: &str) -> Option<KeyKind> {
    let plain = simplified(name);
    let holds = |known: &[&str]| known.iter().any(|part| plain.contains(part));
    if holds(&HEADERS) {
        return Some(KeyKind::Header);
    }
    if holds(&SECRETS) {
        return Some(KeyKind::Secret);
    }
    WORDS.contains(&plain.as_str()).then_some(KeyKind::Word)
}

/// Whether `name` is a type whose text is the id or the name of an account.
#[must_use]
pub fn names_newtype(name: &str) -> bool {
    name.starts_with(|first: char| first.is_ascii_uppercase())
        && NEWTYPES.contains(&simplified(name).as_str())
}

/// Whether the value of a structured field must be replaced whole, by its name.
#[must_use]
pub fn is_secret_field(name: &str) -> bool {
    key_kind(name).is_some() || WHOLE_FIELDS.contains(&simplified(name).as_str())
}

/// Runs the passes over the message of an event, or over the text of one field. Addresses go
/// first: a keyed value inside one would end the address early.
#[must_use]
pub fn scrub(text: &str) -> String {
    scrub_words(&scrub_keyed(&scrub_addresses(text)))
}

/// Characters that separate words for the per-word rules.
const fn is_word_break(character: char) -> bool {
    character.is_whitespace()
        || matches!(
            character,
            '"' | '\'' | '<' | '>' | '(' | ')' | ',' | ';' | '[' | ']' | '{' | '}'
        )
}

/// Applies the per-word rules: emails, bearer and basic credentials, JWT-shaped tokens.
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
    if word.split(['=', ':', '/', '&']).any(is_jwt) || is_email(word) {
        return MARKER.to_owned();
    }
    word.to_owned()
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
    use std::time::{Duration, Instant};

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

    /// Scrubs a line of about a megabyte. A pass that read it again from the start for each
    /// part would take minutes.
    fn scrubs_in_time(part: &str) {
        let line = part.repeat(1 << 17);
        let started = Instant::now();
        assert!(!scrub(&line).is_empty());
        assert!(started.elapsed() < Duration::from_secs(20), "{part}");
    }

    #[test]
    fn a_long_line_costs_what_its_length_costs() {
        let parts = [
            "password: ",
            "name:",
            "token=(",
            "\\\"",
            "users/",
            "a://b?c ",
            "UserId(",
        ];
        parts.into_iter().for_each(scrubs_in_time);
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
        [
            "user_id",
            "userId",
            "username",
            "name",
            "device-id",
            "topic",
        ]
        .into_iter()
        .for_each(|account| assert!(is_secret_field(account), "{account}"));
        ["status", "chapter", "kind", "host", "file_name", "code"]
            .into_iter()
            .for_each(|kept| assert!(!is_secret_field(kept), "{kept}"));
    }
}
