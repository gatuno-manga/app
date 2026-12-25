//! Domain layer of the account crate: the profile, the watched state and its summary, the
//! image rules of an upload, the typed errors and the ports. It imports only `gatuno-core`,
//! `std` and `thiserror`.

mod error;
mod image;
mod ports;
mod profile;
mod state;

pub use crate::domain::error::{CacheError, RefreshError, UploadError};
pub use crate::domain::image::{HEAD_BYTES, ImageFormat, ImageKind, Upload, checked};
pub use crate::domain::ports::{
    FileRead, FileUnreadable, Identity, IdentityChanges, ImageFiles, Loaded, Origin, PortFuture,
    ProfileRepository, Stored,
};
pub use crate::domain::profile::{BanState, BanStatus, Profile, Timestamp};
pub use crate::domain::state::{ProfileState, ProfileSummary, SignedIn};
