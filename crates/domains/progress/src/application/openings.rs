//! The chapters being read, as the readers say them: what a run may do with a conflict of one,
//! and what a reader has to be told before its next move is sent (`SYNC-C15`). They live as long
//! as the process; nothing of them is stored.

use std::collections::HashSet;
use std::hash::Hash;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use gatuno_core::ChapterId;
use tokio::sync::watch;

use crate::application::triggers::Asks;
use crate::domain::{Elsewhere, Scope};

/// Whether a move of the reader was held back while it had something to see.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// One was: it is not stored. A reader that did not go to the server's position saves the
    /// place it is at now.
    Move,
    /// None was.
    Nothing,
}

/// Whether anybody is on the screen of an opening.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Presence {
    /// The reader is read.
    Reading,
    /// It was left: it counts for the run this ask of a send starts, and no longer.
    Left(u64),
    /// That run is over, or there was none: it is not read from the server's position.
    Gone,
}

/// A position to tell a reader, and its number among those of its opening.
type Told = Option<(u64, Elsewhere)>;

/// What is known of the server for one open chapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Knowledge {
    /// Nothing: the server did not answer for the chapter yet.
    Nothing,
    /// The reader moved before any answer: it does not read from the server's position, until
    /// the server accepts a save of it.
    Blind,
    /// The server answered for it before the reader moved, or accepted a save of it.
    Answered,
}

#[derive(Debug)]
struct Entry {
    number: u64,
    scope: Scope,
    chapter: ChapterId,
    knowledge: Knowledge,
    /// The number of the last position told, and of the last the reader has.
    told: u64,
    seen: u64,
    held: Held,
    presence: Presence,
    sender: watch::Sender<Told>,
}

impl Entry {
    const fn is_waiting(&self) -> bool {
        self.told > self.seen
    }

    /// The chapter, when the reader reads it from the server's position.
    fn if_known(&self) -> Option<ChapterId> {
        let read = self.presence != Presence::Gone && self.knowledge == Knowledge::Answered;
        let known = read && !self.is_waiting();
        known.then(|| self.chapter.clone())
    }

    /// The chapter, when its reader has something to see.
    fn if_waiting(&self) -> Option<ChapterId> {
        self.is_waiting().then(|| self.chapter.clone())
    }

    /// The server answered for the chapters `answered` accepts, to a request sent while the
    /// openings `before` were there.
    fn learn_of(&mut self, before: &HashSet<u64>, answered: &impl Fn(&ChapterId) -> bool) {
        let asked = before.contains(&self.number) && answered(&self.chapter);
        let learned = asked.then_some(Knowledge::Answered);
        self.learn(learned.unwrap_or(Knowledge::Nothing));
    }

    /// An answer for a chapter makes it known, unless the reader moved before it came.
    const fn learn(&mut self, knowledge: Knowledge) {
        self.knowledge = match self.knowledge {
            Knowledge::Nothing => knowledge,
            kept => kept,
        };
    }

    /// The reader moved.
    const fn moved(&mut self) {
        self.learn(Knowledge::Blind);
    }

    /// The server accepted a save of the chapter, sent while the openings `before` were there.
    fn accept(&mut self, (before, accepted): (&HashSet<u64>, &HashSet<ChapterId>)) {
        let mine = before.contains(&self.number) && accepted.contains(&self.chapter);
        let known = mine.then_some(Knowledge::Answered);
        self.knowledge = known.unwrap_or(self.knowledge);
    }

    /// Holds a move of `chapter` back, when this is a reader of it with something to see. One
    /// that was left holds nothing: the move is another reader's.
    fn hold(&mut self, chapter: &ChapterId) -> bool {
        let read = self.presence == Presence::Reading && self.chapter == *chapter;
        let holds = read && self.is_waiting();
        let held = holds.then_some(Held::Move);
        self.held = held.unwrap_or(self.held);
        holds
    }

    /// What was held back, once there is nothing left to see.
    fn release(&mut self) -> Held {
        let done = (!self.is_waiting()).then(|| std::mem::replace(&mut self.held, Held::Nothing));
        done.unwrap_or(Held::Nothing)
    }

    /// The reader has the position of this number.
    fn has(&mut self, number: u64) {
        self.seen = self.seen.max(number);
        // With nothing left to see, it has what the server said.
        let seen_all = (number > 0).then_some(Knowledge::Answered);
        self.learn(seen_all.unwrap_or(Knowledge::Nothing));
    }

    /// Forgets a reader that was left for the asks up to `asked`, which were answered.
    fn expire(&mut self, asked: u64) {
        let over = matches!(self.presence, Presence::Left(ask) if ask <= asked);
        let gone = over.then_some(Presence::Gone);
        self.presence = gone.unwrap_or(self.presence);
    }

    fn tell(&mut self, position: Elsewhere) {
        self.told = self.told.saturating_add(1);
        self.sender.send_replace(Some((self.told, position)));
    }
}

/// The reader of `entry` moved, when it is a reader of `chapter`.
fn move_if(entry: &mut Entry, chapter: &ChapterId) {
    let mine = entry.chapter == *chapter;
    mine.then(|| entry.moved());
}

/// Takes the newest position of its chapter in `news`.
fn hear(entry: &mut Entry, news: &[(ChapterId, Elsewhere)]) {
    let mut latest = news.iter().rev();
    if let Some((_, position)) = latest.find(|(chapter, _)| *chapter == entry.chapter) {
        entry.tell(*position);
    }
}

fn set_presence(entries: &mut Entries, (number, presence): (u64, Presence)) {
    let found = entries.open.iter_mut().find(|each| each.number == number);
    if let Some(entry) = found {
        entry.presence = presence;
    }
}

/// Counts the send that a reader being left asks for, and marks it as the reader's.
fn ask_as_left(asks: &mut Asks, (openings, number): (&Openings, u64)) {
    asks.send();
    openings.present(number, Presence::Left(asks.sent()));
}

/// The reader of the opening `number` has the position told as `position`.
fn has_seen(entries: &mut Entries, (number, position): (u64, u64)) -> Held {
    let found = entries.open.iter_mut().find(|each| each.number == number);
    found.map_or(Held::Nothing, |entry| {
        entry.has(position);
        entry.release()
    })
}

#[derive(Debug, Default)]
struct Entries {
    next: u64,
    open: Vec<Entry>,
}

/// The open chapters of every reader. The lock is held for no longer than a walk over them, so a
/// reader may call from the main thread.
#[derive(Debug, Default)]
pub(super) struct Openings(Mutex<Entries>);

impl Openings {
    fn locked(&self) -> MutexGuard<'_, Entries> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Registers a reader of `chapter`.
    pub(super) fn open(
        self: &Arc<Self>,
        (scope, chapter): (Scope, ChapterId),
        asks: &Arc<watch::Sender<Asks>>,
    ) -> Opening {
        let (sender, receiver) = watch::channel(None);
        let mut entries = self.locked();
        entries.next = entries.next.saturating_add(1);
        let number = entries.next;
        entries.open.push(Entry {
            number,
            scope,
            chapter,
            knowledge: Knowledge::Nothing,
            told: 0,
            seen: 0,
            held: Held::Nothing,
            presence: Presence::Reading,
            sender,
        });
        drop(entries);
        Opening {
            openings: Arc::clone(self),
            receiver,
            asks: Arc::clone(asks),
            number,
            delivered: 0,
        }
    }

    /// Gives the openings of a guest to the user of `scope`, who signed in while reading.
    fn adopt(&self, scope: &Scope) {
        let mut entries = self.locked();
        let signed_in = !scope.user().is_guest();
        let guests = entries
            .open
            .iter_mut()
            .filter(|entry| signed_in && entry.scope.user().is_guest());
        guests.for_each(|entry| entry.scope = scope.clone());
        drop(entries);
    }

    /// Holds a move of `chapter` back when a reader of it has something to see, and says so. One
    /// step, so that no reader says it has seen between the look and the note.
    pub(super) fn hold(&self, scope: &Scope, chapter: &ChapterId) -> bool {
        let mut held = false;
        self.each(scope, |entry| held |= entry.hold(chapter));
        held
    }

    /// A move of `chapter` was saved.
    pub(super) fn moved(&self, scope: &Scope, chapter: &ChapterId) {
        self.each(scope, |entry| move_if(entry, chapter));
    }

    /// The server accepted a save of each chapter of `accepted`.
    pub(super) fn accepted(&self, scope: &Scope, asked: (&HashSet<u64>, &HashSet<ChapterId>)) {
        self.each(scope, |entry| entry.accept(asked));
    }

    /// Runs `work` over the openings of the scope, under the lock.
    fn each(&self, scope: &Scope, work: impl FnMut(&mut Entry)) {
        let mut entries = self.locked();
        let of_scope = entries.open.iter_mut().filter(|each| each.scope == *scope);
        of_scope.for_each(work);
        drop(entries);
    }

    /// What `pick` takes of the openings of the scope.
    fn collect<T: Eq + Hash>(
        &self,
        scope: &Scope,
        pick: impl Fn(&Entry) -> Option<T>,
    ) -> HashSet<T> {
        let entries = self.locked();
        let of_scope = entries.open.iter().filter(|entry| entry.scope == *scope);
        let found = of_scope.filter_map(pick).collect();
        drop(entries);
        found
    }

    /// The chapters a reader reads from the server's position.
    pub(super) fn known(&self, scope: &Scope) -> HashSet<ChapterId> {
        self.collect(scope, Entry::if_known)
    }

    /// The chapters whose reader has not seen what it was told: nothing of them is sent.
    pub(super) fn held(&self, scope: &Scope) -> HashSet<ChapterId> {
        self.collect(scope, Entry::if_waiting)
    }

    /// The openings there are now: those a request that is about to be sent can answer for.
    pub(super) fn numbers(&self, scope: &Scope) -> HashSet<u64> {
        self.adopt(scope);
        self.collect(scope, |entry| Some(entry.number))
    }

    /// Tells the readers of each chapter of `news`.
    pub(super) fn tell(&self, scope: &Scope, news: &[(ChapterId, Elsewhere)]) {
        self.each(scope, |entry| hear(entry, news));
    }

    /// The server answered for the chapters that `answered` accepts, to a request sent while the
    /// openings `before` were there. One with something to see is known once it is seen.
    pub(super) fn answered(
        &self,
        scope: &Scope,
        (before, answered): (&HashSet<u64>, impl Fn(&ChapterId) -> bool),
    ) {
        self.each(scope, |entry| entry.learn_of(before, &answered));
    }

    fn seen(&self, opening: u64, position: u64) -> Held {
        has_seen(&mut self.locked(), (opening, position))
    }

    fn present(&self, opening: u64, presence: Presence) {
        set_presence(&mut self.locked(), (opening, presence));
    }

    /// No run is left for the readers that were left up to the ask `asked`.
    pub(super) fn expire(&self, asked: u64) {
        self.locked()
            .open
            .iter_mut()
            .for_each(|entry| entry.expire(asked));
    }

    fn close(&self, opening: u64) {
        self.locked().open.retain(|entry| entry.number != opening);
    }
}

/// One reader of one chapter, from [`Progress::follow`](crate::Progress::follow) until it is
/// dropped.
///
/// A run tells it every position of the server that it does not have ([`Opening::news`]), and
/// sends nothing of the chapter and keeps no move of it until the reader says it has it
/// ([`Opening::seen`]), whether it moved there or not.
#[derive(Debug)]
pub struct Opening {
    openings: Arc<Openings>,
    receiver: watch::Receiver<Told>,
    asks: Arc<watch::Sender<Asks>>,
    number: u64,
    delivered: u64,
}

impl Opening {
    /// Waits for a position the reader does not have yet, the newest one when several came.
    /// `None` when there can be none any more.
    pub async fn news(&mut self) -> Option<Elsewhere> {
        // The first value, before anything was told, is never waited for: it is not a change.
        self.receiver.changed().await.ok()?;
        let (number, position) = (*self.receiver.borrow_and_update())?;
        self.delivered = number;
        Some(position)
    }

    /// The reader has the position [`Opening::news`] gave last: its next move is kept and may be
    /// sent. Says whether a move was held back meanwhile.
    pub fn seen(&mut self) -> Held {
        self.openings.seen(self.number, self.delivered)
    }
}

impl Opening {
    /// What says whether the reader is on the screen.
    #[must_use]
    pub fn attendance(&self) -> Attendance {
        Attendance {
            openings: Arc::clone(&self.openings),
            asks: Arc::clone(&self.asks),
            number: self.number,
        }
    }
}

/// Whether the reader of an [`Opening`] is on the screen. It can outlive the opening, and does
/// nothing then.
#[derive(Debug, Clone)]
pub struct Attendance {
    openings: Arc<Openings>,
    asks: Arc<watch::Sender<Asks>>,
    number: u64,
}

impl Attendance {
    /// The reader was left for another screen: what waits is sent now, as by
    /// [`Progress::send_now`](crate::Progress::send_now), and the reader counts as read from
    /// the server's position for that run only. With no run to be made now, as while the server
    /// does not answer, it counts for none: a position saved on another device later is not
    /// written over by what this reader left.
    pub fn left(&self) {
        let reader = (&*self.openings, self.number);
        self.asks.send_modify(|asks| ask_as_left(asks, reader));
    }

    /// The user is on it again.
    pub fn back(&self) {
        self.openings.present(self.number, Presence::Reading);
    }
}

impl Drop for Opening {
    fn drop(&mut self) {
        self.openings.close(self.number);
    }
}
