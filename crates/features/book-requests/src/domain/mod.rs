//! Domain layer of the book-requests feature: the requests, the state of the two screens, the
//! rules of paging and validation, and the ports.

mod form;
mod journal;
mod list;
mod moment;
mod ports;
mod request;

pub use crate::domain::form::{
    Draft, Field, FieldState, FormState, Refusal, Refusals, Stage, SubmitError,
};
pub use crate::domain::journal::{Journal, Mark};
pub use crate::domain::list::{
    Failure, ListState, Load, More, PAGE_SIZE, Page, Source, is_whole_list,
};
pub use crate::domain::moment::Moment;
pub use crate::domain::ports::{
    Accounts, CacheError, PortFuture, Requests, Returns, Server, UserChanges,
};
pub use crate::domain::request::{BookRequest, RequestId, Status};
