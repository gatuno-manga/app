//! Domain layer of the home feature: the state of the screen and the ports it reads through.

mod model;
mod ports;

pub use crate::domain::model::{
    CONTINUE_BOOKS, FEATURED_BOOKS, HomeBook, Retry, SECTION_BOOKS, Section, SectionError, Sort,
    SortDirection, SortField, State, Status, Visibility,
};
pub use crate::domain::ports::{
    Accounts, Library, PortFuture, Positions, Reach, Recents, ServerReach, Watcher, Watching,
};
