//! `UniFFI` bindings of the `gatuno-reader` crate.
//!
//! The document model of a text chapter (#477) crosses as plain records and enums, and nothing
//! else of it does: no HTML, no Markdown and no message. A link target and an image reference
//! are newtypes (value classes in Kotlin, ADR 0002): a reference Rust resolves to a file and a
//! URL Kotlin hands to a view intent, never one Compose fetches. A heading level is an unsigned integer, a list kind an
//! enum, and no record has a Boolean field.

use gatuno_core::ErrorCode;
use gatuno_reader::adapters::FormatParser;
use gatuno_reader::application::ParseText;
use gatuno_reader::domain::{self as model, ImageSource, LinkTarget};

use crate::gate::Gate;

/// The `reader` object, held by `Core` and returned by its accessor. It has no `UniFFI`
/// constructor: Kotlin gets it from `Core`.
#[derive(Debug, uniffi::Object)]
pub struct Reader {
    _inner: gatuno_reader::Reader,
    gate: Gate,
}

impl Reader {
    /// Builds the object over the crate's own.
    pub(crate) const fn build(gate: Gate) -> Self {
        Self {
            _inner: gatuno_reader::Reader::build(),
            gate,
        }
    }
}

#[uniffi::export]
impl Reader {
    /// Parses the bytes of a text chapter into its document. A pure function of its input:
    /// it reads no store and makes no request. Invalid UTF-8 is replaced, and malformed markup
    /// gives a document.
    ///
    /// # Errors
    ///
    /// [`TextParseError::TooLarge`] for an input over 2 MiB, before any parsing, or the code of
    /// a refusing gate.
    #[expect(
        clippy::needless_pass_by_value,
        reason = "UniFFI hands a byte array over as an owned vector"
    )]
    pub fn parse_text(
        &self,
        format: TextFormat,
        input: Vec<u8>,
    ) -> Result<TextDocument, TextParseError> {
        self.gate.enter().map_err(TextParseError::from)?;
        let document = ParseText::new(FormatParser).run(format.into(), &input)?;
        Ok(TextDocument::from(&document))
    }
}

/// The format a text chapter is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TextFormat {
    /// HTML.
    Html,
    /// Markdown.
    Markdown,
    /// Plain text.
    Plain,
}

impl From<TextFormat> for model::TextFormat {
    fn from(format: TextFormat) -> Self {
        match format {
            TextFormat::Html => Self::Html,
            TextFormat::Markdown => Self::Markdown,
            TextFormat::Plain => Self::Plain,
        }
    }
}

/// Why a text chapter gave no document.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error, uniffi::Error)]
pub enum TextParseError {
    /// The input is larger than 2 MiB.
    #[error("text chapter larger than the limit")]
    TooLarge,
    /// A shared code: the gate refused the command.
    #[error("shared error code")]
    Shared {
        /// The code.
        code: ErrorCode,
    },
}

impl From<ErrorCode> for TextParseError {
    fn from(code: ErrorCode) -> Self {
        Self::Shared { code }
    }
}

impl From<model::ParseError> for TextParseError {
    fn from(error: model::ParseError) -> Self {
        match error {
            model::ParseError::TooLarge => Self::TooLarge,
        }
    }
}

/// A parsed chapter: blocks in reading order, at most 16 levels deep.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TextDocument {
    /// The blocks, top to bottom.
    pub blocks: Vec<TextBlock>,
}

/// The kind of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TextListKind {
    /// Items with a bullet.
    Bulleted,
    /// Items numbered from one.
    Numbered,
}

/// One item of a list.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TextListItem {
    /// The blocks of the item.
    pub blocks: Vec<TextBlock>,
}

/// A block of the chapter.
#[expect(
    clippy::use_self,
    reason = "the UniFFI derive does not accept `Self` in a field type"
)]
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum TextBlock {
    /// A heading.
    Heading {
        /// 1 to 6; 1 is the largest.
        level: u8,
        /// Its text.
        spans: Vec<TextSpan>,
    },
    /// A paragraph.
    Paragraph {
        /// Its text.
        spans: Vec<TextSpan>,
    },
    /// A list.
    ListBlock {
        /// Bulleted or numbered.
        kind: TextListKind,
        /// The items, in order.
        items: Vec<TextListItem>,
    },
    /// A quotation.
    Quote {
        /// What is quoted.
        blocks: Vec<TextBlock>,
    },
    /// A block of code, whitespace kept.
    Code {
        /// The code.
        text: String,
    },
    /// A thematic break.
    Rule,
    /// An image on its own line.
    Image {
        /// A reference Rust resolves to a file; the renderer never fetches it.
        reference: ImageSource,
        /// The alternative text, empty when there is none.
        alt: String,
    },
}

/// A run of text inside a block.
#[expect(
    clippy::use_self,
    reason = "the UniFFI derive does not accept `Self` in a field type"
)]
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum TextSpan {
    /// Plain text.
    Text {
        /// The text.
        text: String,
    },
    /// Emphasis.
    Emphasis {
        /// What is emphasised.
        spans: Vec<TextSpan>,
    },
    /// Strong emphasis.
    Strong {
        /// What is emphasised.
        spans: Vec<TextSpan>,
    },
    /// Inline code.
    Code {
        /// The code.
        text: String,
    },
    /// A link; only `http` and `https` targets are kept.
    Link {
        /// The target URL, `http` or `https`.
        target: LinkTarget,
        /// The text of the link.
        spans: Vec<TextSpan>,
    },
    /// A forced line break.
    LineBreak,
}

impl From<&model::Document> for TextDocument {
    fn from(document: &model::Document) -> Self {
        Self {
            blocks: blocks(&document.blocks),
        }
    }
}

fn blocks(list: &[model::Block]) -> Vec<TextBlock> {
    list.iter().map(block).collect()
}

fn block(source: &model::Block) -> TextBlock {
    match source {
        model::Block::Heading { level, spans: list } => TextBlock::Heading {
            level: *level,
            spans: spans(list),
        },
        model::Block::Paragraph { spans: list } => TextBlock::Paragraph { spans: spans(list) },
        model::Block::List { kind, items } => list(*kind, items),
        model::Block::Quote { blocks: inner } => TextBlock::Quote {
            blocks: blocks(inner),
        },
        model::Block::Code { text } => TextBlock::Code { text: text.clone() },
        model::Block::Rule => TextBlock::Rule,
        model::Block::Image { source, alt } => TextBlock::Image {
            reference: source.clone(),
            alt: alt.clone(),
        },
    }
}

fn list(kind: model::ListKind, items: &[Vec<model::Block>]) -> TextBlock {
    let kind = match kind {
        model::ListKind::Bulleted => TextListKind::Bulleted,
        model::ListKind::Numbered => TextListKind::Numbered,
    };
    let items = items
        .iter()
        .map(|item| TextListItem {
            blocks: blocks(item),
        })
        .collect();
    TextBlock::ListBlock { kind, items }
}

fn spans(list: &[model::Span]) -> Vec<TextSpan> {
    list.iter().map(span).collect()
}

fn span(source: &model::Span) -> TextSpan {
    match source {
        model::Span::Text(text) => TextSpan::Text { text: text.clone() },
        model::Span::Emphasis(inner) => TextSpan::Emphasis {
            spans: spans(inner),
        },
        model::Span::Strong(inner) => TextSpan::Strong {
            spans: spans(inner),
        },
        model::Span::Code(text) => TextSpan::Code { text: text.clone() },
        model::Span::Link {
            target,
            spans: inner,
        } => TextSpan::Link {
            target: target.clone(),
            spans: spans(inner),
        },
        model::Span::LineBreak => TextSpan::LineBreak,
    }
}

#[cfg(test)]
mod tests {
    use super::{Reader, TextBlock, TextFormat, TextParseError, TextSpan};
    use crate::gate::Gate;

    const LIMIT: usize = 2_097_152;

    fn reader() -> Reader {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime");
        Reader::build(Gate::new(runtime.handle().clone()))
    }

    fn quoted_spans(input: &str) -> Vec<TextSpan> {
        let document = reader()
            .parse_text(TextFormat::Markdown, input.as_bytes().to_vec())
            .expect("parses");
        let quoted = match document.blocks.into_iter().next() {
            Some(TextBlock::Quote { blocks }) => blocks,
            _ => Vec::new(),
        };
        match quoted.into_iter().next() {
            Some(TextBlock::Paragraph { spans }) => spans,
            _ => Vec::new(),
        }
    }

    #[test]
    fn a_link_crosses_with_its_target_and_a_denied_one_does_not() {
        let spans = quoted_spans("> a [l](https://h/p) [x](javascript:1)");
        let links: Vec<&TextSpan> = spans
            .iter()
            .filter(|span| matches!(span, TextSpan::Link { .. }))
            .collect();
        assert_eq!(links.len(), 1);
        assert!(matches!(
            links.first(),
            Some(TextSpan::Link { target, .. }) if target.as_str() == "https://h/p"
        ));
    }

    #[test]
    fn blocks_cross_as_records_and_enums() {
        let input = b"# T\n\n![i](p.png)".to_vec();
        let document = reader()
            .parse_text(TextFormat::Markdown, input)
            .expect("parses");
        assert!(matches!(
            document.blocks.first(),
            Some(TextBlock::Heading { level: 1, .. })
        ));
        assert!(matches!(
            document.blocks.get(1),
            Some(TextBlock::Image { reference, .. }) if reference.as_str() == "p.png"
        ));
    }

    #[test]
    fn an_input_over_the_limit_is_too_large() {
        let over = reader().parse_text(TextFormat::Plain, vec![b'a'; LIMIT + 1]);
        assert_eq!(over, Err(TextParseError::TooLarge));
        let at_limit = reader().parse_text(TextFormat::Plain, vec![b'a'; LIMIT]);
        assert!(at_limit.is_ok());
    }
}
