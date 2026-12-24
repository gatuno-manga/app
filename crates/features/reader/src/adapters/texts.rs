//! The port of the parser of text chapters.

use crate::adapters::FormatParser;
use crate::application::ParseText;
use crate::domain::{Document, ParseError, TextFormat, TextParsing};

/// [`ParseText`] over the three format parsers.
#[derive(Debug, Clone, Copy)]
pub struct ParsedText {
    parse: ParseText<FormatParser>,
}

impl ParsedText {
    /// The port.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            parse: ParseText::new(FormatParser),
        }
    }
}

impl Default for ParsedText {
    fn default() -> Self {
        Self::new()
    }
}

impl TextParsing for ParsedText {
    fn parse(&self, format: TextFormat, input: &[u8]) -> Result<Document, ParseError> {
        self.parse.run(format, input)
    }
}
