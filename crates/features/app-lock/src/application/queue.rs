//! The queue of what waits for the protected store: one job at a time, in the order of the calls,
//! off the main thread.

use std::fmt;
use std::future::Future;
use std::sync::Arc;

use gatuno_preferences::Settings;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, oneshot};
use tokio::task::{JoinError, spawn_blocking};

use crate::domain::ChangeError;

type Job = Box<dyn FnOnce(&Settings) + Send>;

/// The way into the queue. The task that empties it ends when this is dropped, after what was
/// queued.
pub(super) struct Queue {
    jobs: mpsc::UnboundedSender<Job>,
}

impl fmt::Debug for Queue {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Queue")
    }
}

impl Queue {
    pub(super) fn start(settings: Arc<Settings>, runtime: &Handle) -> Self {
        let (jobs, queued) = mpsc::unbounded_channel();
        runtime.spawn(run(settings, queued));
        Self { jobs }
    }

    /// Queues `job` at this call, and not when the answer is awaited, and answers what it gave.
    pub(super) fn run<T, J>(
        &self,
        job: J,
    ) -> impl Future<Output = Result<T, ChangeError>> + Send + use<T, J>
    where
        T: Send + 'static,
        J: FnOnce(&Settings) -> T + Send + 'static,
    {
        let (reply, answer) = oneshot::channel();
        // A caller that left does not want the answer; the job ran all the same.
        let told = move |settings: &Settings| drop(reply.send(job(settings)));
        // When the task is gone the reply is dropped with the job, and the answer says so.
        self.jobs.send(Box::new(told)).ok();
        ended(answer)
    }
}

async fn ended<T>(answer: oneshot::Receiver<T>) -> Result<T, ChangeError> {
    answer.await.map_err(|_| ChangeError::Stopped)
}

async fn run(settings: Arc<Settings>, mut queued: mpsc::UnboundedReceiver<Job>) {
    while let Some(job) = queued.recv().await {
        let target = Arc::clone(&settings);
        // A read and a write wait for the keystore and the disk.
        let done = spawn_blocking(move || job(&target)).await;
        done.unwrap_or_else(|error| note(&error));
    }
}

fn note(error: &JoinError) {
    tracing::error!(%error, "a job of the app lock ended abnormally");
}
