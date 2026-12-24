//! Application layer of the downloads crate: what a caller asks of the queue. It reaches the
//! store, `content` and the disk only through the ports of `domain`.

mod downloads;
mod reconcile;
mod watch;

pub use crate::application::downloads::{Applied, Downloads, Ports};
pub use crate::application::reconcile::Reconciled;
pub use crate::application::watch::Watch;
