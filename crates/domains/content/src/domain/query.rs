//! The list query: paging, order, search and filters, as the API takes them.

use crate::domain::book::BookType;

/// The field the list is ordered by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OrderBy {
    /// When the server first saw the book.
    CreatedAt,
    /// When the server last changed the book.
    UpdatedAt,
    /// The title.
    Title,
    /// The year of publication.
    Publication,
}

impl OrderBy {
    /// The value of the `orderBy` parameter.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CreatedAt => "createdAt",
            Self::UpdatedAt => "updatedAt",
            Self::Title => "title",
            Self::Publication => "publication",
        }
    }
}

/// The direction of the order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Order {
    /// Smallest first.
    Asc,
    /// Largest first.
    Desc,
}

impl Order {
    /// The value of the `order` parameter.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Asc => "ASC",
            Self::Desc => "DESC",
        }
    }
}

/// How a list of ids combines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Logic {
    /// Every id.
    All,
    /// Any id.
    Any,
}

impl Logic {
    /// The value of a `*Logic` parameter.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::All => "and",
            Self::Any => "or",
        }
    }
}

/// How the year of a [`Publication`] filter compares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PublicationOperator {
    /// Equal to the year.
    Equal,
    /// After the year.
    After,
    /// Before the year.
    Before,
    /// The year or after.
    AtLeast,
    /// The year or before.
    AtMost,
}

impl PublicationOperator {
    /// The value of the `publicationOperator` parameter.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Equal => "eq",
            Self::After => "gt",
            Self::Before => "lt",
            Self::AtLeast => "gte",
            Self::AtMost => "lte",
        }
    }
}

/// The publication-year filter. A year of 0 is no filter: the server ignores it, and so does the
/// offline list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Publication {
    /// The year.
    pub year: u32,
    /// How the year of a book compares to it.
    pub operator: PublicationOperator,
}

/// A filter on ids (tags, excluded tags, authors) and how they combine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdFilter {
    /// The ids. Empty means no filter.
    pub ids: Vec<String>,
    /// How the ids combine.
    pub logic: Logic,
}

impl IdFilter {
    /// No ids, combined as `logic` once some are added.
    #[must_use]
    pub const fn none(logic: Logic) -> Self {
        Self {
            ids: Vec::new(),
            logic,
        }
    }
}

/// One page of the list, with the order, the search and the filters. The default is what the
/// first page of the Livros tab asks for: 20 books, newest added first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListQuery {
    /// The page, from 1.
    pub page: u32,
    /// The page size. The server refuses less than [`ListQuery::MIN_LIMIT`]; a smaller value is
    /// raised to it, online and offline (see [`ListQuery::effective_limit`]).
    pub limit: u32,
    /// The field to order by.
    pub order_by: OrderBy,
    /// The direction.
    pub order: Order,
    /// Text the title must contain (online, the server also searches descriptions).
    pub search: Option<String>,
    /// The publication-year filter.
    pub publication: Option<Publication>,
    /// The types to keep. Empty means every type.
    pub types: Vec<BookType>,
    /// The sensitive-content classes to keep; `Safe` or `0` means a book with none. The caller
    /// decides what to ask for: the rule that forces `Safe` from the setting is not here.
    pub sensitive_content: Vec<String>,
    /// Tags the book must have.
    pub tags: IdFilter,
    /// Tags the book must not have.
    pub exclude_tags: IdFilter,
    /// Authors the book must have.
    pub authors: IdFilter,
}

impl ListQuery {
    /// The smallest page size the server accepts (`limit >= 5`).
    pub const MIN_LIMIT: u32 = 5;

    /// The page size that is sent and applied: `limit`, at least [`ListQuery::MIN_LIMIT`].
    #[must_use]
    pub fn effective_limit(&self) -> u32 {
        self.limit.max(Self::MIN_LIMIT)
    }
}

impl Default for ListQuery {
    fn default() -> Self {
        Self {
            page: 1,
            limit: 20,
            order_by: OrderBy::CreatedAt,
            order: Order::Desc,
            search: None,
            publication: None,
            types: Vec::new(),
            sensitive_content: Vec::new(),
            tags: IdFilter::none(Logic::All),
            exclude_tags: IdFilter::none(Logic::Any),
            authors: IdFilter::none(Logic::All),
        }
    }
}
