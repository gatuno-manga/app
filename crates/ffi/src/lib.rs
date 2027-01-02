//! `UniFFI` boundary between the Rust core and the Kotlin app.
//!
//! [`Core`] is the one object Kotlin holds. Newtypes cross as ADR 0002 decided
//! (`docs/decisions/0002-newtypes-across-uniffi.md`). One file per crate, and one
//! `app_<module>.rs` per app-crate module, holds that crate's records, objects and errors.

mod account;
mod app;
mod app_bootstrap;
mod app_config;
mod app_destinations;
mod app_global_state;
mod app_lock;
mod app_lock_state;
mod app_navigation;
mod app_recovery;
mod app_server_change_commit;
mod app_server_change_prepare;
mod app_sign_out;
mod authentication;
mod book_details;
mod book_requests;
mod browse;
mod certificates;
mod constructor_guard;
mod content;
mod core;
mod core_object;
mod device;
mod downloads;
pub mod gate;
mod gate_guard;
mod home;
mod http;
mod images;
mod init_error;
mod library;
mod logging;
#[cfg(target_os = "android")]
pub mod platform_verifier;
mod preferences;
#[cfg(feature = "test-probes")]
mod probe_screen;
mod profile;
mod progress;
mod reader;
mod realtime;
pub mod refresh_port;
mod screen_guard;
mod session;
mod settings;
pub mod start;
mod store;
pub mod stream;

pub use core_object::Core;
pub use init_error::InitError;

uniffi::setup_scaffolding!();
