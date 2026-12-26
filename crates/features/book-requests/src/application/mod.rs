//! Application layer of the book-requests feature: use cases.
//!
//! [`ListScreen`] and [`FormScreen`] are the objects of the two screens; [`Hub`] is what they
//! share, so that a creation reaches the open lists.

mod board;
mod form;
mod hub;
mod list;

use std::sync::Arc;

pub use crate::application::form::FormScreen;
pub use crate::application::hub::Hub;
pub use crate::application::list::ListScreen;
use crate::domain::{Accounts, Requests, Server, UserChanges};

/// What the screens work through.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The requests, on the server and saved.
    pub requests: Arc<dyn Requests>,
    /// Who is signed in.
    pub accounts: Arc<dyn Accounts>,
    /// Whether the server answers.
    pub server: Arc<dyn Server>,
    /// What the open screens share.
    pub hub: Arc<Hub>,
}

/// Deletes the saved requests of whoever left, now (a sign-out the last run of the app did not
/// finish) and at each change of the session, until the task is aborted.
pub async fn forget_departed(requests: Arc<dyn Requests>, mut changes: Box<dyn UserChanges>) {
    loop {
        requests.forget_departed();
        changes.next().await;
    }
}
