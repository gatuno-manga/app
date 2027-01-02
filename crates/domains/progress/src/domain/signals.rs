//! What the triggers of a run watch besides the session's scope.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

/// Whether the server answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Server {
    /// It answers.
    Reachable,
    /// It does not.
    Unreachable,
}

/// Whether the app is on the screen.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Shown {
    /// It is.
    #[default]
    Foreground,
    /// It is not.
    Background,
}

/// The values now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Conditions {
    /// The server.
    pub server: Server,
    /// The app.
    pub app: Shown,
}

/// The sources the triggers wake on: the auth state, the reachability and the lifecycle.
pub trait SyncSignals: Send + fmt::Debug {
    /// The values now.
    fn conditions(&self) -> Conditions;

    /// Waits until the auth state, the reachability or the lifecycle changes; `None` when a
    /// source is gone.
    fn changed(&mut self) -> Pin<Box<dyn Future<Output = Option<()>> + Send + '_>>;
}
