//! The running operations of the engine: the registry of `gatuno-core`, keyed by request scope.

use gatuno_core::RequestScope;

pub use gatuno_core::Cancelled;

/// The operations running now, by scope.
pub(super) type Operations = gatuno_core::Operations<RequestScope>;
