//! Adapters of the preferences crate: the settings file on disk and the protected entries in the
//! secret store. Only this layer imports a capability crate.

mod file;
mod secret;

pub use file::SettingsFile;
pub use secret::SecretProtected;
