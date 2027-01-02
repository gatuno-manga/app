//! What a read of saved-and-served data asks for, and what it needs to know about the server.
//! They are here because the read-through helper of the store, the client and the crates in
//! between all name them, and none of those may depend on every other.

use std::future::Future;

/// How far a read goes to get an answer from the server before it takes what is saved on this
/// device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Ask {
    /// Ask the server, unless it is known to be away and something is saved: that is the answer
    /// at once. For what the app loads on its own.
    #[default]
    Saved,
    /// Ask the server also while it is known to be away, and take what is saved when it does not
    /// answer. For what the user asked for again: a refresh or a Retry.
    Server,
    /// Ask the server and take nothing else. For work that a saved copy cannot do.
    ServerOnly,
}

/// How long a request waits while the server says "too many requests" (#944, #973).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Waiting {
    /// As long as the rule of the client allows.
    #[default]
    Full,
    /// Only a moment: something saved can be shown instead.
    Brief,
}

/// Whether the server answers, for whoever has to choose between it and what is saved.
pub trait ServerPresence: Sync {
    /// Whether the server is known to be away. It touches memory only.
    fn is_away(&self) -> bool;

    /// Whether the server is away once that is certain: after a request that timed out it waits
    /// for the check of the server that the timeout started. It takes no longer than one timeout.
    fn confirm_away(&self) -> impl Future<Output = bool> + Send;
}
