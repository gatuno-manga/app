//! The ports over the capability crates; `preferences` and `account` are used as they are. A
//! current value and a new watcher touch memory only: the screen asks for both on the main
//! thread.

use std::fmt;
use std::future::Future;
use std::pin::Pin;

use gatuno_core::UserId;

/// The future an async port call returns.
pub type PortFuture<'port, T> = Pin<Box<dyn Future<Output = T> + Send + 'port>>;

/// Tells that a value changed. The value itself is read from its source, so a late reader never
/// gets an old one.
pub trait Changes: Send + fmt::Debug {
    /// Waits for the next change; `None` when the source is gone.
    fn next(&mut self) -> PortFuture<'_, Option<()>>;
}

/// Who is signed in, as `session` knows it.
pub trait Users: Send + Sync + fmt::Debug {
    /// The user now; `None` for a guest.
    fn current(&self) -> Option<UserId>;

    /// The changes from now on.
    fn changes(&self) -> Box<dyn Changes>;
}

/// Whether the device can authenticate its user.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScreenLock {
    /// It has a screen lock or a biometric.
    Present,
    /// It has neither.
    Absent,
}

/// "Device can authenticate" of `device`, which the shell reads again on each resume.
pub trait ScreenLockPort: Send + Sync + fmt::Debug {
    /// The value now.
    fn current(&self) -> ScreenLock;

    /// The changes from now on.
    fn changes(&self) -> Box<dyn Changes>;
}

/// The address of the server. It is set once in a run of the app, before any settings page can
/// be opened, so it has no changes.
pub trait Server: Send + Sync + fmt::Debug {
    /// The host, with the port when it is not the default one; `None` when no server is set.
    fn host(&self) -> Option<String>;
}
