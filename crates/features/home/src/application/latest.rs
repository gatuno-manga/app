//! The object of the reading history (#132): built with no input, a state a subscriber sees at
//! once, and the commands older, retry and shown. One task reads the history, asks the server for
//! what is missing of it and follows the user, the saves and the server.
//!
//! While the screen is not shown nothing is read, so a save of the reader over it costs no read
//! of the history; it is read again when the screen is shown.

use std::future::Future;
use std::ops::ControlFlow;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use gatuno_progress::UserKey;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;

use crate::application::desk::{Answered, Desk, catch_up, fill};
use crate::application::screen::never_ends;
use crate::domain::{Accounts, Covers, History, Latest, Reach, ServerReach, Viewer, Watcher};

/// What the history reads through.
#[derive(Debug, Clone)]
pub struct LatestPorts {
    /// The entries.
    pub history: Arc<dyn History>,
    /// The titles, covers and chapter numbers.
    pub covers: Arc<dyn Covers>,
    /// Who is signed in.
    pub accounts: Arc<dyn Accounts>,
    /// Whether the server answers.
    pub server: Arc<dyn ServerReach>,
}

/// A command of the screen.
#[derive(Debug, Clone, Copy)]
pub(super) enum Command {
    Older,
    Retry,
    Shown,
    Hidden,
}

/// The state with the user it is of, and whether it may still change.
#[derive(Debug)]
pub(super) struct Board {
    state: watch::Sender<(UserKey, Latest)>,
    /// Read and set with the state locked only.
    closed: AtomicBool,
    accounts: Arc<dyn Accounts>,
}

impl Board {
    /// Puts the state of `user`, unless that is not the user any more or the screen is closed.
    pub(super) fn publish(&self, user: &UserKey, latest: Latest) {
        self.state
            .send_if_modified(|kept| self.replace(kept, (user, latest)));
    }

    /// Answers whether the state changed.
    fn replace(&self, kept: &mut (UserKey, Latest), (user, latest): (&UserKey, Latest)) -> bool {
        let open = !self.closed.load(Ordering::Relaxed);
        let wanted = open && self.accounts.current() == *user;
        let differs = wanted && (kept.0 != *user || kept.1 != latest);
        differs.then(|| *kept = (user.clone(), latest));
        differs
    }

    /// Keeps the state as it is from here on. `false`: there is nothing new to tell.
    fn shut(&self) -> bool {
        self.closed.store(true, Ordering::Relaxed);
        false
    }

    /// The state, unless it is of another user than the one now: then the first state of that one.
    fn current(&self) -> Latest {
        let now = self.accounts.current();
        let kept = self.state.borrow();
        let own = (kept.0 == now).then(|| kept.1.clone());
        drop(kept);
        own.unwrap_or_else(|| Latest::loading(Viewer::of(&now)))
    }
}

/// One history screen. Dropping it closes it.
#[derive(Debug)]
pub struct LatestScreen {
    board: Arc<Board>,
    commands: mpsc::UnboundedSender<Command>,
    task: Mutex<Option<JoinHandle<()>>>,
}

/// A receiver of the states of a [`LatestScreen`].
#[derive(Debug)]
pub struct LatestWatch {
    board: Arc<Board>,
    changes: watch::Receiver<(UserKey, Latest)>,
}

impl LatestWatch {
    /// The state now.
    #[must_use]
    pub fn current(&self) -> Latest {
        self.board.current()
    }

    /// Waits for the next change and gives the state then; `None` when the screen is gone.
    pub async fn changed(&mut self) -> Option<Latest> {
        self.changes.changed().await.ok()?;
        Some(self.board.current())
    }
}

impl LatestScreen {
    /// A screen that reads at once on `runtime`. It returns before any I/O.
    #[must_use]
    pub fn open(ports: &LatestPorts, runtime: &Handle) -> Self {
        let user = ports.accounts.current();
        let first = Latest::loading(Viewer::of(&user));
        let board = Arc::new(Board {
            state: watch::Sender::new((user.clone(), first)),
            closed: AtomicBool::new(false),
            accounts: Arc::clone(&ports.accounts),
        });
        let (commands, inbox) = mpsc::unbounded_channel();
        // Made before the first read, so no change is missed.
        let watches = Watches {
            accounts: ports.accounts.watch(),
            reach: ports.server.watch(),
            saves: ports.history.watch(),
            inbox,
        };
        let desk = Desk::new(ports.clone(), Arc::clone(&board), user);
        let task = runtime.spawn(keep(desk, watches));
        Self {
            board,
            commands,
            task: Mutex::new(Some(task)),
        }
    }

    /// The state now; it touches memory only.
    #[must_use]
    pub fn state(&self) -> Latest {
        self.board.current()
    }

    /// A receiver of the states.
    #[must_use]
    pub fn watch(&self) -> LatestWatch {
        LatestWatch {
            board: Arc::clone(&self.board),
            changes: self.board.state.subscribe(),
        }
    }

    /// Reads the next older days, which the list asks for near its end.
    pub fn older(&self) {
        self.send(Command::Older);
    }

    /// Reads again after a failure, and asks again for what got no answer.
    pub fn retry(&self) {
        self.send(Command::Retry);
    }

    /// The screen is on the display: the history is read again, for the saves made meanwhile and
    /// for the day it is now.
    pub fn shown(&self) {
        self.send(Command::Shown);
    }

    /// The screen is not on the display: nothing is read until it is.
    pub fn hidden(&self) {
        self.send(Command::Hidden);
    }

    fn send(&self, command: Command) {
        self.commands.send(command).ok();
    }

    /// Ends the task; every later command does nothing and the state stays.
    pub fn close(&self) {
        self.board.state.send_if_modified(|_| self.board.shut());
        let mut task = self.task.lock().unwrap_or_else(PoisonError::into_inner);
        task.take().into_iter().for_each(|task| task.abort());
    }
}

impl Drop for LatestScreen {
    fn drop(&mut self) {
        self.close();
    }
}

struct Watches {
    accounts: Watcher<UserKey>,
    reach: Watcher<Reach>,
    saves: Watcher<()>,
    inbox: mpsc::UnboundedReceiver<Command>,
}

/// What woke the task.
enum Event {
    Signed(UserKey),
    Command(Command),
    Reached(Reach),
    Saved,
    Answered(Answered),
    Closed,
}

/// The request in flight.
type Asking = Option<Pin<Box<dyn Future<Output = Answered> + Send>>>;

/// Reads when it is due and asks the server for what is missing, until the task is aborted or the
/// screen is gone.
async fn keep(mut desk: Desk, mut watches: Watches) {
    let mut asking: Asking = None;
    while turn(&mut desk, &mut watches, &mut asking)
        .await
        .is_continue()
    {}
}

/// One event and what follows it.
async fn turn(desk: &mut Desk, watches: &mut Watches, asking: &mut Asking) -> ControlFlow<()> {
    catch_up(desk).await;
    ask(desk, asking);
    match next(watches, asking).await {
        Event::Closed => ControlFlow::Break(()),
        event => {
            handle(desk, asking, event);
            ControlFlow::Continue(())
        }
    }
}

/// Starts the request for what is missing, one at a time.
fn ask(desk: &Desk, asking: &mut Asking) {
    let missing = desk.missing().filter(|_| asking.is_none());
    if let Some(missing) = missing {
        *asking = Some(Box::pin(fill(desk.covers(), missing)));
    }
}

async fn next(watches: &mut Watches, asking: &mut Asking) -> Event {
    let waits = asking.is_some();
    tokio::select! {
        biased;
        user = never_ends(&mut watches.accounts) => Event::Signed(user),
        command = watches.inbox.recv() => command.map_or(Event::Closed, Event::Command),
        reach = never_ends(&mut watches.reach) => Event::Reached(reach),
        () = never_ends(&mut watches.saves) => Event::Saved,
        answered = answer(asking), if waits => Event::Answered(answered),
    }
}

/// The answer of the request in flight; never, with none.
async fn answer(asking: &mut Asking) -> Answered {
    match asking {
        Some(asking) => asking.await,
        None => std::future::pending().await,
    }
}

/// A change of user drops the request in flight.
fn handle(desk: &mut Desk, asking: &mut Asking, event: Event) {
    match event {
        Event::Signed(user) => {
            *asking = None;
            desk.signed(user);
        }
        Event::Answered(answered) => {
            *asking = None;
            desk.apply(answered);
        }
        Event::Command(command) => desk.command(command),
        Event::Reached(reach) => desk.reached(reach),
        Event::Saved => desk.changed(),
        Event::Closed => {}
    }
}
