//! The seam of the network connect: what one connect is made with, how it can fail, and the
//! connection it gives. The client makes every rule before it (which host, which port, TLS or
//! not, which credentials) and after it (the generation rule, the routing of messages); the
//! one function behind this seam only opens the connection.
#![expect(
    clippy::redundant_pub_crate,
    reason = "unreachable_pub forbids `pub` here, and these items are not exported"
)]

#[cfg(feature = "test-support")]
use std::future::Future;
#[cfg(feature = "test-support")]
use std::pin::Pin;

use gatuno_session::Token;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::oneshot;

use crate::outcome::Security;

/// The types of the seam, declared once. They are part of the public API only with the
/// `test-support` feature, where a scripted connect function takes and answers with them;
/// without it nothing outside the crate can name them.
macro_rules! seam {
    ($public:vis) => {
        /// One connect as it goes on the wire, after the rules of the client. Its debug print
        /// shows the password as redacted.
        #[derive(Debug, Clone)]
        $public struct ConnectRequest {
            /// The host of the server address; an IPv6 host is in brackets.
            $public host: String,
            /// The advertised port.
            $public port: u16,
            /// TLS or plain TCP, as advertised.
            $public security: Security,
            /// The MQTT client id.
            $public client_id: String,
            /// The MQTT username.
            $public username: String,
            /// The MQTT password: the session's access token.
            $public password: Token,
        }

        /// How a connect failed before the broker accepted it.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        $public enum ConnectFailure {
            /// The host refused the connection on the port.
            ConnectionRefused,
            /// The TLS handshake failed.
            Tls,
            /// The broker refused the connect: bad credentials or not authorised.
            Rejected,
            /// Anything else.
            Network,
        }

        /// What a connect answers with.
        $public type ConnectReply = Result<Link, ConnectFailure>;
        /// The future a connect function returns.
        #[cfg(feature = "test-support")]
        $public type ConnectFuture = Pin<Box<dyn Future<Output = ConnectReply> + Send>>;

        /// An accepted connection, as the client holds it. Dropping it hangs up.
        #[derive(Debug)]
        $public struct Link {
            pub(super) commands: UnboundedSender<Command>,
            pub(super) events: UnboundedReceiver<Event>,
        }
    };
}

#[cfg(feature = "test-support")]
seam!(pub);
#[cfg(not(feature = "test-support"))]
seam!(pub(super));

/// What the broker said about a subscription.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Grant {
    Granted,
    Refused,
}

/// What the client asks of a connection. Closing the channel hangs up.
#[derive(Debug)]
pub(super) enum Command {
    Subscribe {
        topic: String,
        answer: oneshot::Sender<Grant>,
    },
}

/// What a connection tells the client. Closing the channel means the connection is gone.
#[derive(Debug)]
pub(super) enum Event {
    Message { topic: String, payload: Vec<u8> },
}

/// The other end of a [`Link`]: the task that drives the socket, or a test.
#[derive(Debug)]
pub(super) struct Far {
    pub(super) commands: UnboundedReceiver<Command>,
    pub(super) events: UnboundedSender<Event>,
}

impl Link {
    /// A link and its other end.
    pub(super) fn pair() -> (Self, Far) {
        let (commands, asked) = unbounded_channel();
        let (told, events) = unbounded_channel();
        let far = Far {
            commands: asked,
            events: told,
        };
        (Self { commands, events }, far)
    }
}
