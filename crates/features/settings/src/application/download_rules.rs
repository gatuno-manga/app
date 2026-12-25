//! The object of the download rules page.

use std::sync::Arc;
use std::time::Duration;

use gatuno_preferences::{BookType, DownloadNetwork, Settings};
use tokio::sync::watch;
use tokio::task::{AbortHandle, spawn_blocking};

use crate::application::desk::{Desk, Failures};
use crate::domain::{RulesPhase, RulesState, ShownRules};

/// The wait before the settings file is read once more; it doubles up to [`LONGEST_WAIT`].
const FIRST_WAIT: Duration = Duration::from_millis(500);
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// One page of the download rules (`SET-C8`). Dropping it closes it: its watches end, and a choice
/// already made is still stored. Every call returns at once and touches memory only.
#[derive(Debug)]
pub struct DownloadRulesScreen {
    desk: Arc<Desk>,
    failures: Arc<Failures>,
    /// The task that has the file read again; only when it was not.
    reading: Option<AbortHandle>,
}

impl DownloadRulesScreen {
    /// A page over `desk`, with nothing told yet.
    #[must_use]
    pub fn open(desk: Arc<Desk>) -> Self {
        let loading = desk.shown().phase == RulesPhase::Loading;
        let reading = loading.then(|| desk.runtime().spawn(read_again(desk.settings())));
        Self {
            desk,
            failures: Arc::new(watch::Sender::new(0)),
            reading: reading.map(|task| task.abort_handle()),
        }
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> RulesState {
        self.watch().current()
    }

    /// A watch of the state: the current one, then each change.
    #[must_use]
    pub fn watch(&self) -> RulesWatch {
        RulesWatch {
            shown: self.desk.watch(),
            failures: self.failures.subscribe(),
        }
    }

    /// The rule command: books of `book_type` download over `network`. It shows at once, on every
    /// open page.
    pub fn choose(&self, book_type: BookType, network: DownloadNetwork) {
        self.desk.choose((book_type, network), &self.failures);
    }
}

impl Drop for DownloadRulesScreen {
    fn drop(&mut self) {
        self.reading.iter().for_each(AbortHandle::abort);
    }
}

/// The state of a page as one subscriber follows it.
#[derive(Debug)]
pub struct RulesWatch {
    shown: watch::Receiver<ShownRules>,
    failures: watch::Receiver<u32>,
}

impl RulesWatch {
    /// The state now.
    #[must_use]
    pub fn current(&self) -> RulesState {
        RulesState {
            shown: *self.shown.borrow(),
            failed_saves: *self.failures.borrow(),
        }
    }

    /// Waits for the next change and answers the state then; `None` when the page is closed.
    pub async fn changed(&mut self) -> Option<RulesState> {
        tokio::select! {
            changed = self.shown.changed() => changed.ok()?,
            changed = self.failures.changed() => changed.ok()?,
        }
        Some(self.current())
    }
}

/// Has the settings file read again until it can be. The desk shows what it holds.
async fn read_again(settings: Arc<Settings>) {
    let mut wait = FIRST_WAIT;
    while !is_read(&settings).await {
        tokio::time::sleep(wait).await;
        wait = wait.saturating_mul(2).min(LONGEST_WAIT);
    }
}

async fn is_read(settings: &Arc<Settings>) -> bool {
    let target = Arc::clone(settings);
    let read = spawn_blocking(move || target.read_again()).await;
    matches!(read, Ok(Ok(())))
}
