//! Domain layer of the preferences crate: the typed values, the protected-read results, the
//! errors and the two ports. It imports only `gatuno-core`, `std` and `thiserror`.

mod error;
mod ports;
mod protected;
mod values;

pub use crate::domain::error::PreferencesError;
pub use crate::domain::ports::{
    ProtectedFailure, ProtectedKey, ProtectedValues, SettingsText, SettingsTextError,
};
pub use crate::domain::protected::{
    LockSnapshot, LockState, LockValues, ProtectedRead, Unreadable,
};
pub use crate::domain::values::{
    BookType, DeviceCredential, DownloadNetwork, DownloadRules, LockMode, SensitiveContent, Theme,
};
