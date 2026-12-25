//! The eight sorts of the books list (`BOOK-C4`).

use gatuno_content::{Order, OrderBy};

/// The sort of the books list. It is a closed type: the API takes a field and a direction, and
/// the list offers these eight pairs.
///
/// The app tier has its own `BrowseSort` for the launch intent of a destination; the two are
/// mapped variant by variant in the app tier, so this crate never depends on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Sort {
    /// Added, newest first: the default.
    #[default]
    AddedNewest,
    /// Added, oldest first.
    AddedOldest,
    /// Title, A to Z.
    TitleAscending,
    /// Title, Z to A.
    TitleDescending,
    /// Updated, newest first.
    UpdatedNewest,
    /// Updated, oldest first.
    UpdatedOldest,
    /// Published, newest first.
    PublishedNewest,
    /// Published, oldest first.
    PublishedOldest,
}

impl Sort {
    /// Every sort, in the order the sort sheet lists them.
    pub const ALL: [Self; 8] = [
        Self::AddedNewest,
        Self::AddedOldest,
        Self::TitleAscending,
        Self::TitleDescending,
        Self::UpdatedNewest,
        Self::UpdatedOldest,
        Self::PublishedNewest,
        Self::PublishedOldest,
    ];

    /// The field and the direction the list asks the server for.
    #[must_use]
    pub const fn order(self) -> (OrderBy, Order) {
        match self {
            Self::AddedNewest => (OrderBy::CreatedAt, Order::Desc),
            Self::AddedOldest => (OrderBy::CreatedAt, Order::Asc),
            Self::TitleAscending => (OrderBy::Title, Order::Asc),
            Self::TitleDescending => (OrderBy::Title, Order::Desc),
            Self::UpdatedNewest => (OrderBy::UpdatedAt, Order::Desc),
            Self::UpdatedOldest => (OrderBy::UpdatedAt, Order::Asc),
            Self::PublishedNewest => (OrderBy::Publication, Order::Desc),
            Self::PublishedOldest => (OrderBy::Publication, Order::Asc),
        }
    }
}
