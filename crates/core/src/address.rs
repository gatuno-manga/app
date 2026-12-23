//! The address of the configured server: its origin and the path it is served under.

use std::fmt;

use crate::origin::ServerOrigin;

/// The text given to [`ServerAddress::new`] is not a server address.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not an http or https server address: {value:?}")]
pub struct InvalidAddress {
    value: String,
}

impl InvalidAddress {
    /// The text that was rejected.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// The server origin and an optional base path, such as `https://example.com/api`.
///
/// Every path of the api is put behind the base path. Credentials are bound to the
/// [`ServerOrigin`] alone, so two base paths on one origin are the same server to them.
///
/// A base path segment holds only letters, digits and `-` `.` `_` `~`, so what is stored is
/// exactly what a URL parser requests.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServerAddress {
    origin: ServerOrigin,
    base_path: String,
}

impl ServerAddress {
    /// Builds the address from an origin, optionally followed by a path. One trailing slash is
    /// removed.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidAddress`] when the origin is not one [`ServerOrigin::new`] accepts, or
    /// the path has a query, a fragment, an empty, `.` or `..` segment, or another character
    /// than the ones named above.
    pub fn new(text: &str) -> Result<Self, InvalidAddress> {
        Self::parse(text).ok_or_else(|| InvalidAddress {
            value: text.to_owned(),
        })
    }

    /// The origin, the only place credentials go to.
    #[must_use]
    pub const fn origin(&self) -> &ServerOrigin {
        &self.origin
    }

    /// The base path, such as `/api`; empty when there is none. It never ends with a slash.
    #[must_use]
    pub fn base_path(&self) -> &str {
        &self.base_path
    }

    fn parse(text: &str) -> Option<Self> {
        let authority = text.find("://")?.checked_add(3)?;
        let path_start = text
            .get(authority..)?
            .find('/')
            .map_or(text.len(), |slash| authority.saturating_add(slash));
        let (origin, path) = text.split_at_checked(path_start)?;
        let base_path = path.strip_suffix('/').unwrap_or(path);
        Some(Self {
            origin: ServerOrigin::new(origin).ok()?,
            base_path: is_base_path(base_path).then(|| base_path.to_owned())?,
        })
    }
}

/// The address with no base path.
impl From<ServerOrigin> for ServerAddress {
    fn from(origin: ServerOrigin) -> Self {
        Self {
            origin,
            base_path: String::new(),
        }
    }
}

/// The normalised address; a path of the api, which starts with `/`, is appended to it.
impl fmt::Display for ServerAddress {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}{}", self.origin, self.base_path)
    }
}

/// Empty, or `/segment` repeated.
fn is_base_path(path: &str) -> bool {
    path.is_empty()
        || path
            .strip_prefix('/')
            .is_some_and(|segments| segments.split('/').all(is_segment))
}

fn is_segment(segment: &str) -> bool {
    !matches!(segment, "" | "." | "..")
        && segment
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || "-._~".contains(letter))
}

#[cfg(test)]
mod tests {
    use crate::address::ServerAddress;
    use crate::origin::ServerOrigin;

    fn parts(text: &str) -> (String, String) {
        let address = ServerAddress::new(text).unwrap();
        (
            address.origin().as_str().to_owned(),
            address.base_path().to_owned(),
        )
    }

    fn shown(text: &str) -> String {
        ServerAddress::new(text).unwrap().to_string()
    }

    #[test]
    fn splits_the_origin_from_the_base_path() {
        assert_eq!(
            parts("http://host:3000/api"),
            ("http://host:3000".to_owned(), "/api".to_owned())
        );
        assert_eq!(
            parts("https://host"),
            ("https://host".to_owned(), String::new())
        );
    }

    #[test]
    fn normalises_the_origin_and_removes_a_trailing_slash() {
        assert_eq!(shown("HTTPS://Host:443/"), "https://host");
        assert_eq!(shown("https://host/api/"), "https://host/api");
        assert_eq!(shown("http://[::1]:8080/Api"), "http://[::1]:8080/Api");
        assert_eq!(
            shown("https://host/a.b/c-d_e~1"),
            "https://host/a.b/c-d_e~1"
        );
    }

    #[test]
    fn an_origin_is_an_address_with_no_base_path() {
        let origin = ServerOrigin::new("https://host").unwrap();
        assert_eq!(
            ServerAddress::from(origin),
            ServerAddress::new("https://host").unwrap()
        );
    }

    fn rejected(bad: &str) {
        assert_eq!(ServerAddress::new(bad).unwrap_err().value(), bad);
    }

    #[test]
    fn rejects_what_is_not_a_server_address() {
        [
            "",
            "host/api",
            "ftp://host/api",
            "https:///api",
            "https://user@host/api",
            "https://host?x=1",
            "https://host#top",
            "https://host/api?x=1",
            "https://host/api#top",
            "https://host//",
            "https://host//api",
            "https://host/api//",
            "https://host/./api",
            "https://host/api/..",
            "https://host/a b",
            "https://host/a%2e",
            "https://host/a\\b",
            "https://host\\api",
            "https://host/caf\u{e9}",
        ]
        .into_iter()
        .for_each(rejected);
    }
}
