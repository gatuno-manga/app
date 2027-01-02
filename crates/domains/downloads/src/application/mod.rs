//! Application layer of the downloads crate.
//!
//! What a caller asks of the queue, and the file transfer that runs it. It reaches the store,
//! `content`, the server and the disk only through the ports of `domain`.

mod auto;
mod book;
mod bulk;
mod downloads;
mod ended;
mod engine;
mod fetch;
mod follow;
mod gate;
mod hold;
mod intent;
mod operations;
mod pauses;
mod reading;
mod reconcile;
mod seen;
mod task;
mod unsaved;
mod watch;

pub use crate::application::auto::{
    AutoDownload, AutoPorts, Following, Outcome, STALE_AFTER, WORKER_BUDGET,
};
pub use crate::application::book::{BookOrder, BookQueue, BookQueued, WholeBook};
pub use crate::application::bulk::Bulk;
pub use crate::application::downloads::{Applied, Asking, Downloads, Ports, QueuedFor};
pub use crate::application::ended::Ended;
pub use crate::application::engine::{AlreadyRunning, Drain, Drained, Engine, Gear};
pub use crate::application::intent::{Intent, Intents};
pub use crate::application::operations::Cancelled;
pub use crate::application::reading::Reading;
pub use crate::application::reconcile::Reconciled;
pub use crate::application::watch::{Changes, Watch};
