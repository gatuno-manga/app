//! What the downloads page shows, as pure functions of the records, and the ports it reads through.

mod arrangement;
mod page;
mod ports;

pub use crate::domain::arrangement::{Arrangement, Sort};
pub use crate::domain::page::{
    Attention, BookRow, Item, LARGEST, LOW_SPACE, Link, Notice, Now, Offers, Others, Page, Phase,
    Portion, Removal, Room, Seen, Space, Standing, State, Viewer,
};
pub use crate::domain::ports::{
    Cause, Changes, Order, PortFuture, Shelf, Unreadable, Wake, Watcher,
};
