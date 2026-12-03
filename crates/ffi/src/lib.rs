//! `UniFFI` boundary between the Rust core and the Kotlin app.
//!
//! [`Core`] is the one object Kotlin holds; feature exports register on it as
//! the feature crates land. Newtypes cross as ADR 0002 decided
//! (`docs/decisions/0002-newtypes-across-uniffi.md`); none are exported yet.

mod core_object;
#[cfg(target_os = "android")]
pub mod platform_verifier;

pub use core_object::Core;

uniffi::setup_scaffolding!();
