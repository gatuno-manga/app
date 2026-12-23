//! The scheme and the host of the server origin: the only place the host of the broker comes
//! from (#331 decision 54).
#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and these items are not exported"
)]

use gatuno_core::ServerOrigin;

/// The scheme of the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Scheme {
    Http,
    Https,
}

/// The scheme and the host of a server origin. An IPv6 host keeps its brackets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Endpoint {
    pub(super) scheme: Scheme,
    pub(super) host: String,
}

impl Endpoint {
    /// Reads a normalised origin, `scheme://host[:port]`. `None` cannot happen for a value
    /// [`ServerOrigin`] built; it is kept typed so nothing here can panic.
    pub(super) fn of(origin: &ServerOrigin) -> Option<Self> {
        let (scheme, rest) = origin.as_str().split_once("://")?;
        let scheme = match scheme {
            "http" => Scheme::Http,
            "https" => Scheme::Https,
            _ => return None,
        };
        let host = host_of(rest)?;
        Some(Self {
            scheme,
            host: host.to_owned(),
        })
    }
}

/// The host of `host[:port]`: an IPv6 host up to its closing bracket, any other up to the port.
fn host_of(rest: &str) -> Option<&str> {
    let end = if rest.starts_with('[') {
        rest.find(']')?.checked_add(1)?
    } else {
        rest.find(':').unwrap_or(rest.len())
    };
    rest.get(..end).filter(|host| !host.is_empty())
}

#[cfg(test)]
mod tests {
    use gatuno_core::ServerOrigin;

    use super::{Endpoint, Scheme};

    fn endpoint(text: &str) -> (Scheme, String) {
        let origin = ServerOrigin::new(text).unwrap();
        let found = Endpoint::of(&origin).unwrap();
        (found.scheme, found.host)
    }

    #[test]
    fn the_host_is_read_without_the_port() {
        let expected = (Scheme::Https, "example.com".to_owned());
        assert_eq!(endpoint("https://example.com"), expected);
        assert_eq!(endpoint("https://example.com:8443"), expected);
        assert_eq!(
            endpoint("http://10.0.2.2:3000"),
            (Scheme::Http, "10.0.2.2".to_owned())
        );
    }

    #[test]
    fn an_ipv6_host_keeps_its_brackets() {
        let expected = (Scheme::Http, "[::1]".to_owned());
        assert_eq!(endpoint("http://[::1]:8080"), expected);
        assert_eq!(endpoint("http://[::1]"), expected);
    }
}
