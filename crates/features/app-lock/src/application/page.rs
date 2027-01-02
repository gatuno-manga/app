//! The object of the app lock page.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use gatuno_preferences::{LockChoices, Watch as PreferenceWatch};
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::AbortHandle;

use crate::application::desk::Desk;
use crate::domain::{Change, ChangeError, Changes, PortFuture, State};

/// The desk and the state last joined.
#[derive(Debug)]
struct Shared {
    desk: Arc<Desk>,
    state: watch::Sender<State>,
    /// This page showed that a choice went back to its default. It goes on showing it, though no
    /// other page does any more.
    told_here: AtomicBool,
}

fn choices_of(desk: &Desk, told_here: &AtomicBool) -> LockChoices {
    if told_here.load(Ordering::SeqCst) {
        return LockChoices::Replaced;
    }
    desk.settings().lock_choices().get()
}

fn state_of(desk: &Desk, told_here: &AtomicBool) -> State {
    let device = desk.device();
    let values = desk.settings().lock().get();
    let choices = choices_of(desk, told_here);
    State::of(&values, device.screen_lock(), device.prompt()).telling(choices)
}

impl Shared {
    /// Joins the state again from what is true now. The join runs under the lock of the state, so
    /// an older one never replaces a newer one, and an equal one wakes no watcher.
    fn publish(&self) {
        self.state
            .send_if_modified(|current| replace(current, state_of(&self.desk, &self.told_here)));
    }
}

fn replace(current: &mut State, next: State) -> bool {
    let changed = *current != next;
    *current = next;
    changed
}

fn keep_told(shared: &Shared) {
    shared.told_here.store(true, Ordering::SeqCst);
    shared.desk.told_choices();
}

/// Runs until the source is gone or the page closes.
async fn follow(shared: Arc<Shared>, mut changes: Box<dyn Changes>) {
    while changes.next().await.is_some() {
        shared.publish();
    }
}

/// The changes of a value of `preferences`.
#[derive(Debug)]
struct ValueChanges<T>(PreferenceWatch<T>);

impl<T: Clone + Send + Sync + std::fmt::Debug> Changes for ValueChanges<T> {
    fn next(&mut self) -> PortFuture<'_, Option<()>> {
        Box::pin(moved(&mut self.0))
    }
}

async fn moved<T: Clone + Send + Sync>(watch: &mut PreferenceWatch<T>) -> Option<()> {
    watch.changed().await.map(drop)
}

/// One app lock page (`LOCK-R2`). Dropping it closes it. Every call returns at once and touches
/// memory only.
#[derive(Debug)]
pub struct Page {
    shared: Arc<Shared>,
    followers: Vec<AbortHandle>,
    /// The visit now; `None` once the page is closed. A proof holds a weak one of the visit it
    /// was asked for in.
    visit: Mutex<Option<Arc<()>>>,
}

impl Page {
    /// A page over `desk` that follows the values on `runtime`.
    #[must_use]
    pub fn open(desk: Arc<Desk>, runtime: &Handle) -> Self {
        // Made before the first read, so no change between the two is missed.
        let values: Box<dyn Changes> = Box::new(ValueChanges(desk.settings().watch_lock()));
        let choices = desk.settings().lock_choices().subscribe();
        let choices: Box<dyn Changes> = Box::new(ValueChanges(choices));
        let sources = desk.device().changes().into_iter().chain([values, choices]);
        let told_here = AtomicBool::new(false);
        let state = watch::Sender::new(state_of(&desk, &told_here));
        let shared = Arc::new(Shared {
            desk,
            state,
            told_here,
        });
        let start = |source| runtime.spawn(follow(Arc::clone(&shared), source));
        let followers = sources.map(|source| start(source).abort_handle()).collect();
        Self {
            shared,
            followers,
            visit: Mutex::new(Some(Arc::default())),
        }
    }

    /// The state now.
    #[must_use]
    pub fn state(&self) -> State {
        self.shared.publish();
        *self.shared.state.borrow()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<State> {
        self.shared.publish();
        self.shared.state.subscribe()
    }

    /// Asks for `change` at this call, and not when the answer is awaited, and answers how it
    /// ended. The state changes when the value is stored, never before.
    ///
    /// # Errors
    ///
    /// [`ChangeError`], from the future; the stored value stays.
    pub fn change(
        &self,
        change: Change,
    ) -> impl Future<Output = Result<(), ChangeError>> + Send + use<> {
        self.shared.desk.change(change, self.visit_now())
    }

    /// The page showed that a choice went back to its default: no later page says it again.
    /// This one goes on showing it. It does nothing when there is nothing to tell.
    pub fn told_choices(&self) {
        let shows = self.state().choices == LockChoices::Replaced;
        shows.then(|| keep_told(&self.shared));
    }

    /// The page shows no more, though its object stays: another page or tab is over it. A proof
    /// asked for before no longer counts.
    pub fn leave(&self) {
        let mut visit = self.lock_visit();
        *visit = visit.take().map(|_| Arc::default());
    }

    /// Closes the object: it follows nothing, a proof still open counts for nothing and a later
    /// change is ignored.
    pub fn close(&self) {
        self.lock_visit().take();
        self.followers.iter().for_each(AbortHandle::abort);
    }

    fn visit_now(&self) -> Weak<()> {
        self.lock_visit()
            .as_ref()
            .map(Arc::downgrade)
            .unwrap_or_default()
    }

    fn lock_visit(&self) -> MutexGuard<'_, Option<Arc<()>>> {
        self.visit.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Page {
    fn drop(&mut self) {
        self.close();
    }
}
