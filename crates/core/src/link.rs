//! The one rule for the links that can be opened: those of a text, of the groups a chapter is
//! credited to and of a book request. They come from outside, so a link is only had through
//! [`LinkTarget::new`].

/// A link that is not allowed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("link not allowed")]
pub struct InvalidLink;

/// An `http` or `https` URL with a host, and with no user name or password, no space, no control
/// character and no character that changes the direction of the text.
///
/// The ends are trimmed of spaces and ASCII controls and the scheme is lower case; nothing else
/// is changed, so what a platform URL parser reads is what the check read.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LinkTarget(String);

impl LinkTarget {
    /// Checks `raw`.
    ///
    /// # Errors
    ///
    /// [`InvalidLink`] for anything but what [`LinkTarget`] says it is.
    pub fn new(raw: &str) -> Result<Self, InvalidLink> {
        let text = raw.trim_matches(|letter: char| letter <= ' ');
        let (scheme, rest) = text.split_once("://").ok_or(InvalidLink)?;
        let scheme = scheme.to_ascii_lowercase();
        let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
        let web = matches!(scheme.as_str(), "http" | "https");
        let allowed = web && !text.contains(is_hidden) && is_host_and_port(authority);
        allowed
            .then(|| Self(format!("{scheme}://{rest}")))
            .ok_or(InvalidLink)
    }

    /// The URL.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A space, also one of no width, a control character or one that orders the text around it.
const fn is_hidden(letter: char) -> bool {
    letter.is_whitespace()
        || letter.is_control()
        || matches!(
            letter,
            '\u{061c}'
                | '\u{200b}'
                | '\u{200e}'
                | '\u{200f}'
                | '\u{202a}'..='\u{202e}'
                | '\u{2060}'
                | '\u{2066}'..='\u{2069}'
                | '\u{feff}'
        )
}

/// A host with an optional port, and nothing before it. An IPv6 address is in brackets.
fn is_host_and_port(authority: &str) -> bool {
    authority
        .strip_prefix('[')
        .map_or_else(|| is_named(authority), is_bracketed)
}

fn is_named(authority: &str) -> bool {
    let end = authority.find(':').unwrap_or(authority.len());
    let (name, port) = authority.split_at(end);
    is_name(name) && is_port(port)
}

/// `inner` is what follows the `[`.
fn is_bracketed(inner: &str) -> bool {
    let (address, port) = inner.split_once(']').unwrap_or_default();
    address.parse::<std::net::Ipv6Addr>().is_ok() && is_port(port)
}

/// A `@` would make what is before it a user name. A `\` is a `/` to some readers and not to
/// others, and a `%` is decoded by some: each would let two readers see two hosts.
fn is_name(name: &str) -> bool {
    let forbidden = |letter: char| "@\\%<>[]{}|^`\"".contains(letter);
    !name.contains(forbidden) && name.contains(char::is_alphanumeric)
}

/// Nothing, or `:` and a number a port can be.
fn is_port(port: &str) -> bool {
    port.is_empty()
        || port.strip_prefix(':').is_some_and(|number| {
            let digits = number.bytes().all(|byte| byte.is_ascii_digit());
            digits && (number.is_empty() || number.parse::<u16>().is_ok())
        })
}

#[cfg(test)]
mod tests {
    use crate::LinkTarget;

    fn taken(raw: &str) -> Option<String> {
        LinkTarget::new(raw)
            .ok()
            .map(|link| link.as_str().to_owned())
    }

    /// The ones of `all` that are taken.
    fn links<'text>(all: &[&'text str]) -> Vec<&'text str> {
        let kept = all.iter().filter(|each| taken(each).is_some());
        kept.copied().collect()
    }

    #[test]
    fn a_web_address_with_a_host_is_a_link() {
        let web = [
            "http://a.example",
            "https://a.example:8080/a?b=1#c",
            "https://a.example:/a",
            "https://localhost",
            "https://192.168.0.2:65535",
            "http://[::1]:80/a",
            "https://ação.example/é?q=ü",
            "https://a.example/@ana?to=a@b.example#c@d",
            "https://a.example/a%20b%40c",
            "https://a.example/a\\b",
        ];
        assert_eq!(links(&web), web);
    }

    #[test]
    fn the_ends_are_trimmed_and_the_scheme_is_lower_case() {
        let found = taken(" \n\u{2}HTTPS://X.example/Y\r\n ");
        assert_eq!(found.as_deref(), Some("https://X.example/Y"));
    }

    #[test]
    fn another_scheme_is_no_link() {
        let others = [
            "",
            "a.example",
            "//a.example",
            "/a",
            "https:",
            "https:a.example",
            "xhttps://a.example",
            "ftp://a.example",
            "file://a.example/etc",
            "content://media",
            "javascript://a.example/%0aalert(1)",
            "intent://a.example#Intent;scheme=https;end",
            "mailto:ana@a.example",
        ];
        assert_eq!(links(&others), [""; 0]);
    }

    #[test]
    fn an_address_with_no_host_is_no_link() {
        let hostless = [
            "https://",
            "https:///a",
            "https://?a",
            "https://#a",
            "https://:80",
            "https://.",
            "https://[]",
            "https://[a.example]",
            "https://[::1",
            "https://[::1]a",
            "https://::1",
            "https://a.example:x",
            "https://a.example:65536",
            "https://a.example:+1",
            "https://a.example\\b",
            "https://a%2eexample",
            "https://<a>",
        ];
        assert_eq!(links(&hostless), [""; 0]);
    }

    #[test]
    fn a_user_name_or_a_password_is_no_link() {
        let named = [
            "https://ana@a.example",
            "https://ana:secret@a.example/",
            "https://@a.example",
            "https://a.example\\@b.example",
            "https://a@b@c.example",
        ];
        assert_eq!(links(&named), [""; 0]);
    }

    /// Addresses with `letter` in the host, at the end of the path and inside it.
    fn with(letter: char) -> [String; 3] {
        [
            format!("https://a{letter}.example"),
            format!("https://a.example/{letter}gpj.exe"),
            format!("https://a.example/a{letter}b"),
        ]
    }

    /// The addresses with one of `letters` that are taken.
    fn let_through(letters: &[char]) -> Vec<String> {
        let places = letters.iter().flat_map(|&letter| with(letter));
        places.filter(|url| taken(url).is_some()).collect()
    }

    #[test]
    fn a_space_or_a_control_character_inside_is_no_link() {
        let inside = [
            ' ', '\t', '\n', '\r', '\u{0}', '\u{7f}', '\u{85}', '\u{a0}', '\u{2028}', '\u{3000}',
            '\u{200b}', '\u{2060}', '\u{feff}',
        ];
        assert_eq!(let_through(&inside), [""; 0]);
        assert_eq!(taken("https://a.example\u{a0}"), None);
    }

    #[test]
    fn a_direction_character_is_no_link() {
        let directions = [
            '\u{061c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}',
            '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
        ];
        assert_eq!(let_through(&directions), [""; 0]);
        assert_eq!(taken("https://a.example/\u{202e}"), None);
    }
}
