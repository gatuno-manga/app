//! The allowlist of link and image schemes.

use crate::domain::model::{ImageSource, LinkTarget};

/// The longest scheme read: a longer one is not a scheme any list names.
const SCHEME_WINDOW: usize = 40;

/// The target a link keeps, or `None` when its scheme is not `http` or `https` (a relative
/// target has no scheme and is dropped too: a chapter has no base to resolve it against).
#[must_use]
pub fn link_target(raw: &str) -> Option<LinkTarget> {
    let target = raw.trim();
    web_scheme(target).then(|| LinkTarget(target.to_owned()))
}

/// The reference an image keeps: an `http` or `https` URL, or a target with no scheme (a path
/// Rust resolves against the chapter). `data:`, `file:`, `javascript:` and the rest are dropped.
#[must_use]
pub fn image_source(raw: &str) -> Option<ImageSource> {
    let source = raw.trim();
    let allowed = !source.is_empty() && (scheme(source).is_none() || web_scheme(source));
    allowed.then(|| ImageSource(source.to_owned()))
}

fn web_scheme(target: &str) -> bool {
    scheme(target).is_some_and(|name| name == "http" || name == "https")
}

/// The lower-case scheme of `target`, read the way a browser does: tabs and newlines inside it
/// are ignored, so `java\tscript:` is `javascript`. `None` when there is no scheme.
fn scheme(target: &str) -> Option<String> {
    let visible: String = target
        .chars()
        .filter(|chr| !matches!(chr, '\t' | '\n' | '\r'))
        .take(SCHEME_WINDOW)
        .collect();
    let (name, _) = visible.split_once(':')?;
    is_scheme(name).then(|| name.to_ascii_lowercase())
}

fn is_scheme(name: &str) -> bool {
    let mut chars = name.chars();
    let first = chars.next().is_some_and(|chr| chr.is_ascii_alphabetic());
    first && chars.all(|chr| chr.is_ascii_alphanumeric() || matches!(chr, '+' | '-' | '.'))
}
