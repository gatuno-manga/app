//! The tracing layer: formats an event, redacts it once and hands the same line to every sink.

use std::fmt::{self, Write};

use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

use crate::LineSink;
use crate::redact::{MARKER, is_secret_field, scrub};

/// Collects the fields of an event into `message key=value ...`, with secret fields replaced
/// and every other value scrubbed on its own: the names of the fields and the target are fixed
/// texts, and a header in the message does not take the fields after it away.
#[derive(Debug, Default)]
struct Fields {
    /// The `message` field.
    message: String,
    /// The other fields, each led by a space.
    rest: String,
}

impl Visit for Fields {
    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        push_field(self, field.name(), value);
    }
}

/// Adds one field: the message apart, a secret field with its value replaced.
fn push_field(fields: &mut Fields, name: &str, value: &dyn fmt::Debug) {
    if name == "message" {
        fields.message = scrub(&format!("{value:?}"));
        return;
    }
    if is_secret_field(name) {
        write!(fields.rest, " {name}={MARKER}").ok();
        return;
    }
    let text = scrub(&format!("{value:?}"));
    write!(fields.rest, " {name}={text}").ok();
}

/// The layer that owns formatting and redaction, and the sinks that receive the result.
pub struct Pipeline {
    /// Every sink gets the same scrubbed line.
    sinks: Vec<Box<dyn LineSink>>,
}

impl fmt::Debug for Pipeline {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Pipeline")
            .field("sinks", &self.sinks.len())
            .finish()
    }
}

impl Pipeline {
    /// A pipeline over the sinks.
    #[must_use]
    pub fn new(sinks: Vec<Box<dyn LineSink>>) -> Self {
        Self { sinks }
    }

    /// The formatted, scrubbed line of an event.
    fn line(event: &Event<'_>) -> String {
        let mut fields = Fields::default();
        event.record(&mut fields);
        format!(
            "{}: {}{}",
            event.metadata().target(),
            fields.message,
            fields.rest
        )
    }
}

impl<S: Subscriber> Layer<S> for Pipeline {
    fn on_event(&self, event: &Event<'_>, _context: Context<'_, S>) {
        let level: Level = *event.metadata().level();
        let line = Self::line(event);
        self.sinks.iter().for_each(|sink| sink.write(level, &line));
    }
}
