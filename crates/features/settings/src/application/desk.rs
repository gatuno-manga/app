//! The download rules every open page shares: the choices not stored yet and the task that
//! stores them.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use gatuno_preferences::{BookType, DownloadNetwork, DownloadRules, FileState, Settings, Watch};
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};
use tokio::task::spawn_blocking;

use crate::domain::{RulesPhase, ShownRules};

/// The count of failed saves of a page. A page that closed is told nothing.
pub(super) type Failures = watch::Sender<u32>;

/// One choice of a page.
#[derive(Debug, Clone)]
struct Choice {
    /// Its number: a later choice has a higher one.
    number: u64,
    book_type: BookType,
    network: DownloadNetwork,
    page: Weak<Failures>,
}

/// The last choice of each book type that is not stored yet.
#[derive(Debug, Default)]
struct Pending {
    last: u64,
    choices: Vec<Choice>,
}

impl Pending {
    /// Adds a choice, in place of the one of the same type.
    fn add(
        &mut self,
        (book_type, network): (BookType, DownloadNetwork),
        page: &Arc<Failures>,
    ) -> Choice {
        self.last = self.last.wrapping_add(1);
        self.choices.retain(|each| each.book_type != book_type);
        let choice = Choice {
            number: self.last,
            book_type,
            network,
            page: Arc::downgrade(page),
        };
        self.choices.push(choice.clone());
        choice
    }

    /// Removes the choice `number`; `None` when a later one of its type took its place.
    fn remove(&mut self, number: u64) -> Option<Choice> {
        let mut choices = self.choices.iter();
        let position = choices.position(|each| each.number == number)?;
        Some(self.choices.swap_remove(position))
    }

    /// Whether the choice `number` still waits; a later one of its type takes its place.
    fn holds(&self, number: u64) -> bool {
        self.choices.iter().any(|each| each.number == number)
    }

    fn over(&self, saved: DownloadRules) -> DownloadRules {
        let chosen = |rules: DownloadRules, each: &Choice| rules.with(each.book_type, each.network);
        self.choices.iter().fold(saved, chosen)
    }
}

/// Shared by the pages and the task. The lock of `pending` is held for memory work only.
#[derive(Debug)]
struct Shared {
    settings: Arc<Settings>,
    pending: Mutex<Pending>,
    shown: watch::Sender<ShownRules>,
}

impl Shared {
    fn pending(&self) -> MutexGuard<'_, Pending> {
        self.pending.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn show(&self) {
        self.publish(&self.pending());
    }

    /// Shows what is true now. It asks for the lock of `pending`, so an older state never replaces
    /// a newer one.
    fn publish(&self, pending: &Pending) {
        let next = shown(&self.settings, pending);
        self.shown.send_if_modified(|now| replace(now, next));
    }

    /// Ends a write: what it stored shows as saved, and what it did not shows no more, unless a
    /// later choice took its place.
    fn settle(&self, number: u64, end: End) {
        let mut pending = self.pending();
        let ended = pending.remove(number);
        self.publish(&pending);
        drop(pending);
        let untold = ended.filter(|_| end == End::Failed);
        let page = untold.and_then(|choice| choice.page.upgrade());
        count(page.as_deref());
    }
}

/// Counts one more failed save of a page that is still open.
fn count(page: Option<&Failures>) {
    if let Some(failures) = page {
        failures.send_modify(|count| *count = count.saturating_add(1));
    }
}

/// Sets `now` and says whether that changed it, so an equal state wakes no watcher.
fn replace(now: &mut ShownRules, next: ShownRules) -> bool {
    let changed = *now != next;
    *now = next;
    changed
}

/// How a write ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Stored,
    Failed,
}

fn shown(settings: &Settings, pending: &Pending) -> ShownRules {
    // Read before the rules: when it says that the file was read, the rules are those of the file.
    let phase = match settings.file_state().get() {
        FileState::Read => RulesPhase::Ready,
        FileState::Unread => RulesPhase::Loading,
    };
    ShownRules {
        phase,
        rules: pending.over(settings.downloads().get()),
    }
}

/// Whether a choice changes what is shown.
fn takes(now: ShownRules, (book_type, network): (BookType, DownloadNetwork)) -> bool {
    now.phase == RulesPhase::Ready && now.rules.get(book_type) != network
}

/// The download rules as the pages show and change them. One for all the pages, so they agree and
/// the choices are stored in the order they were made, whatever page made them.
#[derive(Debug)]
pub struct Desk {
    shared: Arc<Shared>,
    writes: mpsc::UnboundedSender<Choice>,
    runtime: Handle,
}

impl Desk {
    /// The desk over the settings, whose writes run on `runtime` until it is dropped.
    #[must_use]
    pub fn open(settings: Arc<Settings>, runtime: Handle) -> Self {
        // Made before the rules are read, and not in the task, which can start later: a change in
        // between would never show.
        let follows = Follows {
            rules: settings.downloads().subscribe(),
            file: settings.file_state().subscribe(),
        };
        let pending = Pending::default();
        let first = shown(&settings, &pending);
        let shared = Arc::new(Shared {
            settings,
            pending: Mutex::new(pending),
            shown: watch::Sender::new(first),
        });
        let (writes, queued) = mpsc::unbounded_channel();
        runtime.spawn(keep(Arc::clone(&shared), queued, follows));
        Self {
            shared,
            writes,
            runtime,
        }
    }

    pub(super) const fn runtime(&self) -> &Handle {
        &self.runtime
    }

    pub(super) fn settings(&self) -> Arc<Settings> {
        Arc::clone(&self.shared.settings)
    }

    pub(super) fn shown(&self) -> ShownRules {
        self.shared.show();
        *self.shared.shown.borrow()
    }

    pub(super) fn watch(&self) -> watch::Receiver<ShownRules> {
        self.shared.show();
        self.shared.shown.subscribe()
    }

    /// Shows the choice of `page` now and stores it after the earlier ones. The rule already shown
    /// and a choice made while the saved rules are not known change nothing.
    pub(super) fn choose(&self, rule: (BookType, DownloadNetwork), page: &Arc<Failures>) {
        let mut pending = self.shared.pending();
        let now = shown(&self.shared.settings, &pending);
        let taken = takes(now, rule).then(|| pending.add(rule, page));
        self.shared.publish(&pending);
        // Queued under the lock, so the order of the writes is the one of the choices. The task ends
        // after this object or with the runtime.
        drop(taken.map(|choice| self.writes.send(choice)));
        drop(pending);
    }
}

/// What else changes the rules.
#[derive(Debug)]
struct Follows {
    rules: Watch<DownloadRules>,
    file: Watch<FileState>,
}

/// Stores the choices one at a time and follows what else changes the rules. It ends when the desk
/// is dropped, after the choices already made.
async fn keep(
    shared: Arc<Shared>,
    mut writes: mpsc::UnboundedReceiver<Choice>,
    mut follows: Follows,
) {
    loop {
        tokio::select! {
            biased;
            next = writes.recv() => match next {
                Some(choice) => store(&shared, choice).await,
                None => return,
            },
            _ = follows.rules.changed() => shared.show(),
            _ = follows.file.changed() => shared.show(),
        }
    }
}

/// Stores one choice, on a blocking thread since a write waits for the disk. A choice replaced
/// before its write began is never stored: `downloads` would act on it, and mobile data chosen for
/// a moment would let a held file start.
async fn store(shared: &Shared, choice: Choice) {
    if !shared.pending().holds(choice.number) {
        return;
    }
    let settings = Arc::clone(&shared.settings);
    let (book_type, network) = (choice.book_type, choice.network);
    let done = spawn_blocking(move || settings.set_download_rule(book_type, network)).await;
    let end = match done {
        Ok(Ok(())) => End::Stored,
        _ => End::Failed,
    };
    shared.settle(choice.number, end);
}
