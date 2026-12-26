//! What loads a group of sections: one task that takes triggers, runs the load of the group and
//! decides whether a trigger that came in while it ran is answered by it.

use std::future::Future;

use gatuno_core::Ask;
use tokio::sync::mpsc;

/// Why a group loads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Trigger {
    /// Load, unless a load in flight already read the server: Retry, a reload and a reconnect
    /// that come together fetch once (`HOME-O4`).
    Refresh(Ask),
    /// What the load in flight read is no longer valid (another user, another value of the
    /// sensitive-content setting): drop it and load again.
    Restart,
}

/// How much of a load came from the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Freshness {
    /// Everything it published came from the server.
    Fresh,
    /// Some of it came from the cache or failed.
    Stale,
}

/// A group of sections and the load that fills them, in two steps: the read, which takes time
/// and can be dropped, and the publication, which is one synchronous step. The task decides
/// between them whether the read is still wanted, and a trigger that comes after the
/// publication starts a new load of its own.
pub(super) trait Group: Send + Sync + 'static {
    /// What a read found.
    type Read: Send;

    /// Says in the state that a load starts. The task says it at the start of every load, so what
    /// it says is cleared by the publication of the same load, or by the reset that dropped it.
    /// `false` when the screen is closed: nothing is said, and the load must not start.
    fn begin(&self) -> bool;

    /// Reads what the group shows, going as far for an answer of the server as `ask` says.
    fn read(&self, ask: Ask) -> impl Future<Output = Self::Read> + Send;

    /// Puts what the read found in the state, unless it is no longer valid, and says how much of
    /// it came from the server. A closed screen keeps the state it had.
    fn publish(&self, read: Self::Read) -> Freshness;
}

/// The way to tell a group to load. A closed group ignores it.
#[derive(Debug, Clone)]
pub(super) struct Feed {
    sender: mpsc::UnboundedSender<Trigger>,
}

impl Feed {
    pub(super) fn channel() -> (Self, mpsc::UnboundedReceiver<Trigger>) {
        let (sender, receiver) = mpsc::unbounded_channel();
        (Self { sender }, receiver)
    }

    pub(super) fn send(&self, trigger: Trigger) {
        self.sender.send(trigger).ok();
    }
}

/// What ended one load.
enum Ended {
    /// It finished, and whether a Refresh came in meanwhile.
    Done(Freshness, Heard),
    /// A Restart came in: the load was dropped.
    Restart,
    /// The screen is closed, or nobody can send a trigger any more.
    Closed,
}

/// Whether a Refresh came in during a load.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Heard {
    Nothing,
    Refresh(Ask),
}

impl Heard {
    /// With one more Refresh. The one that goes further for the server is kept.
    const fn and(self, ask: Ask) -> Self {
        match self {
            Self::Refresh(Ask::Server) => self,
            Self::Nothing | Self::Refresh(_) => Self::Refresh(ask),
        }
    }
}

/// Loads the group on each trigger until the screen closes: the task is aborted, and one that is
/// in the middle of a step then ends at the start of its next load.
pub(super) async fn keep<G: Group>(group: G, mut triggers: mpsc::UnboundedReceiver<Trigger>) {
    while next_cycle(&group, &mut triggers).await {}
}

/// Waits for a trigger and loads. `false` when the feed is gone.
async fn next_cycle<G: Group>(group: &G, triggers: &mut mpsc::UnboundedReceiver<Trigger>) -> bool {
    match triggers.recv().await {
        Some(trigger) => cycle(group, ask_of(trigger), triggers).await,
        None => false,
    }
}

const fn ask_of(trigger: Trigger) -> Ask {
    match trigger {
        Trigger::Refresh(ask) => ask,
        Trigger::Restart => Ask::Saved,
    }
}

/// Loads until the group is up to date. `false` when the screen is closed or the feed is gone.
async fn cycle<G: Group>(
    group: &G,
    mut ask: Ask,
    triggers: &mut mpsc::UnboundedReceiver<Trigger>,
) -> bool {
    loop {
        ask = match one(group, ask, triggers).await {
            Ended::Done(Freshness::Stale, Heard::Refresh(next)) => next,
            Ended::Restart => Ask::Saved,
            Ended::Done(..) => return true,
            Ended::Closed => return false,
        };
    }
}

/// One load, with the triggers that come in while it runs.
async fn one<G: Group>(
    group: &G,
    ask: Ask,
    triggers: &mut mpsc::UnboundedReceiver<Trigger>,
) -> Ended {
    if !group.begin() {
        return Ended::Closed;
    }
    let load = group.read(ask);
    tokio::pin!(load);
    let mut heard = Heard::Nothing;
    loop {
        let next = tokio::select! {
            found = &mut load => return after(group, found, (heard, triggers)),
            next = triggers.recv() => next,
        };
        match next {
            None => return Ended::Closed,
            Some(Trigger::Restart) => return Ended::Restart,
            Some(Trigger::Refresh(ask)) => heard = heard.and(ask),
        }
    }
}

/// A finished read, with the triggers that were sent before it finished and not yet taken:
/// they are answered by it. It is published unless one of them is a Restart.
fn after<G: Group>(
    group: &G,
    found: G::Read,
    (mut heard, triggers): (Heard, &mut mpsc::UnboundedReceiver<Trigger>),
) -> Ended {
    while let Ok(trigger) = triggers.try_recv() {
        match trigger {
            Trigger::Restart => return Ended::Restart,
            Trigger::Refresh(ask) => heard = heard.and(ask),
        }
    }
    Ended::Done(group.publish(found), heard)
}
