//! The origin of the configured server.

use std::fmt;

/// The text given to [`ServerOrigin::new`] is not a bare `http` or `https` origin.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("not a bare http or https origin: {value:?}")]
pub struct InvalidOrigin {
    value: String,
}

impl InvalidOrigin {
    /// The text that was rejected.
    #[must_use]
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// Scheme, host and optional port of the server, and nothing else.
///
/// Credentials go only to this origin, so the type cannot carry a user, path, query or
/// fragment. The text is normalised: lowercase scheme and host, and the port left out when it
/// is the scheme's default. A full URL is parsed by the HTTP crate, not here.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ServerOrigin(String);

impl ServerOrigin {
    /// Builds the origin from `http://host[:port]` or `https://host[:port]`.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidOrigin`] for another scheme, an empty or malformed host, a port that
    /// is not 1 to 65535, or anything after the port (a path, even `/`, a query, a fragment
    /// or user information).
    pub fn new(text: &str) -> Result<Self, InvalidOrigin> {
        Self::parse(text).map(Self).ok_or_else(|| InvalidOrigin {
            value: text.to_owned(),
        })
    }

    /// The normalised origin, such as `https://example.com:8443`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    fn parse(text: &str) -> Option<String> {
        let (scheme, rest) = text.split_once("://")?;
        let scheme = scheme.to_ascii_lowercase();
        let default_port = match scheme.as_str() {
            "http" => 80,
            "https" => 443,
            _ => return None,
        };
        let (host, port) = split_host_port(rest)?;
        let host = host.to_ascii_lowercase();
        let port = match port {
            Some(digits) => digits.parse::<u16>().ok().filter(|port| *port != 0)?,
            None => default_port,
        };
        let shown = shown_host(host)?;
        Some(with_port(
            &scheme,
            &shown,
            (port != default_port).then_some(port),
        ))
    }
}

impl fmt::Display for ServerOrigin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

/// The host as it appears in the origin: IPv6 in brackets, a DNS name as it is.
fn shown_host(host: String) -> Option<String> {
    if is_ipv6(&host) {
        return Some(format!("[{host}]"));
    }
    is_dns_name(&host).then_some(host)
}

/// `scheme://host`, with `:port` when there is one to show.
fn with_port(scheme: &str, host: &str, port: Option<u16>) -> String {
    port.map_or_else(
        || format!("{scheme}://{host}"),
        |number| format!("{scheme}://{host}:{number}"),
    )
}

/// Splits `host[:port]`, where an IPv6 host is in brackets. The host has no brackets.
fn split_host_port(rest: &str) -> Option<(&str, Option<&str>)> {
    if let Some(inside) = rest.strip_prefix('[') {
        let (host, after) = inside.split_once(']')?;
        return match after.strip_prefix(':') {
            Some(port) => Some((host, Some(port))),
            None if after.is_empty() => Some((host, None)),
            None => None,
        };
    }
    match rest.split_once(':') {
        Some((host, port)) => Some((host, Some(port))),
        None => Some((rest, None)),
    }
}

fn is_ipv6(host: &str) -> bool {
    host.contains(':')
        && host
            .chars()
            .all(|letter| letter.is_ascii_hexdigit() || letter == ':' || letter == '.')
}

fn is_dns_name(host: &str) -> bool {
    !host.is_empty()
        && host.split('.').all(|label| {
            !label.is_empty()
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .chars()
                    .all(|letter| letter.is_ascii_alphanumeric() || letter == '-')
        })
}

#[cfg(test)]
mod tests {
    use crate::origin::ServerOrigin;

    fn origin(text: &str) -> String {
        ServerOrigin::new(text).unwrap().as_str().to_owned()
    }

    #[test]
    fn normalises_scheme_host_and_default_port() {
        assert_eq!(origin("HTTPS://Example.COM"), "https://example.com");
        assert_eq!(origin("https://example.com:443"), "https://example.com");
        assert_eq!(origin("http://example.com:80"), "http://example.com");
        assert_eq!(origin("http://example.com:443"), "http://example.com:443");
        assert_eq!(origin("http://10.0.2.2:3000"), "http://10.0.2.2:3000");
        assert_eq!(origin("http://[::1]:8080"), "http://[::1]:8080");
        assert_eq!(origin("https://[::1]:443"), "https://[::1]");
    }

    fn rejected(bad: &str) {
        assert_eq!(ServerOrigin::new(bad).unwrap_err().value(), bad);
    }

    #[test]
    fn rejects_what_is_not_a_bare_origin() {
        [
            "",
            "example.com",
            "ftp://example.com",
            "https://",
            "https://example.com/",
            "https://example.com/api",
            "https://example.com?x=1",
            "https://example.com#top",
            "https://user@example.com",
            "https://example.com:",
            "https://example.com:0",
            "https://example.com:65536",
            "https://example.com:80a",
            "https://exa mple.com",
            "https://-example.com",
            "https://example..com",
            "https://[::1",
            "https://[::1]x",
        ]
        .into_iter()
        .for_each(rejected);
    }
}
