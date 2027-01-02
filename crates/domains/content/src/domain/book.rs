//! A book as the list and the details of the server give it.

use gatuno_core::BookId;

use crate::domain::standing::ListProgress;

/// A point in time as the server writes it (ISO 8601, UTC). Kept as text: the format sorts as
/// time does, and no screen needs more.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Timestamp(String);

impl Timestamp {
    /// Wraps the text the server sent.
    #[must_use]
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// The text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What kind of book it is. A name the server sends that this crate does not know is
/// [`BookType::Other`], as in v0.4.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BookType {
    /// A Japanese comic.
    Manga,
    /// A Korean comic.
    Manhwa,
    /// A Chinese comic.
    Manhua,
    /// A text book.
    Book,
    /// Anything else.
    Other,
}

impl BookType {
    /// The name the API uses, lowercase.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Manga => "manga",
            Self::Manhwa => "manhwa",
            Self::Manhua => "manhua",
            Self::Book => "book",
            Self::Other => "other",
        }
    }

    /// The type of a name the API sent, in any letter case.
    #[must_use]
    pub fn from_name(name: &str) -> Self {
        [Self::Manga, Self::Manhwa, Self::Manhua, Self::Book]
            .into_iter()
            .find(|each| each.name().eq_ignore_ascii_case(name))
            .unwrap_or(Self::Other)
    }
}

/// An author or a tag: an id and the name the server gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// The id on the server.
    pub identifier: String,
    /// The name.
    pub name: String,
}

/// What the server says about a book's cover image.
#[derive(Debug, Clone, PartialEq)]
pub struct CoverMetadata {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// Size of the file in bytes.
    pub size_bytes: Option<u64>,
    /// The MIME type.
    pub mime_type: Option<String>,
    /// The `BlurHash` placeholder.
    pub blur_hash: Option<String>,
    /// The dominant colour.
    pub dominant_color: Option<String>,
    /// The perceptual hash.
    pub p_hash: Option<String>,
    /// The entropy of the image.
    pub entropy: Option<f64>,
    /// The format the image had before the server converted it.
    pub format_origin: Option<String>,
}

/// The relations of a book, which a filter on them needs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Relations {
    /// The authors, in the order of the server.
    pub authors: Vec<Named>,
    /// The tags, in the order of the server.
    pub tags: Vec<Named>,
    /// The names of the sensitive-content classes the book has. Empty is "Safe".
    pub sensitive_content: Vec<String>,
}

/// What a row of a list shows of a book, for a caller that lists many (#986).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookFace {
    /// The id.
    pub book_id: BookId,
    /// The title, in the language the server chose.
    pub title: String,
    /// The URL of the one cover file of the book, `None` when it has none.
    pub cover: Option<String>,
    /// How many chapters the book has, as the server last said.
    pub total_chapters: Option<u32>,
}

/// A book.
#[derive(Debug, Clone, PartialEq)]
pub struct Book {
    /// The id.
    pub book_id: BookId,
    /// The title, in the language the server chose.
    pub title: String,
    /// The description.
    pub description: Option<String>,
    /// The URL of the one cover file of the book, at most [`COVER_WIDTH`] wide when the server
    /// has such a rendition. `None` when the book has no cover.
    ///
    /// [`COVER_WIDTH`]: crate::domain::COVER_WIDTH
    pub cover: Option<String>,
    /// What the server says about that file.
    pub cover_metadata: Option<CoverMetadata>,
    /// The kind of book.
    pub book_type: Option<BookType>,
    /// The year of publication.
    pub publication: Option<u32>,
    /// The BCP 47 tag of the language the book was first written in, as the server names it.
    /// `None` when the server does not say.
    pub original_language: Option<String>,
    /// How many chapters the book has.
    pub total_chapters: Option<u32>,
    /// When the server first saw the book.
    pub created_at: Option<Timestamp>,
    /// When the server last changed it.
    pub updated_at: Option<Timestamp>,
    /// The relations; `None` when the server did not send them, so they are not known.
    pub relations: Option<Relations>,
    /// What the server said of reading the book (#952). `progress` makes the position of it.
    pub list_progress: ListProgress,
}

impl From<Book> for BookFace {
    fn from(book: Book) -> Self {
        Self {
            book_id: book.book_id,
            title: book.title,
            cover: book.cover,
            total_chapters: book.total_chapters,
        }
    }
}
