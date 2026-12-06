//! The destination table and its guards (#408).

/// Where the app can be. A closed type: #408 owns the table and adds the other variants.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Destination {
    /// The home screen.
    Home,
}
