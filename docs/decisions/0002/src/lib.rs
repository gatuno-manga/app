//! Fixture for ADR 0002: the same API surface with three ways to carry a newtype across `UniFFI`.

#[cfg(feature = "nt")]
pub mod newtype;
#[cfg(feature = "raw")]
pub mod raw;
#[cfg(feature = "rec")]
pub mod record;

uniffi::setup_scaffolding!();

/// Typed error code crossing the boundary.
#[derive(Debug, uniffi::Error)]
pub enum ErrorCode {
    /// The requested entity does not exist.
    NotFound,
}

impl std::fmt::Display for ErrorCode {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("not found")
    }
}

impl std::error::Error for ErrorCode {}
