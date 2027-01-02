//! Whether an answer can be a file of a chapter (#897).
//!
//! A captive portal or a proxy answers a request for a file with 200 and a page of its own. A
//! document has no size in the manifest, so nothing else would tell. The rule is narrow, since a type
//! is often wrong: the api stores documents, and images it does not know, as
//! `application/octet-stream`, and other hosts send what they like or nothing.

use crate::domain::file::FileName;

/// What the manifest says a file is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FileKind {
    /// A page.
    Image,
    /// A PDF document.
    Pdf,
    /// An EPUB document.
    Epub,
}

/// A web page, which no file of a chapter is.
const PAGES: [&str; 2] = ["text/html", "application/xhtml+xml"];

/// The other types that are no image. `image/svg+xml` is one.
const DATA: [&str; 3] = ["application/json", "application/xml", "application/pdf"];

impl FileKind {
    /// The kind of the file with this name in the directory of its chapter, in whatever folder of
    /// it (`v2/document.pdf`, #983).
    #[must_use]
    pub fn of(name: &FileName) -> Self {
        match name.as_str().rsplit('/').next().unwrap_or_default() {
            "document.pdf" => Self::Pdf,
            "document.epub" => Self::Epub,
            _ => Self::Image,
        }
    }

    /// Whether an answer with this `Content-Type` can be the file; one without can. A document is
    /// told by its first bytes, so its type only has to be no web page.
    #[must_use]
    pub fn allows(self, media: Option<&str>) -> bool {
        let text = media.unwrap_or_default().split(';').next();
        let essence = text.unwrap_or_default().trim().to_ascii_lowercase();
        let page = PAGES.contains(&essence.as_str());
        let data = essence.starts_with("text/") || DATA.contains(&essence.as_str());
        match self {
            Self::Image => !page && !data,
            Self::Pdf | Self::Epub => !page,
        }
    }

    /// The first bytes of every file of the kind, as the reader asks for them; none for an image,
    /// whose formats are many.
    #[must_use]
    pub const fn magic(self) -> &'static [u8] {
        match self {
            Self::Image => b"",
            Self::Pdf => b"%PDF-",
            Self::Epub => b"PK\x03\x04",
        }
    }
}
