//! The queue of writes: one at a time, in the order of the calls, off the main thread.

use std::future::Future;
use std::sync::Arc;

use gatuno_preferences::{PreferencesError, Settings as Preferences};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinError;

use crate::domain::{Change, WriteError};

type Written = Result<(), WriteError>;

/// A queued change and where its result goes.
#[derive(Debug)]
struct Queued {
    change: Change,
    reply: oneshot::Sender<Written>,
}

/// The way into the queue. The task that empties it ends when the last clone is dropped, after
/// what was queued.
#[derive(Debug, Clone)]
pub struct Writer {
    queue: mpsc::UnboundedSender<Queued>,
}

impl Writer {
    /// Starts the task that writes to `preferences` on `runtime`.
    #[must_use]
    pub fn start(preferences: Arc<Preferences>, runtime: &Handle) -> Self {
        let (queue, queued) = mpsc::unbounded_channel();
        runtime.spawn(run(preferences, queued));
        Self { queue }
    }

    /// Queues `change` now and answers how its write ended.
    pub(super) fn write(&self, change: Change) -> impl Future<Output = Written> + Send + use<> {
        let (reply, answer) = oneshot::channel();
        // When the task is gone the reply is dropped with the change, and the answer says so.
        self.queue.send(Queued { change, reply }).ok();
        ended(answer)
    }
}

async fn ended(answer: oneshot::Receiver<Written>) -> Written {
    answer.await.unwrap_or(Err(WriteError::Stopped))
}

async fn run(preferences: Arc<Preferences>, mut queued: mpsc::UnboundedReceiver<Queued>) {
    while let Some(Queued { change, reply }) = queued.recv().await {
        let target = Arc::clone(&preferences);
        // A write waits for the disk.
        let done = tokio::task::spawn_blocking(move || apply(change, &target)).await;
        // A caller that left does not want the answer; the write happened all the same.
        reply.send(outcome(done)).ok();
    }
}

fn outcome(done: Result<Result<(), PreferencesError>, JoinError>) -> Written {
    done.map_err(|error| panicked(&error))?
        .map_err(WriteError::from)
}

fn panicked(error: &JoinError) -> WriteError {
    tracing::error!(%error, "the write of a setting ended abnormally");
    WriteError::Stopped
}

fn apply(change: Change, preferences: &Preferences) -> Result<(), PreferencesError> {
    match change {
        Change::Theme(theme) => preferences.set_theme(theme),
        Change::SensitiveContent(choice) => preferences.set_sensitive_content(choice),
        Change::ReaderTheme(theme) => preferences.set_reader_theme(theme),
        Change::FontFamily(family) => preferences.set_font_family(family),
        Change::TextAlignment(alignment) => preferences.set_text_alignment(alignment),
        Change::Italics(italics) => preferences.set_italics(italics),
        Change::ReadingRuler(ruler) => preferences.set_reading_ruler(ruler),
        Change::DyslexiaPreset(preset) => preferences.set_dyslexia_preset(preset),
        Change::Step(number, direction) => preferences.step_reader(number, direction),
    }
}
