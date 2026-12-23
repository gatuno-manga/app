//! The closed sets a caller sees: what the api advertises about the broker, how one connect
//! attempt ended, and why a subscription was not made. No value carries a message string.

/// What the api advertises about the broker. The host is never part of it: the broker is
/// always on the host of the server address (#331 decision 54).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Broker {
    /// The api left the fields out: the server runs no broker.
    None,
    /// The broker listens on this port of the server's host.
    Advertised {
        /// The advertised port.
        port: u16,
        /// The advertised TLS flag.
        security: Security,
    },
}

/// The advertised TLS flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Security {
    /// Plain TCP. Refused for an `https` server.
    Plain,
    /// TLS, verified by the platform verifier.
    Tls,
}

/// How one connect call ended.
///
/// The first seven are the set of #378, and `TimedOut` is added by #597. The last two say that
/// no connection was kept because none was wanted any more; they map to the "idle" status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConnectOutcome {
    /// The broker accepted the connect, or a connection for this session is already up.
    Connected,
    /// The server is `https` and the broker is advertised without TLS. No attempt was made.
    InsecureBrokerRefused,
    /// The api advertises no broker. No attempt was made.
    NoBroker,
    /// The TLS handshake failed: the verifier refused the certificate or the host name, or
    /// what the other end answered is not TLS.
    TlsFailed,
    /// The host refused the connection on the port.
    ConnectionRefused,
    /// The broker refused the connect: bad credentials or not authorised.
    Rejected,
    /// Any other failure: the host was not found or not reached, the connection broke, or the
    /// broker answered something else than an accepted connect.
    NetworkError,
    /// The broker did not answer within [`crate::CONNECT_TIMEOUT`]. The attempt was ended.
    TimedOut,
    /// There is nobody to connect for: no server is set, nobody is signed in on it, or the
    /// session ended or changed user while the attempt ran. No credentials were sent in the
    /// first two cases; in the last the attempt was dropped where it stood, whatever it had
    /// come to, and nothing was refreshed.
    NoSession,
    /// [`crate::Realtime::disconnect`] was called while the attempt ran. The attempt was
    /// dropped where it stood, whatever it had come to, and nothing was refreshed.
    Disconnected,
}

/// Why [`crate::Realtime::subscribe`] gave no subscription.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SubscribeError {
    /// No connection of the current session is up.
    #[error("not connected")]
    NotConnected,
    /// The topic is empty, or holds a wildcard (`+`, `#`) or a NUL.
    #[error("invalid topic")]
    InvalidTopic,
    /// The broker refused the subscription.
    #[error("the broker refused the subscription")]
    Refused,
    /// The connection ended before the broker answered.
    #[error("the connection was lost")]
    ConnectionLost,
}

/// The MQTT client could not be built: the TLS client could not be set up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the MQTT client could not be built")]
pub struct BuildError;

/// [`crate::Realtime::set_server`] was called when a server is already set. Nothing changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the server is already set")]
pub struct ServerAlreadySet;
