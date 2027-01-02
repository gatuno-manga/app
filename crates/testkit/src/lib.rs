//! Test fixtures for the Gatuno workspace.
//!
//! Each fixture is hermetic: it binds only loopback addresses on random ports
//! and cleans up after itself where the dependency allows it. The crate is a
//! dev-dependency only and must never be reachable from production code.
//!
//! - [`HttpMock`]: a wiremock server for stubbing the Gatuno API.
//! - [`api_methods`]: the methods the api has for a path, which [`HttpMock`] holds a request to.
//! - [`recorded`] and [`recorded_with`]: what a real api answered, as the start of a fixture.
//! - [`HttpsListener`]: an HTTPS server with a certificate of a [`TestCa`] and scripted responses.
//! - [`FixedReplyListener`]: a TCP server that answers every connection with the same bytes.
//! - [`MqttBroker`]: an in-process rumqttd broker, plain or TLS.
//! - [`TestCa`]: a generated CA; it signs the certificates of the TLS broker and of the HTTPS
//!   listener.
//! - [`block_on`]: runs a future for tests, since `#[tokio::test]` trips the lints.
//! - [`block_on_paused`]: the same on a current-thread runtime with the clock paused; see [`time`].
//! - [`TempSqlite`]: a database file in a temporary directory.
//! - [`in_memory_store`]: an in-memory store with a chosen list of migration sets.
//! - [`signed_in_session`]: a session signed in on a server.
//! - [`check_sets_against_table`]: compares migration sets with `architecture.toml`.
//! - [`runtime`] and [`bench`]: a runtime that outlives a measured loop, and the count of the
//!   operations that failed in a benchmark.

pub mod bench;
mod biometric;
mod error;
mod http;
mod https;
mod mqtt;
mod recorded;
mod routes;
mod runtime;
mod secret_store;
mod session;
mod sqlite;
mod store;
mod table_check;
mod tcp;
pub mod time;
mod tls;

pub use biometric::{FakeBiometricPrompt, PendingPrompt};
pub use error::TestkitError;
pub use http::HttpMock;
pub use https::{HttpsListener, ReceivedRequest, Refusal, ScriptedResponse};
pub use mqtt::MqttBroker;
pub use recorded::{recorded, recorded_first, recorded_with};
pub use routes::{api_allows, api_methods};
pub use runtime::{block_on, block_on_paused, runtime};
pub use secret_store::FakeSecretStore;
pub use session::signed_in_session;
pub use sqlite::TempSqlite;
pub use store::in_memory_store;
pub use table_check::{check_sets_against_table, declared};
pub use tcp::{FixedReplyListener, RefusedPort, SilentPort};
pub use tls::{IssuedCertificate, TestCa, Validity};
/// Re-exported so tests mount stubs with the same wiremock version as the fixture.
pub use wiremock;
