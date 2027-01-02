//! Domain layer of the book-details feature.
//!
//! The state of the screen, the join of the three domains it reads, the choice of the primary
//! action, what is offered of the downloads, and the ports the application layer reads them
//! through.

mod action;
mod group;
mod heading;
mod join;
mod language;
mod model;
mod ports;
mod shelf;

pub use crate::domain::action::{Ask, Decision, Evidence, First, Follow, Learned, Run, decide};
pub use crate::domain::group::{Group, GroupPick, grouped, same_number};
pub use crate::domain::heading::{Heading, heading};
pub use crate::domain::join::{Inputs, rows, taken_back};
pub use crate::domain::language::{LanguageOption, Tongues, count_of, offered};
pub use crate::domain::model::{
    BookInfo, ChapterRow, Details, Failure, Openable, Paging, Primary, ReadCount, Reading, Source,
    State, failure_of, source_of,
};
pub use crate::domain::ports::{
    Cause, Changes, Desk, Library, Order, PortFuture, Readings, Reads, Turn, Wake, Watcher,
};
pub use crate::domain::shelf::{
    DownloadAll, Holding, Link, Mode, Notice, Phase, Pick, Removal, Said, Saved, Selected, Shelf,
    Strip, Tap, fits, marked, shown, tap_of,
};
