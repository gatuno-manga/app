//! Domain layer of the profile feature: the state of the page and the ports it works through.

mod model;
mod ports;

pub use crate::domain::model::{
    Activity, Admission, Editing, Failure, FailureReason, Identity, ImageLimits, Known, Refresh,
    State, UploadId, UploadStatus,
};
pub use crate::domain::ports::{
    PortFuture, Profiles, Reach, Refreshed, ServerReach, Users, Watcher, Watching,
};
