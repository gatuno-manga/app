//! The allowlist of link and image references.
//!
//! A reference is normalised first, the way a browser reads a URL: tabs and line breaks are
//! removed and the ends trimmed. Only the normalised value is checked and stored, so a platform
//! URL parser cannot read a different scheme than the one checked here.

use crate::domain::{ImageSource, InvalidReference, LinkTarget};

/// What a normalised reference is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reference {
    /// `http://` or `https://`.
    Web,
    /// No scheme, not absolute, no `..` segment.
    Relative,
    /// Anything else: another scheme, a colon in the first segment, an absolute path.
    Denied,
}

impl LinkTarget {
    /// Checks and normalises `raw`.
    ///
    /// # Errors
    ///
    /// [`InvalidReference`] unless it is an `http` or `https` URL.
    pub fn new(raw: &str) -> Result<Self, InvalidReference> {
        match checked(raw) {
            Some((value, Reference::Web)) => Ok(Self(value)),
            _ => Err(InvalidReference),
        }
    }
}

impl ImageSource {
    /// Checks and normalises `raw`.
    ///
    /// # Errors
    ///
    /// [`InvalidReference`] unless it is an `http` or `https` URL or a plain relative reference.
    pub fn new(raw: &str) -> Result<Self, InvalidReference> {
        match checked(raw) {
            Some((value, Reference::Web | Reference::Relative)) => Ok(Self(value)),
            _ => Err(InvalidReference),
        }
    }
}

/// The target a link keeps, or `None` when it is not an `http` or `https` URL (a relative
/// target is dropped too: a chapter has no base to resolve it against).
#[must_use]
pub fn link_target(raw: &str) -> Option<LinkTarget> {
    LinkTarget::new(raw).ok()
}

/// The reference an image keeps; see [`ImageSource`].
#[must_use]
pub fn image_source(raw: &str) -> Option<ImageSource> {
    ImageSource::new(raw).ok()
}

fn checked(raw: &str) -> Option<(String, Reference)> {
    let value = normalise(raw)?;
    let kind = classify(&value);
    match kind {
        Reference::Denied => None,
        Reference::Web => Some((lower_scheme(&value)?, kind)),
        Reference::Relative => Some((value, kind)),
    }
}

/// `raw` without tabs and line breaks, trimmed of spaces and C0 controls; `None` when it is
/// empty or holds another control character.
fn normalise(raw: &str) -> Option<String> {
    let joined: String = raw
        .chars()
        .filter(|chr| !matches!(chr, '\t' | '\n' | '\r'))
        .collect();
    let trimmed = joined.trim_matches(|chr: char| chr <= ' ');
    let clean = !trimmed.is_empty() && !trimmed.chars().any(char::is_control);
    clean.then(|| trimmed.to_owned())
}

fn lower_scheme(value: &str) -> Option<String> {
    let (scheme, rest) = value.split_once(':')?;
    Some(format!("{}:{rest}", scheme.to_ascii_lowercase()))
}

fn classify(value: &str) -> Reference {
    let end = value
        .find([':', '/', '?', '#', '\\'])
        .unwrap_or(value.len());
    let Some((head, rest)) = value.split_at_checked(end) else {
        return Reference::Denied;
    };
    if rest.starts_with(':') {
        return scheme_kind(head, rest);
    }
    if is_plain_relative(value) {
        Reference::Relative
    } else {
        Reference::Denied
    }
}

/// A reference with a colon in its first segment: only `http://` and `https://` pass.
fn scheme_kind(head: &str, rest: &str) -> Reference {
    let web = head.eq_ignore_ascii_case("http") || head.eq_ignore_ascii_case("https");
    if web && rest.starts_with("://") {
        Reference::Web
    } else {
        Reference::Denied
    }
}

fn is_plain_relative(value: &str) -> bool {
    let path = value.split(['?', '#']).next().unwrap_or("");
    let absolute = path.starts_with(['/', '\\']);
    !absolute && path.split(['/', '\\']).all(|segment| !is_parent(segment))
}

/// `..`, also spelled with percent-encoded dots.
fn is_parent(segment: &str) -> bool {
    segment.to_ascii_lowercase().replace("%2e", ".") == ".."
}
