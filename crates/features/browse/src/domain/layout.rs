//! How the list is drawn (`BOOK-C8`): a choice of this device.

/// The layout of the books.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum LayoutMode {
    /// Cards in columns: the default.
    #[default]
    Grid,
    /// One row per book.
    List,
    /// Covers in columns, with no text.
    CoverOnly,
}

/// How many columns the grid has on a narrow window: 1 to 4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Columns(u32);

impl Columns {
    /// The fewest.
    pub const MIN: u32 = 1;
    /// The most.
    pub const MAX: u32 = 4;

    /// `count` columns, or the nearest count that is allowed.
    #[must_use]
    pub fn new(count: u32) -> Self {
        Self(count.clamp(Self::MIN, Self::MAX))
    }

    /// The count.
    #[must_use]
    pub const fn count(self) -> u32 {
        self.0
    }
}

impl Default for Columns {
    fn default() -> Self {
        Self(2)
    }
}

/// The layout choice of the device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Layout {
    /// The layout.
    pub mode: LayoutMode,
    /// The columns.
    pub columns: Columns,
}
