//! A book request and its id.

use gatuno_core::LinkTarget;

use crate::domain::{Draft, Moment};

/// The id of a request. Only this crate uses it, so it is not one of the ids of `gatuno-core`.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RequestId(String);

impl RequestId {
    /// The id, when `text` is not blank.
    #[must_use]
    pub fn new(text: &str) -> Option<Self> {
        (!text.trim().is_empty()).then(|| Self(text.to_owned()))
    }

    /// The text of the id.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What the admins did with a request.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// Nobody decided yet.
    Pending,
    /// An admin accepted it.
    Approved,
    /// An admin refused it.
    Rejected,
    /// A status this version does not know.
    Unknown,
}

/// A request for a book.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookRequest {
    /// The id.
    pub request_id: RequestId,
    /// The title of the book.
    pub title: String,
    /// Where the book can be found, as the user typed it.
    pub url: String,
    /// Why the user wants it.
    pub reason: Option<String>,
    /// What the admins did with it.
    pub status: Status,
    /// What the admin who refused it said.
    pub rejection_message: Option<String>,
    /// When the server created it, if it says.
    pub created_at: Option<Moment>,
}

impl BookRequest {
    /// The address as a link, `None` when it cannot be opened: it then shows as plain text. The
    /// server keeps what it takes, which is more than [`LinkTarget`] does.
    #[must_use]
    pub fn link(&self) -> Option<LinkTarget> {
        LinkTarget::new(&self.url).ok()
    }

    /// The request the server just created from `draft`: it answers the id only, and a new
    /// request is pending.
    #[must_use]
    pub fn created(request_id: RequestId, draft: Draft) -> Self {
        Self {
            created_at: Moment::of_uuid(request_id.as_str()),
            request_id,
            title: draft.title,
            url: draft.url,
            reason: draft.reason,
            status: Status::Pending,
            rejection_message: None,
        }
    }
}
