//! Application layer of the reader feature: use cases.

use crate::domain::{Document, MAX_INPUT_BYTES, ParseError, TextFormat};

/// The port that reads one format into the model. It cannot fail: any text gives a document.
pub trait DocumentParser {
    /// Parses `text`, written in `format`.
    fn parse(&self, format: TextFormat, text: &str) -> Document;
}

/// The use case: a text chapter's bytes to its document.
#[derive(Debug, Clone, Copy)]
pub struct ParseText<P> {
    parser: P,
}

impl<P: DocumentParser> ParseText<P> {
    /// The use case over `parser`.
    #[must_use]
    pub const fn new(parser: P) -> Self {
        Self { parser }
    }

    /// Parses `input`. Invalid UTF-8 is replaced, not refused.
    ///
    /// # Errors
    ///
    /// [`ParseError::TooLarge`] when `input` is over [`MAX_INPUT_BYTES`], before any parsing.
    pub fn run(&self, format: TextFormat, input: &[u8]) -> Result<Document, ParseError> {
        (input.len() <= MAX_INPUT_BYTES)
            .then_some(())
            .ok_or(ParseError::TooLarge)?;
        let text = String::from_utf8_lossy(input);
        Ok(self.parser.parse(format, &text))
    }
}
