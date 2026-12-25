//! Helpers shared by the test files of the crate.

use gatuno_reader::adapters::FormatParser;
use gatuno_reader::application::ParseText;
use gatuno_reader::domain::{Block, Document, ParseError, Span, TextFormat};

/// Runs the use case over the real parser.
///
/// # Errors
///
/// [`ParseError::TooLarge`] for an input over the limit.
pub fn run(format: TextFormat, input: &[u8]) -> Result<Document, ParseError> {
    ParseText::new(FormatParser).run(format, input)
}

/// The blocks of an input under the limit; an input over it gives none, and the test that
/// expects blocks fails on the comparison.
#[must_use]
pub fn blocks(format: TextFormat, input: &str) -> Vec<Block> {
    run(format, input.as_bytes()).unwrap_or_default().blocks
}

/// The document of an input under the limit.
#[must_use]
pub fn parse(format: TextFormat, input: &str) -> Document {
    run(format, input.as_bytes()).unwrap_or_default()
}

/// A plain text span.
#[must_use]
pub fn text(value: &str) -> Span {
    Span::Text(value.to_owned())
}

/// A paragraph of `spans`.
#[must_use]
pub const fn paragraph(spans: Vec<Span>) -> Block {
    Block::Paragraph { spans }
}

/// A paragraph of one plain text span.
#[must_use]
pub fn line(value: &str) -> Block {
    paragraph(vec![text(value)])
}

/// The text of every span and block, in order: what flattening must keep.
#[must_use]
pub fn all_text(blocks: &[Block]) -> String {
    blocks.iter().map(block_text).collect()
}

fn block_text(block: &Block) -> String {
    match block {
        Block::Heading { spans, .. } | Block::Paragraph { spans } => spans_text(spans),
        Block::List { items, .. } => items.iter().map(|item| all_text(item)).collect(),
        Block::Quote { blocks } => all_text(blocks),
        Block::Code { text, .. } => text.clone(),
        Block::Rule | Block::Image { .. } => String::new(),
    }
}

fn spans_text(spans: &[Span]) -> String {
    spans.iter().map(span_text).collect()
}

fn span_text(span: &Span) -> String {
    match span {
        Span::Text(text) | Span::Code(text) => text.clone(),
        Span::Emphasis(inner) | Span::Strong(inner) | Span::Link { spans: inner, .. } => {
            spans_text(inner)
        }
        Span::LineBreak => String::new(),
    }
}

/// Every link target and image source of `blocks`, in order.
#[must_use]
pub fn references(blocks: &[Block]) -> Vec<String> {
    blocks.iter().flat_map(block_references).collect()
}

fn block_references(block: &Block) -> Vec<String> {
    match block {
        Block::Heading { spans, .. } | Block::Paragraph { spans } => span_references(spans),
        Block::List { items, .. } => items.iter().flat_map(|item| references(item)).collect(),
        Block::Quote { blocks } => references(blocks),
        Block::Image { source, .. } => vec![format!("image:{}", source.as_str())],
        Block::Code { .. } | Block::Rule => Vec::new(),
    }
}

fn span_references(spans: &[Span]) -> Vec<String> {
    spans.iter().flat_map(span_reference).collect()
}

fn span_reference(span: &Span) -> Vec<String> {
    match span {
        Span::Link { target, spans } => {
            let mut found = vec![format!("link:{}", target.as_str())];
            found.extend(span_references(spans));
            found
        }
        Span::Emphasis(inner) | Span::Strong(inner) => span_references(inner),
        Span::Text(_) | Span::Code(_) | Span::LineBreak => Vec::new(),
    }
}
