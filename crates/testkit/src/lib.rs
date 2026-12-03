//! Test fixtures for the Gatuno workspace.
//!
//! Each fixture is hermetic: it binds only loopback addresses on random ports
//! and cleans up after itself where the dependency allows it. The crate is a
//! dev-dependency only and must never be reachable from production code.
//!
//! - [`HttpMock`]: a wiremock server for stubbing the Gatuno API.
//! - [`MqttBroker`]: an in-process rumqttd broker, plain or TLS.
//! - [`TestCa`]: a generated CA and server certificate for the TLS broker.
//! - [`block_on`]: runs a future for tests, since `#[tokio::test]` trips the lints.
//! - [`TempSqlite`]: a database file in a temporary directory.

mod error;
mod http;
mod mqtt;
mod runtime;
mod sqlite;
mod tls;

pub use error::TestkitError;
pub use http::HttpMock;
pub use mqtt::MqttBroker;
pub use runtime::block_on;
pub use sqlite::TempSqlite;
pub use tls::TestCa;
/// Re-exported so tests mount stubs with the same wiremock version as the fixture.
pub use wiremock;
