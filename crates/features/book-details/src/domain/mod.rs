//! Domain layer of the book-details feature: the state of the screen, the join of the three
//! domains it reads, and the ports the application layer reads them through.

mod join;
mod model;
mod ports;

pub use crate::domain::join::{Context, Inputs, Knowledge, primary, rows};
pub use crate::domain::model::{
    BookInfo, ChapterRow, Details, Failure, First, Follow, Openable, Paging, Primary, Reading,
    Source, State, failure_of, source_of,
};
pub use crate::domain::ports::{
    Changes, Library, PortFuture, Readings, Reads, States, Wake, Watcher,
};
