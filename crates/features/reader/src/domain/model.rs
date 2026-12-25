//! The document model: what the renderer of a text chapter draws, and nothing else.

use std::collections::HashSet;

/// The deepest nesting a [`Document`] has, in levels.
///
/// A block in a quote in a list is three levels, and a span inside a link inside a paragraph is
/// three more. Content that would open a level 17 is flattened into level 16 and keeps its text.
pub const MAX_DEPTH: usize = 16;

/// The largest input the parser accepts, in bytes (2 MiB). An input of exactly this size
/// parses; one byte more is refused before any parsing.
pub const MAX_INPUT_BYTES: usize = 2_097_152;

/// The format a text chapter is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextFormat {
    /// HTML, read as a fragment: scripts, styles and attributes other than `href`, `src`, `alt`,
    /// the `start` of a list and the language in the `class` of code are dropped.
    Html,
    /// `CommonMark`; raw HTML inside it is dropped.
    Markdown,
    /// Text with blank lines between paragraphs.
    Plain,
}

/// Why a text chapter gave no document. Malformed input is never an error: it gives a model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The input is larger than [`MAX_INPUT_BYTES`].
    #[error("text chapter larger than the limit")]
    TooLarge,
}

/// A parsed chapter: blocks in reading order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Document {
    /// The blocks, top to bottom.
    pub blocks: Vec<Block>,
}

/// The largest [`ListStart`], above and below zero: the nine digits of a `CommonMark` marker.
pub const MAX_LIST_START: i32 = 999_999_999;

/// The longest [`CodeLanguage`], in bytes.
pub const MAX_LANGUAGE_BYTES: usize = 32;

/// The kind of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ListKind {
    /// Items with a bullet.
    Bulleted,
    /// Items numbered one by one from a start.
    Numbered(ListStart),
}

/// The number of the first item of a numbered list, 1 unless the chapter says another. HTML
/// allows zero and negative ones.
///
/// It is within [`MAX_LIST_START`] of zero, so the number of any item of a chapter fits an
/// `i32`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ListStart(i32);

impl ListStart {
    /// The start `number`, or 1 when it is out of range.
    #[must_use]
    pub fn new(number: i64) -> Self {
        let small = i32::try_from(number).ok();
        small
            .filter(|start| (-MAX_LIST_START..=MAX_LIST_START).contains(start))
            .map_or_else(Self::default, Self)
    }

    /// The number.
    #[must_use]
    pub const fn get(self) -> i32 {
        self.0
    }
}

impl Default for ListStart {
    fn default() -> Self {
        Self(1)
    }
}

/// The language a block of code says it is in, such as `rust` or `c++`, in lower case.
///
/// It is a short name of ASCII letters, digits and `+ - . _ #`, so what a chapter puts there
/// cannot be a text of its own. It is not checked against a list of languages.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CodeLanguage(String);

impl CodeLanguage {
    /// The language `name`, or `None` when it is empty, longer than [`MAX_LANGUAGE_BYTES`] or
    /// holds another character.
    #[must_use]
    pub fn new(name: &str) -> Option<Self> {
        let named = |byte: u8| byte.is_ascii_alphanumeric() || b"+-._#".contains(&byte);
        let short = !name.is_empty() && name.len() <= MAX_LANGUAGE_BYTES;
        (short && name.bytes().all(named)).then(|| Self(name.to_ascii_lowercase()))
    }

    /// The name.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A reference that is not allowed: its scheme, its path or its characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("reference not allowed")]
pub struct InvalidReference;

/// The target of a link: an `http` or `https` URL, the only schemes a link keeps.
///
/// The value is normalised: tabs and line breaks are removed and the ends trimmed, so what a
/// platform URL parser reads is what the check read. The scheme is lower case.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LinkTarget(pub(crate) String);

impl LinkTarget {
    /// The normalised URL.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Where an image comes from, as the chapter wrote it, normalised like a [`LinkTarget`].
///
/// It is an `http` or `https` URL, or a plain relative reference: no scheme, no leading `/` or
/// `\`, no `..` segment (also as `%2e%2e` or `..;x`), and no percent escape of `.`, `/`, `\`,
/// `:`, `%` or a control character. Other escapes, such as `%20`, stay legal.
///
/// The value is an opaque URL relative to the chapter base, `<server>/chapters/<chapter id>/`
/// (#785). A resolver resolves it as a URL against that base through the Rust HTTP client only, and never decodes it into a path, never
/// opens it as a file and never hands it to a platform URL parser or a default image loader.
/// The renderer never fetches it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ImageSource(pub(crate) String);

impl ImageSource {
    /// The normalised reference.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A block of the chapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Block {
    /// A heading of level 1 to 6.
    Heading {
        /// 1 is the largest.
        level: u8,
        /// The text of the heading.
        spans: Vec<Span>,
    },
    /// A paragraph.
    Paragraph {
        /// The text of the paragraph.
        spans: Vec<Span>,
    },
    /// A list; each item holds blocks.
    List {
        /// Bulleted or numbered.
        kind: ListKind,
        /// The items, in order.
        items: Vec<Vec<Self>>,
    },
    /// A quotation.
    Quote {
        /// What is quoted.
        blocks: Vec<Self>,
    },
    /// A block of code, whitespace kept.
    Code {
        /// The language, when the chapter names one.
        language: Option<CodeLanguage>,
        /// The code.
        text: String,
    },
    /// A thematic break.
    Rule,
    /// An image on its own line.
    Image {
        /// The reference Rust resolves to a file.
        source: ImageSource,
        /// The alternative text, empty when the chapter gave none.
        alt: String,
    },
}

/// A run of text inside a block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Span {
    /// Plain text.
    Text(String),
    /// Emphasised spans.
    Emphasis(Vec<Self>),
    /// Strongly emphasised spans.
    Strong(Vec<Self>),
    /// Inline code.
    Code(String),
    /// A link with an allowed target.
    Link {
        /// Where it goes.
        target: LinkTarget,
        /// The text of the link.
        spans: Vec<Self>,
    },
    /// A forced line break.
    LineBreak,
}

impl Document {
    /// The nesting depth of the document: an empty one is 0, a lone paragraph with plain text
    /// is 1. It never exceeds [`MAX_DEPTH`] for a document the parser built.
    #[must_use]
    pub fn depth(&self) -> usize {
        blocks_depth(&self.blocks)
    }

    /// The references of the images the chapter shows.
    #[must_use]
    pub fn images(&self) -> HashSet<ImageSource> {
        let mut found = HashSet::new();
        collect_images(&self.blocks, &mut found);
        found
    }
}

fn collect_images(blocks: &[Block], found: &mut HashSet<ImageSource>) {
    for block in blocks {
        collect_block(block, found);
    }
}

fn collect_block(block: &Block, found: &mut HashSet<ImageSource>) {
    match block {
        Block::Image { source, .. } => found.extend([source.clone()]),
        Block::List { items, .. } => items.iter().for_each(|item| collect_images(item, found)),
        Block::Quote { blocks } => collect_images(blocks, found),
        Block::Heading { .. } | Block::Paragraph { .. } | Block::Code { .. } | Block::Rule => {}
    }
}

fn blocks_depth(blocks: &[Block]) -> usize {
    blocks.iter().map(block_depth).max().unwrap_or(0)
}

fn block_depth(block: &Block) -> usize {
    inner_depth(block).saturating_add(1)
}

fn inner_depth(block: &Block) -> usize {
    match block {
        Block::Heading { spans, .. } | Block::Paragraph { spans } => spans_depth(spans),
        Block::List { items, .. } => items
            .iter()
            .map(|item| blocks_depth(item))
            .max()
            .unwrap_or(0),
        Block::Quote { blocks } => blocks_depth(blocks),
        Block::Code { .. } | Block::Rule | Block::Image { .. } => 0,
    }
}

fn spans_depth(spans: &[Span]) -> usize {
    spans.iter().map(span_depth).max().unwrap_or(0)
}

fn span_depth(span: &Span) -> usize {
    match span {
        Span::Text(_) | Span::Code(_) | Span::LineBreak => 0,
        Span::Emphasis(spans) | Span::Strong(spans) | Span::Link { spans, .. } => {
            spans_depth(spans).saturating_add(1)
        }
    }
}
