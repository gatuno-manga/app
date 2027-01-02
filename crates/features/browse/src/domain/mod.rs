//! Domain layer of the browse feature: the query with its sort and filter, the layout, the launch
//! intent, the state of the list and the ports.
//!
//! It imports `gatuno-core`, `gatuno-content` (the book list it reads) and std only.

mod filter;
mod labels;
mod launch;
mod layout;
mod ports;
mod query;
mod sort;
mod state;

pub use crate::domain::filter::{
    ActiveFilter, Draft, Filter, FilterEdit, LAST_YEAR, Pick, SensitiveClass, TagPick,
};
pub use crate::domain::labels::{Label, LabelKind, Names, Options};
pub use crate::domain::launch::{FocusRequest, Launch, LaunchFocus, Opening};
pub use crate::domain::layout::{Columns, Layout, LayoutMode};
pub use crate::domain::ports::{
    Books, Labels, LayoutError, LayoutStore, PortFuture, Positions, Reach, Scope, ServerReach,
    Watcher, Watching,
};
pub use crate::domain::query::{DEBOUNCE, PAGE_SIZE, Query};
pub use crate::domain::sort::Sort;
pub use crate::domain::state::{Failure, HIDDEN_RUN, Load, More, Notice, Sheet, Source, State};
