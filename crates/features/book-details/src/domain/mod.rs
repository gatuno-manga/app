//! Domain layer of the book-details feature: the state of the screen, the join of the three
//! domains it reads, the choice of the primary action, and the ports the application layer reads them through.

mod action;
mod join;
mod model;
mod ports;

pub use crate::domain::action::{Ask, Decision, Evidence, First, Follow, Learned, Run, decide};
pub use crate::domain::join::{Inputs, rows};
pub use crate::domain::model::{
    BookInfo, ChapterRow, Details, Failure, Openable, Paging, Primary, Reading, Source, State,
    failure_of, source_of,
};
pub use crate::domain::ports::{
    Cause, Changes, Library, PortFuture, Readings, Reads, States, Wake, Watcher,
};
