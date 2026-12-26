//! What this test binary logs.

#![expect(
    clippy::missing_panics_doc,
    clippy::must_use_candidate,
    reason = "a fixture of a test: a failure fails the test"
)]

use std::fmt::Debug;
use std::sync::{Mutex, OnceLock};

use tracing::field::{Field, Visit};
use tracing::{Event, Subscriber};
use tracing_subscriber::layer::{Context, SubscriberExt as _};
use tracing_subscriber::{Layer, Registry};

/// The message of each event, in order.
type Lines = Mutex<Vec<String>>;

struct Messages(&'static Lines);

impl Visit for &Messages {
    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        let message = (field.name() == "message").then(|| format!("{value:?}"));
        self.0.lock().expect("lines").extend(message);
    }
}

impl<S: Subscriber> Layer<S> for Messages {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        event.record(&mut &*self);
    }
}

fn install() -> &'static Lines {
    let lines: &'static Lines = Box::leak(Box::default());
    let subscriber = Registry::default().with(Messages(lines));
    tracing::subscriber::set_global_default(subscriber).expect("one subscriber");
    lines
}

fn lines() -> &'static Lines {
    static LINES: OnceLock<&'static Lines> = OnceLock::new();
    LINES.get_or_init(install)
}

/// Starts to keep what is logged.
pub fn listen() {
    lines();
}

/// Whether `message` was logged since the first [`listen`].
pub fn logged(message: &str) -> bool {
    let seen = lines().lock().expect("lines").clone();
    seen.iter().any(|line| line == message)
}
