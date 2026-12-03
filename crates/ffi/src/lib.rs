//! `UniFFI` boundary between the Rust core and the Kotlin app.
//!
//! [`Core`] is the one object Kotlin holds; features register through `registry`, whose
//! fixed list holds every feature crate. Newtypes cross as ADR 0002 decided
//! (`docs/decisions/0002-newtypes-across-uniffi.md`); none are exported yet.

mod core_object;
#[cfg(target_os = "android")]
pub mod platform_verifier;
pub mod registry;

pub use core_object::{Core, CoreError};

uniffi::setup_scaffolding!();
