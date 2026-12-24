//! The reader feature crate.
//!
//! # Text chapters (#477)
//!
//! [`application::ParseText`] turns the bytes of a text chapter (HTML, Markdown or plain text)
//! into the one [`domain::Document`] the renderer draws. It is a pure function of its input.
//! The limits, as constants of [`domain`]:
//!
//! - [`domain::MAX_INPUT_BYTES`]: 2 MiB (2,097,152 bytes). An input of exactly that size
//!   parses; one byte more is [`domain::ParseError::TooLarge`], before any parsing.
//! - [`domain::MAX_DEPTH`]: 16 levels of nesting, blocks and spans together. What would open a
//!   level 17 is flattened into level 16 and keeps its text.
//! - A link keeps its target only for `http` and `https`; an image reference only for those or
//!   for a path with no scheme. Scripts, styles, event attributes and inline styles are dropped.
//!
//! Other features never depend on this crate; `gatuno-ffi` wires it.

pub mod adapters;
pub mod application;
pub mod domain;

/// The reader feature object, built once by `gatuno-ffi` in tier order.
#[derive(Debug)]
pub struct Reader {}

impl Reader {
    /// Builds the object. It takes no input until the crate's own task gives it some.
    #[must_use]
    pub const fn build() -> Self {
        Self {}
    }
}

#[cfg(test)]
mod tests {
    use super::Reader;

    #[test]
    fn build_returns_the_stub() {
        assert_eq!(format!("{:?}", Reader::build()), "Reader");
    }
}
