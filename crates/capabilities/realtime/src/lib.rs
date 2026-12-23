//! The realtime capability crate: the MQTT client of the app.
//!
//! One connect attempt per [`Realtime::connect`] call, to the broker the api advertises (a
//! port and a TLS flag, or "no broker"), always on the host of the server address, with a
//! typed [`ConnectOutcome`]. The client never connects on its own and never retries; the
//! watchable status, the connect timeout and the reconnect are #597.
//!
//! The connect authenticates with the session's access token as the password and the user id
//! as the username. The token is read from the session for every attempt, goes only to the
//! broker on the server's host, and is never logged. An `https` server whose broker is
//! advertised without TLS is refused before anything is sent.
//!
//! TLS trust is rustls-platform-verifier and nothing else: no public item takes a root
//! certificate or a certificate verifier. The `test-roots` cargo feature, which no manifest
//! enables, compiles the one exception for TLS tests, `Realtime::build_with_roots`.
//!
//! A connection captures the session's (generation, user id) when it starts. When the session
//! ends or changes user, an attempt that is running is dropped where it stands, a connection
//! that is up is closed at once, and no message is delivered any more. A disconnect drops a
//! running attempt in the same way.
//!
//! [`Realtime::subscribe`] gives the messages of one topic as a [`Subscription`], decoded by
//! the function of the caller. Nothing is published: v0.4.1 only subscribes.
//!
//! The network connect sits behind one internal function. With the `test-support` feature,
//! `Realtime::with_connector` replaces it with a scripted one; the types of that seam are
//! public only with the feature.

mod client;
mod connector;
mod endpoint;
mod link;
mod network;
mod outcome;
mod subscription;
mod tls;

#[cfg(feature = "test-roots")]
mod test_roots;
#[cfg(feature = "test-support")]
mod test_support;

pub use client::{Config, Realtime};
#[cfg(feature = "test-support")]
pub use link::{ConnectFailure, ConnectFuture, ConnectReply, ConnectRequest, Link};
pub use network::KEEP_ALIVE;
pub use outcome::{Broker, BuildError, ConnectOutcome, Security, ServerAlreadySet, SubscribeError};
pub use subscription::Subscription;
#[cfg(feature = "test-support")]
pub use test_support::{LinkState, Remote};
