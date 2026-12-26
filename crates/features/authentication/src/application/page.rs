//! What the MFA settings page holds: the state, the secrets it shows, whose they are, and the one
//! request that runs.
//!
//! The commands run on the main thread, so the lock is held for memory only: whatever can wait
//! for the secret store is called outside of it.

use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::UserId;
use tokio::runtime::Handle;
use tokio::sync::watch;
use tokio::task::AbortHandle;

use crate::application::jobs::load;
use crate::application::sealed::Sealed;
use crate::domain::{
    BackupCodes, Confirmation, MfaActivity, MfaPhase, MfaSettingsState, SetupKey, Visit,
};

/// What the page shows that no state holds. It is wiped when it is dropped.
#[derive(Debug)]
pub(super) enum Shown {
    Setup(Sealed<SetupKey>),
    Codes(Sealed<BackupCodes>),
}

/// How a job ends: the state, and what it brought to show with it.
#[derive(Debug)]
pub(super) struct Next {
    pub(super) state: MfaSettingsState,
    pub(super) shown: Option<Shown>,
}

/// What a job came to.
pub(super) enum Step {
    /// Its end.
    Done(Next),
    /// A state to show while the rest of it runs.
    Then(MfaSettingsState, Rest),
}

/// The rest of a job.
pub(super) type Rest = Pin<Box<dyn Future<Output = Next> + Send>>;

impl From<Next> for Step {
    fn from(next: Next) -> Self {
        Self::Done(next)
    }
}

/// What a command does.
#[derive(Debug)]
pub(super) enum Plan<J> {
    /// Nothing: it does not fit what the page shows.
    Ignore,
    /// Shows a state and sends nothing.
    Refuse(MfaSettingsState),
    /// Shows a state and runs the job.
    Run(MfaSettingsState, J),
}

/// Whether the screen is still there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Open,
    Closed,
}

/// The work of a command.
pub(super) trait Job: Future<Output: Into<Step>> + Send + 'static {}
impl<F: Future<Output: Into<Step>> + Send + 'static> Job for F {}

/// The page under its lock.
#[derive(Debug)]
struct Board {
    standing: Standing,
    state: watch::Sender<MfaSettingsState>,
    /// The job whose end counts. It rises with each one, so the end of a stopped job is ignored.
    job: u64,
    task: Option<AbortHandle>,
    visit: Option<Arc<dyn Visit>>,
    shown: Option<Shown>,
}

impl Board {
    fn is_of(&self, user: Option<&UserId>) -> bool {
        self.visit.as_ref().map(|visit| visit.user()) == user
    }

    fn state_for(&self, user: Option<&UserId>) -> MfaSettingsState {
        match user {
            None => MfaSettingsState::signed_out(),
            Some(_) if self.is_of(user) => *self.state.borrow(),
            Some(_) => MfaSettingsState::loading(),
        }
    }

    /// The one place that sets the state. The secrets live only while the page needs them: any
    /// phase but the two that show them wipes them.
    fn show(&mut self, state: MfaSettingsState) {
        let needed = matches!(state.phase, MfaPhase::Setup | MfaPhase::BackupCodes);
        self.shown.take_if(|_| !needed);
        self.state.send_replace(state);
    }

    /// Stops the job that runs, if any, and answers the number of the next.
    fn turn(&mut self) -> u64 {
        self.task.take().iter().for_each(AbortHandle::abort);
        self.job = self.job.wrapping_add(1);
        self.job
    }

    /// Ends the job `number`, unless it was stopped: its end can already run then.
    fn settle(&mut self, number: u64, next: Next) {
        let current = self.job == number;
        current.then(|| self.end(next));
    }

    /// Shows how far the job `number` got. `false` when it was stopped: the rest must not run.
    fn advance(&mut self, number: u64, state: MfaSettingsState) -> bool {
        let current = self.job == number;
        current.then(|| self.show(state));
        current
    }

    fn end(&mut self, next: Next) {
        self.task = None;
        self.shown = next.shown.or_else(|| self.shown.take());
        self.show(next.state);
    }

    /// Stops the job of the user before and takes `visit`, unless the screen is gone.
    fn welcome(&mut self, visit: Option<&Arc<dyn Visit>>) {
        self.turn();
        let open = self.standing == Standing::Open;
        self.visit = visit.filter(|_| open).cloned();
    }

    fn close(&mut self) {
        self.standing = Standing::Closed;
        self.turn();
        self.visit = None;
        self.shown = None;
    }

    /// The user and the state a command is planned for, unless a job runs.
    fn ready(&self) -> Option<(Arc<dyn Visit>, MfaSettingsState)> {
        let state = *self.state.borrow();
        let idle = state.activity == MfaActivity::Idle;
        let visit = self.visit.clone().filter(|_| idle)?;
        Some((visit, state))
    }
}

#[derive(Debug)]
pub(super) struct Page {
    board: Mutex<Board>,
    runtime: Handle,
}

impl Page {
    pub(super) fn new(runtime: Handle) -> Self {
        let board = Board {
            standing: Standing::Open,
            state: watch::Sender::new(MfaSettingsState::loading()),
            job: 0,
            task: None,
            visit: None,
            shown: None,
        };
        Self {
            board: Mutex::new(board),
            runtime,
        }
    }

    fn board(&self) -> MutexGuard<'_, Board> {
        self.board.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The state for `user`, who is signed in now: never the one of a user before, whose page is
    /// replaced a moment later.
    pub(super) fn state_for(&self, user: Option<&UserId>) -> MfaSettingsState {
        let board = self.board();
        let state = board.state_for(user);
        drop(board);
        state
    }

    pub(super) fn watch(&self) -> watch::Receiver<MfaSettingsState> {
        self.board().state.subscribe()
    }

    /// What `read` finds in the secrets shown to `user`.
    pub(super) fn reveal<T>(
        &self,
        user: Option<&UserId>,
        read: impl FnOnce(&Shown) -> Option<T>,
    ) -> Option<T> {
        let board = self.board();
        let own = board.is_of(user);
        let found = board.shown.as_ref().filter(|_| own).and_then(read);
        drop(board);
        found
    }

    pub(super) fn visit(&self) -> Option<Arc<dyn Visit>> {
        self.board().visit.clone()
    }

    /// Starts over for `visit`: the job of the user before is stopped and what it showed is
    /// wiped.
    pub(super) fn welcome(self: &Arc<Self>, visit: Option<Arc<dyn Visit>>) {
        let mut board = self.board();
        board.welcome(visit.as_ref());
        match (board.standing, visit) {
            (Standing::Closed, _) => (),
            (_, Some(visit)) => self.run(
                &mut board,
                (
                    MfaSettingsState::loading(),
                    load(visit, Confirmation::Settled),
                ),
            ),
            (_, None) => board.show(MfaSettingsState::signed_out()),
        }
        drop(board);
    }

    /// Does what `plan` answers for the state now. Nothing happens while a job runs, for a guest,
    /// and after the close.
    pub(super) fn command<J: Job>(
        self: &Arc<Self>,
        plan: impl FnOnce(Arc<dyn Visit>, MfaSettingsState) -> Plan<J>,
    ) {
        let mut board = self.board();
        let ready = board.ready();
        match ready.map_or(Plan::Ignore, |(visit, state)| plan(visit, state)) {
            Plan::Ignore => (),
            Plan::Refuse(state) => board.show(state),
            Plan::Run(busy, job) => self.run(&mut board, (busy, job)),
        }
        drop(board);
    }

    fn run(self: &Arc<Self>, board: &mut Board, (busy, job): (MfaSettingsState, impl Job)) {
        let number = board.turn();
        board.show(busy);
        let task = self.runtime.spawn(work(Arc::clone(self), number, job));
        board.task = Some(task.abort_handle());
    }

    /// Stops the job, wipes the secrets and ignores everything later.
    pub(super) fn close(&self) {
        self.board().close();
    }
}

async fn work(page: Arc<Page>, number: u64, job: impl Job) {
    let ended = match job.await.into() {
        Step::Done(next) => Some(next),
        Step::Then(state, rest) => go_on(&page, number, (state, rest)).await,
    };
    if let Some(next) = ended {
        page.board().settle(number, next);
    }
}

/// Shows `state` and runs the rest of the job `number`, unless it was stopped meanwhile.
async fn go_on(page: &Page, number: u64, (state, rest): (MfaSettingsState, Rest)) -> Option<Next> {
    let current = page.board().advance(number, state);
    Some(current.then_some(rest)?.await)
}
