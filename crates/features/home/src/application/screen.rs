//! The object of the home screen (decision 10): built with no input, a state a subscriber sees
//! at once, commands, and the tasks that keep the sections true.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_content::SensitiveContent;
use gatuno_core::Ask;
use gatuno_progress::UserKey;
use tokio::runtime::Handle;
use tokio::sync::{Notify, mpsc, watch};
use tokio::task::JoinHandle;

use crate::application::board::Board;
use crate::application::feed::{Feed, Trigger, keep};
use crate::application::groups::{Continuing, Lists, Shared};
use crate::application::readings;
use crate::application::recency::{self, Recency};
use crate::domain::{
    Accounts, Library, Positions, Reach, Recents, Section, ServerReach, State, Watcher,
};

/// What the screen reads through.
#[derive(Debug, Clone)]
pub struct Ports {
    /// The book lists, the books by id and the sensitive-content setting.
    pub library: Arc<dyn Library>,
    /// The recent progress.
    pub recents: Arc<dyn Recents>,
    /// How far the user is in the books of the cards.
    pub positions: Arc<dyn Positions>,
    /// Who is signed in.
    pub accounts: Arc<dyn Accounts>,
    /// Whether the server answers.
    pub server: Arc<dyn ServerReach>,
}

/// One home screen. Dropping it closes it.
#[derive(Debug)]
pub struct Screen {
    state: Shared,
    feeds: Feeds,
    tasks: Mutex<Vec<JoinHandle<()>>>,
}

/// The two groups, told to load.
#[derive(Debug, Clone)]
struct Feeds {
    lists: Feed,
    continuing: Feed,
}

impl Feeds {
    fn channels() -> (Self, Inboxes) {
        let (lists, lists_inbox) = Feed::channel();
        let (continuing, continuing_inbox) = Feed::channel();
        let feeds = Self { lists, continuing };
        let inboxes = Inboxes {
            lists: lists_inbox,
            continuing: continuing_inbox,
        };
        (feeds, inboxes)
    }

    fn send(&self, trigger: Trigger) {
        self.lists.send(trigger);
        self.continuing.send(trigger);
    }
}

/// What the two group tasks take their triggers from.
struct Inboxes {
    lists: mpsc::UnboundedReceiver<Trigger>,
    continuing: mpsc::UnboundedReceiver<Trigger>,
}

impl Screen {
    /// A screen that loads at once on `runtime`. It returns with the first load not ended,
    /// before any I/O.
    #[must_use]
    pub fn open(ports: &Ports, runtime: &Handle) -> Self {
        let first = continue_first(&ports.accounts.current());
        let state: Shared = Arc::new(Board::new(State::first(first)));
        let (feeds, inboxes) = Feeds::channels();
        let tasks = Parts::of(ports, &state, &feeds).spawn(runtime, inboxes);
        feeds.send(Trigger::Refresh(Ask::Saved));
        Self {
            state,
            feeds,
            tasks: Mutex::new(tasks),
        }
    }

    /// The state now. Right after the user changes it can still hold the books of the previous
    /// user until the watch task has seen the change, a moment later; the stream carries the
    /// reset.
    #[must_use]
    pub fn state(&self) -> State {
        self.state.state()
    }

    /// A receiver of the state: the current value, then each change.
    #[must_use]
    pub fn watch(&self) -> watch::Receiver<State> {
        self.state.watch()
    }

    /// The reload command: loads every section again, silently, unless a load in flight already
    /// read the server. It asks the server also while that is known to be away. After the close it
    /// does nothing.
    pub fn reload(&self) {
        self.feeds.send(Trigger::Refresh(Ask::Server));
    }

    /// The Retry command (`HOME-G3`, `HOME-O2`): loads again the sections whose last load
    /// failed, or that have nothing because the server did not answer. They say
    /// [`Retry::Running`](crate::domain::Retry::Running) while the load runs. It asks the server
    /// also while that is known to be away; while it does not answer nothing else changes.
    /// After the close it does nothing.
    pub fn retry(&self) {
        let (lists, continuing) = failed_groups(&self.state.state());
        let wanted = [
            lists.then_some(&self.feeds.lists),
            continuing.then_some(&self.feeds.continuing),
        ];
        wanted
            .into_iter()
            .flatten()
            .for_each(|feed| feed.send(Trigger::Refresh(Ask::Server)));
    }

    /// Closes the object: ends the loads and the watches of `session`, `http`, `content` and
    /// `progress`, and makes every later command do nothing. The state stays at what it was.
    pub fn close(&self) {
        self.state.close();
        let tasks = std::mem::take(&mut *locked(&self.tasks));
        tasks.iter().for_each(JoinHandle::abort);
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.close();
    }
}

/// Continue reading before its first load: loading for a signed-in user. A guest has it only
/// with reading on this device (`HOME-C8`), which shows when the load finds it, so that a new
/// guest sees no skeleton of a row that never comes.
const fn continue_first(user: &UserKey) -> Section {
    if user.is_guest() {
        Section::hidden(None)
    } else {
        Section::loading(None)
    }
}

/// Whether the last load of the lists and of continue reading failed.
fn failed_groups(state: &State) -> (bool, bool) {
    let failed = |section: &Section| section.error.is_some();
    (
        failed(&state.latest_updates) || failed(&state.recently_added),
        failed(&state.continue_reading),
    )
}

/// What the screen starts: the two groups and the watch task, with what each is made of.
struct Parts {
    lists: Lists,
    continuing: Continuing,
    watches: Watches,
    hooks: Hooks,
    readings: readings::Follower,
    recency: Recency,
}

impl Parts {
    fn of(ports: &Ports, state: &Shared, feeds: &Feeds) -> Self {
        let rules = Arc::new(AtomicU64::new(0));
        let listed = Arc::new(Notify::new());
        let recent = recency::Read::default();
        Self {
            readings: readings::Follower::new(ports, state, &listed),
            recency: Recency::new(ports, (&feeds.continuing, &recent)),
            lists: Lists {
                ports: ports.clone(),
                state: Arc::clone(state),
                rules: Arc::clone(&rules),
                listed: Arc::clone(&listed),
            },
            continuing: Continuing {
                ports: ports.clone(),
                state: Arc::clone(state),
                listed,
                recent,
            },
            watches: Watches::of(ports),
            hooks: Hooks {
                state: Arc::clone(state),
                rules,
                feeds: feeds.clone(),
            },
        }
    }

    /// Starts the two group tasks, the watch task and the tasks of the readings and of the
    /// recent books.
    fn spawn(self, runtime: &Handle, inboxes: Inboxes) -> Vec<JoinHandle<()>> {
        vec![
            runtime.spawn(keep(self.lists, inboxes.lists)),
            runtime.spawn(keep(self.continuing, inboxes.continuing)),
            runtime.spawn(watch_all(self.watches, self.hooks)),
            runtime.spawn(self.readings.follow()),
            runtime.spawn(self.recency.follow()),
        ]
    }
}

/// What the watch task watches. Made before any I/O, so a change that comes while the first
/// load runs is not missed.
struct Watches {
    reach: Watcher<Reach>,
    accounts: Watcher<UserKey>,
    sensitive: Watcher<SensitiveContent>,
}

impl Watches {
    fn of(ports: &Ports) -> Self {
        Self {
            reach: ports.server.watch(),
            accounts: ports.accounts.watch(),
            sensitive: ports.library.watch_sensitive(),
        }
    }
}

/// What a change of one of the watches does.
struct Hooks {
    state: Shared,
    rules: Arc<AtomicU64>,
    feeds: Feeds,
}

impl Hooks {
    /// `HOME-C12`, `HOME-O4`: the server answers again. When it is found away, the books that
    /// stayed for want of an answer are the offline ones, which the banner tells.
    fn reached(&self, reach: Reach) {
        turned(reach, self);
    }

    /// `HOME-C8`: another user, or a guest. What continue reading held belongs to the one before,
    /// and so do the lists: `content` asks the server for the books the weight of the user
    /// allows, so they go back to loading too, as for a change of the rule.
    fn signed(&self, user: &UserKey) {
        let first = continue_first(user);
        self.rules.fetch_add(1, Ordering::AcqRel);
        self.state.put(|state| restart_for(state, first));
        self.feeds.send(Trigger::Restart);
    }

    /// The sensitive-content setting changed: the three lists were chosen by the old value, so
    /// they go back to loading and are read again.
    fn rules_changed(&self) {
        self.rules.fetch_add(1, Ordering::AcqRel);
        self.state.put(State::restart_lists);
        self.feeds.lists.send(Trigger::Restart);
    }
}

fn turned(reach: Reach, hooks: &Hooks) {
    if reach == Reach::Reachable {
        hooks.feeds.send(Trigger::Refresh(Ask::Saved));
    } else {
        hooks.state.change(State::go_offline);
    }
}

fn restart_for(state: &mut State, continue_reading: Section) {
    // What the cards said was the one before's.
    state.readings.clear();
    state.restart_lists();
    state.put_continue(continue_reading);
}

/// Tells the groups what the watches see, until the task is aborted.
async fn watch_all(mut watches: Watches, hooks: Hooks) {
    loop {
        tokio::select! {
            reach = never_ends(&mut watches.reach) => hooks.reached(reach),
            user = never_ends(&mut watches.accounts) => hooks.signed(&user),
            _ = never_ends(&mut watches.sensitive) => hooks.rules_changed(),
        }
    }
}

/// The next value of a watcher; when its source is gone it waits for ever, so the task is ended
/// by the screen and does not spin.
pub(super) async fn never_ends<T: Send>(watcher: &mut Watcher<T>) -> T {
    match watcher.changed().await {
        Some(value) => value,
        None => std::future::pending().await,
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
