//! The http capability crate: the one HTTP client of the app.
//!
//! reqwest with rustls-platform-verifier, and nothing else decides trust: no public item takes a
//! root certificate or a certificate verifier. The `test-roots` cargo feature, which no manifest
//! enables, compiles the one exception for TLS tests, `Http::build_with_roots`. The bearer token, the cookies and `x-device-id` go
//! only to the server origin, also across redirects; every request captures the session's
//! (generation, user id) when it starts and a result of an older one is dropped. Until a base
//! URL is set the client is in the "no server" state: a request to a server path fails with
//! [`HttpError::NoServer`] and opens no connection.
//!
//! No response body is decoded: no decompression feature of reqwest is enabled, so a
//! `Content-Encoding` the server sets reaches the caller with the bytes as sent.
//!
//! A redirect from https to http is refused for every request ([`HttpError::RedirectRefused`])
//! unless [`RequestBuilder::allow_downgrade`]. A probe of an address the user typed is
//! [`RequestBuilder::same_origin_only`], [`RequestBuilder::bare`] and has a
//! [`RequestBuilder::deadline`].
//!
//! A body too large for memory is read with [`RequestBuilder::send_stream`]: the same request
//! rules, and the bytes handed over chunk by chunk, as the server sent them.
//!
//! Whether the server answers is a watchable value, [`Http::reachability`].
//!
//! A 401 to the session's access token is refreshed once through the session and the request is
//! retried once. The refresh call itself is [`Http::refresh_port`].
//!
//! A request the server refuses with "too many requests" waits and is sent again, three times at
//! most, by the one rule of the `throttle` module (#944). Sign-in, sign-up, the MFA routes, the
//! token refresh, a GraphQL mutation, [`RequestBuilder::once`] and [`RequestBuilder::send_stream`] are sent once. The
//! failure carries the wait the server asked for.
//!
//! A GraphQL operation is [`Http::graphql`]: the same request path, with typed variables and a
//! typed answer. [`Http::graphql_partial`] also accepts the data beside the errors of an answer.

mod client;
pub mod constants;
mod error;
mod graphql;
#[doc(hidden)]
pub mod reachability;
#[doc(hidden)]
pub mod refresh;
#[doc(hidden)]
pub mod request;
mod response;
#[doc(hidden)]
pub mod throttle;
#[doc(hidden)]
pub mod transport;
mod watch;

#[cfg(feature = "test-roots")]
mod test_roots;
#[cfg(feature = "test-support")]
mod test_support;

pub use client::{Config, Http};
pub use constants::endpoint;
pub use error::{BaseUrlAlreadySet, BuildError, HttpError};
pub use graphql::{Answer, Resolved};
pub use reachability::Reachability;
pub use request::{Accepts, Credentials, Downgrade, Reach, RequestBuilder, Target, Timeouts};
pub use response::{Download, Response};
pub use transport::{Reply, ReplyFuture, SentRequest, TransportFailure, WireResponse};
pub use watch::Watch;
