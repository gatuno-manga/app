//! What a chapter holds besides its pages: the parsed text of a text chapter, and the format of
//! a document chapter. Typed values only: no Boolean field and no message string.

use std::sync::Arc;

use gatuno_content::{ChapterContent, DocumentFormat, TextFormat as Written};
use gatuno_core::ErrorCode;

use crate::domain::ports::TextParsing;
use crate::domain::{Document, ParseError, Place, TextFormat, TextPosition};

impl From<Written> for TextFormat {
    fn from(format: Written) -> Self {
        match format {
            Written::Markdown => Self::Markdown,
            Written::Html => Self::Html,
            Written::Plain => Self::Plain,
        }
    }
}

/// The text of a text chapter, in the format it was written in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextBody {
    /// The format of the source text.
    pub format: TextFormat,
    /// The document, or why there is none. The document is shared: a state is cloned for every
    /// subscriber and a chapter is up to 2 MiB of text.
    pub document: Result<Arc<Document>, ParseError>,
    /// Its pages, and where its words are in the document (#942). Shared like the document.
    pub position: Arc<TextPosition>,
    /// The place to show first: the one the page the chapter opens at stands for.
    pub start: Place,
}

impl TextBody {
    /// The text `content`, written in `format`, parsed by `texts`.
    #[must_use]
    pub fn parsed(texts: &dyn TextParsing, format: TextFormat, content: &str) -> Self {
        let document = texts.parse(format, content.as_bytes()).map(Arc::new);
        let position = TextPosition::of(content, document.as_deref().ok());
        Self {
            format,
            document,
            position: Arc::new(position),
            start: Place::TOP,
        }
    }
}

/// What the loaded chapter holds besides pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Body {
    /// An image chapter: its pages are in [`crate::domain::Loaded::pages`].
    Pages,
    /// A text chapter, parsed.
    Text(TextBody),
    /// A document chapter: its file is asked for apart, as a page is.
    Document {
        /// PDF or EPUB.
        format: DocumentFormat,
        /// The size in bytes when the api gave it.
        size_bytes: Option<u64>,
    },
}

impl Body {
    /// The body of `content`; a text is parsed by `texts`.
    #[must_use]
    pub fn of(content: &ChapterContent, texts: &dyn TextParsing) -> Self {
        body_of(content, texts)
    }
}

fn body_of(content: &ChapterContent, texts: &dyn TextParsing) -> Body {
    match content {
        ChapterContent::Text { format, content } => {
            Body::Text(TextBody::parsed(texts, (*format).into(), content))
        }
        ChapterContent::Document {
            format, size_bytes, ..
        } => Body::Document {
            format: *format,
            size_bytes: *size_bytes,
        },
        ChapterContent::Images { .. } | ChapterContent::NotReady(_) => Body::Pages,
    }
}

/// Why a document chapter has no file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum DocumentError {
    /// No chapter is open: it is loading or it failed.
    NotLoaded,
    /// The open chapter is not a document chapter.
    NotADocument,
    /// The object closed while the file was asked for.
    Closed,
    /// The chapter changed (change chapter or retry) while the file was asked for.
    Superseded,
    /// The server does not answer, and the document is not downloaded.
    Offline,
    /// The file is over the maximum size.
    TooLarge,
    /// The file did not arrive in time.
    Timeout,
    /// The response is not a file of the format of the chapter.
    NotTheFormat,
    /// The file cannot be had.
    Miss,
    /// The request failed with a shared code.
    Code(ErrorCode),
}
