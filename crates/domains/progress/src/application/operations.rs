//! The running operations of the crate: the registry of `gatuno-core`, keyed by [`Scope`].

use crate::domain::Scope;

pub use gatuno_core::Cancelled;

/// The operations running now, by scope.
pub type Operations = gatuno_core::Operations<Scope>;

/// An operation's place in [`Operations`]; dropping it leaves the registry.
pub type Registration = gatuno_core::Registration<Scope>;
