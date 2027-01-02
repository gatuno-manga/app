//! The rules for a change of the lock, shared by every open page.
//!
//! A change that needs a proof has the one turn of the app from the tap to the end of its write,
//! so no other change starts in between. Its proof counts for it alone: the prompt is its own, and
//! right before the write the page, the user and the visit of the app must still be the ones of
//! the tap.

use std::future::Future;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

use gatuno_preferences::{
    DeviceCredential, LockChoices, LockMode, LockSnapshot, LockTurn, LockValues, PreferencesError,
    Settings, Watch,
};
use tokio::runtime::Handle;

use crate::application::ProveUser;
use crate::application::queue::Queue;
use crate::domain::{
    Change, ChangeError, DevicePort, Grace, Moment, Presence, PromptOpen, Proof, ProofOutcome,
    Prover,
};

type Outcome = Result<(), ChangeError>;

/// What the desk works over.
#[derive(Debug, Clone)]
pub struct Parts {
    /// The lock values.
    pub settings: Arc<Settings>,
    /// What the page shows of the device.
    pub device: Arc<dyn DevicePort>,
    /// The prompt.
    pub prover: Arc<dyn Prover>,
    /// The user and the visit of the app.
    pub presence: Arc<dyn Presence>,
}

/// One for all the pages.
#[derive(Debug)]
pub struct Desk {
    settings: Arc<Settings>,
    device: Arc<dyn DevicePort>,
    presence: Arc<dyn Presence>,
    prove: ProveUser,
    queue: Queue,
    /// Whether a change that needs a proof is under way.
    taken: Arc<AtomicBool>,
}

/// The turn of a change that needs a proof. Dropping it gives the turn back.
#[derive(Debug)]
struct Turn(Arc<AtomicBool>);

impl Drop for Turn {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

/// What the proof of one change belongs to.
#[derive(Debug, Clone)]
struct Claim {
    /// The visit of the page the change was asked for in; gone once the page is left or closed.
    visit: Weak<()>,
    moment: Moment,
    presence: Arc<dyn Presence>,
}

impl Claim {
    fn check(&self) -> Outcome {
        let same = self.visit.strong_count() > 0 && self.presence.now() == self.moment;
        same.then_some(()).ok_or(ChangeError::Interrupted)
    }
}

/// A change that was let in.
enum Begun<W> {
    /// It needs no proof: its write is queued already, so quick choices keep their order.
    Queued(Claim, W),
    /// It proves the user first.
    Proven(Granted),
}

/// What a change that needs a proof holds until it ends.
#[derive(Debug)]
struct Granted {
    claim: Claim,
    _turn: Turn,
}

impl Desk {
    /// The desk over `parts`, whose reads and writes run on `runtime` until it is dropped.
    #[must_use]
    pub fn open(parts: Parts, runtime: &Handle) -> Self {
        Self {
            queue: Queue::start(Arc::clone(&parts.settings), runtime),
            settings: parts.settings,
            device: parts.device,
            presence: parts.presence,
            prove: ProveUser::new(parts.prover),
            taken: Arc::default(),
        }
    }

    pub(crate) fn notice(&self) -> Watch<LockChoices> {
        self.settings.lock_notice().subscribe()
    }

    pub(crate) fn answer_notice(&self) {
        self.settings.answer_lock_notice();
    }

    pub(super) fn settings(&self) -> &Settings {
        &self.settings
    }

    pub(super) fn device(&self) -> &dyn DevicePort {
        self.device.as_ref()
    }

    /// Keeps that the person was told of the choices, off this thread. It is queued at this call.
    pub(super) fn told_choices(&self) {
        // Nobody waits for it: one that did not end is told again by the next page.
        drop(self.queue.run(keep_told));
    }

    /// Asks for `change` at this call, made in `visit` of a page, and answers how it ended. The
    /// call itself touches memory only.
    pub(super) fn change(
        self: &Arc<Self>,
        change: Change,
        visit: Weak<()>,
    ) -> impl Future<Output = Outcome> + Send + use<> {
        let begun = self
            .begin(change, visit)
            .and_then(|claim| match self.proof(change) {
                Proof::NotNeeded => Ok(Begun::Queued(claim, self.queue.run(plain(change)))),
                Proof::Needed => self.grant(claim).map(Begun::Proven),
            });
        finished(Arc::clone(self), change, begun)
    }

    fn proof(&self, change: Change) -> Proof {
        change.proof(&self.settings.lock().get())
    }

    /// Lets a change in: with something to change, the page open, the app in front, no prompt open
    /// and no other change that needs a proof under way.
    fn begin(&self, change: Change, visit: Weak<()>) -> Result<Claim, ChangeError> {
        let moment = self.presence.now();
        let free = !self.taken.load(Ordering::SeqCst);
        let closed = self.device.prompt() == PromptOpen::NotShowing;
        let here = visit.strong_count() > 0 && moment.in_front_since.is_some();
        let claim = Claim {
            visit,
            moment,
            presence: Arc::clone(&self.presence),
        };
        let applies = change.applies(&self.settings.lock().get());
        (applies && here && free && closed)
            .then_some(claim)
            .ok_or(ChangeError::Ignored)
    }

    /// Takes the turn. Two taps at once on two threads get one.
    fn grant(&self, claim: Claim) -> Result<Granted, ChangeError> {
        let was_taken = self.taken.swap(true, Ordering::SeqCst);
        let turn = (!was_taken).then(|| Turn(Arc::clone(&self.taken)));
        Ok(Granted {
            claim,
            _turn: turn.ok_or(ChangeError::Ignored)?,
        })
    }
}

async fn make_proven(desk: &Desk, change: Change, claim: &Claim) -> Outcome {
    let now = desk.queue.run(readable_again).await?;
    if change.holds(&now) {
        return Ok(());
    }
    if !change.applies(&now) {
        return Err(ChangeError::Ignored);
    }
    // No prompt opens over another page than the one of the tap.
    claim.check()?;
    passed(desk.prove.run(change.accepts(&now)).await)?;
    let claim = claim.clone();
    let proven = move |values: &Settings| write_proven(values, change, &claim);
    desk.queue.run(proven).await?
}

/// How a write without a proof ended.
enum Plain {
    Ended(Outcome),
    /// Nothing was written: an earlier choice was stored since the tap, and over its value this
    /// change needs a proof.
    NeedsProof,
}

async fn finished(
    desk: Arc<Desk>,
    change: Change,
    begun: Result<Begun<impl Future<Output = Result<Plain, ChangeError>> + Send>, ChangeError>,
) -> Outcome {
    let granted = match begun? {
        Begun::Proven(granted) => granted,
        Begun::Queued(claim, written) => match written.await? {
            Plain::Ended(outcome) => return outcome,
            Plain::NeedsProof => desk.grant(claim)?,
        },
    };
    make_proven(&desk, change, &granted.claim).await
}

fn keep_told(settings: &Settings) {
    settings.told_lock_choices().unwrap_or_else(|error| {
        tracing::warn!(
            ?error,
            "that the person was told of the app lock was not kept"
        );
    });
}

/// The values, read again when one of them could not be. Values that were read stay as they are:
/// a store that fails now must not make an open app look locked.
fn readable_again(settings: &Settings) -> LockSnapshot {
    let known = settings.lock().get();
    let lost = known.mode.unreadable().is_some()
        || known.grace_seconds.unreadable().is_some()
        || known.credential.unreadable().is_some();
    if lost { settings.refresh_lock() } else { known }
}

/// Only a success goes on.
const fn passed(outcome: ProofOutcome) -> Outcome {
    match outcome {
        ProofOutcome::Success => Ok(()),
        ProofOutcome::Cancelled => Err(ChangeError::Dismissed),
        ProofOutcome::LockedOut => Err(ChangeError::LockedOut),
        ProofOutcome::NoScreenLock => Err(ChangeError::NoScreenLock),
        ProofOutcome::NoBiometricsEnrolled => Err(ChangeError::NoBiometricsEnrolled),
        ProofOutcome::NoSensor => Err(ChangeError::NoSensor),
        ProofOutcome::Unavailable => Err(ChangeError::Unavailable),
        ProofOutcome::Failed => Err(ChangeError::Failed),
        ProofOutcome::NoUi => Err(ChangeError::Interrupted),
        ProofOutcome::Busy => Err(ChangeError::Ignored),
    }
}

/// The write of a change that proved nothing. Whether it needs a proof is decided again in the
/// turn of the write, over the value it replaces.
fn plain(change: Change) -> impl FnOnce(&Settings) -> Plain + Send + 'static {
    move |settings| {
        let turn = settings.lock_turn();
        match change.proof(&settings.lock().get()) {
            Proof::Needed => Plain::NeedsProof,
            Proof::NotNeeded => Plain::Ended(write(settings, &turn, change)),
        }
    }
}

/// The proof is checked once the turn is taken, so nothing the write waits for comes in between.
fn write_proven(settings: &Settings, change: Change, claim: &Claim) -> Outcome {
    let turn = settings.lock_turn();
    claim.check()?;
    write(settings, &turn, change)
}

/// Stores the one value of `change`.
fn write(settings: &Settings, turn: &LockTurn<'_>, change: Change) -> Outcome {
    if !change.applies(&settings.lock().get()) {
        return Err(ChangeError::Ignored);
    }
    match change {
        Change::Lock(LockMode::Enabled) => saved(turn.set_mode(LockMode::Enabled)),
        Change::Lock(LockMode::Disabled) => saved(switch_off(settings, turn)),
        Change::Credential(credential) => saved(turn.set_device_credential(credential)),
        Change::Grace(grace) => saved(turn.set_grace_seconds(grace.seconds())),
    }
}

fn saved(written: Result<(), PreferencesError>) -> Outcome {
    written.map_err(|error| {
        tracing::warn!(?error, "a value of the app lock was not stored");
        ChangeError::NotSaved
    })
}

/// Turns the lock off. With the key of the values gone, or a replacement of them that did not end,
/// no value can be written alone, only all of them anew. This change does that, because its proof
/// passed and it needs none of the old values. Any other fails and leaves the app to lock, and the
/// next unlock writes the values again (#429).
fn switch_off(settings: &Settings, turn: &LockTurn<'_>) -> Result<(), PreferencesError> {
    match turn.set_mode(LockMode::Disabled) {
        Err(PreferencesError::ProtectedKeyGone) => turn.recover(turned_off(settings)),
        written => written,
    }
}

fn turned_off(settings: &Settings) -> LockValues {
    let known = settings.lock().get();
    let grace = known.grace_seconds.readable();
    LockValues {
        mode: LockMode::Disabled,
        grace_seconds: grace.unwrap_or(Grace::OneMinute.seconds()),
        credential: known
            .credential
            .readable()
            .unwrap_or(DeviceCredential::Allowed),
    }
}
