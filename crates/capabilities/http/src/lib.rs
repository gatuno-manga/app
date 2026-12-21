//! The http capability crate: the one HTTP client of the app.
//!
//! reqwest with rustls-platform-verifier. The bearer token, the cookies and `x-device-id` go
//! only to the server origin, also across redirects; every request captures the session's
//! (generation, user id) when it starts and a result of an older one is dropped. Until a base
//! URL is set the client is in the "no server" state: a request to a server path fails with
//! [`HttpError::NoServer`] and opens no connection.
//!
//! No response body is decoded: no decompression feature of reqwest is enabled, so a
//! `Content-Encoding` the server sets reaches the caller with the bytes as sent.
//!
//! The refresh call and the retry after a 401 are not here (#563).

mod client;
pub mod constants;
mod error;
#[doc(hidden)]
pub mod request;
mod response;
#[doc(hidden)]
pub mod transport;

#[cfg(feature = "test-support")]
mod test_support;

pub use client::{Config, Http};
pub use constants::endpoint;
pub use error::{BaseUrlAlreadySet, BuildError, HttpError};
pub use request::{RequestBuilder, Target};
pub use response::Response;
pub use transport::{Reply, ReplyFuture, SentRequest, TransportFailure, WireResponse};
