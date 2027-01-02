//! What holds a queued chapter back and what lets it go: the server and the rule of its book type.
//! The run of the engine asks for its whole queue; with no run live, `follow.rs` asks for the
//! chapters that are held.

use tokio::time::Instant;

use crate::application::engine::Shared;
use crate::domain::{DownloadError, Event, Link, Queued, Record, State, Terms, Verdict, Waiting};

const BLOCK: Event = Event::Blocked(Waiting::Connection);
const HOLD: Event = Event::Blocked(Waiting::UnmeteredNetwork);

/// What the connection does to a chapter (`DOWN-O3`): with the server out of reach a chapter
/// that is ready waits for it instead of starting to plan, and when it answers again the waiting
/// ones go on. A chapter already running is left to its own tries: a request that finds the
/// server gone ends it as waiting, and one that only timed out is tried again up to its limit,
/// so that a flapping probe cannot restart its count for ever.
///
/// The rule of the book type (`DOWN-C13`) holds a chapter that is ready, or waits for the
/// connection, while the network is not the unmetered one it asks for, and releases it when the
/// rule or the network changes. The connection comes first: with the server out of reach the
/// cause is the connection, whatever the rule says, and a chapter the rule lets go waits for the
/// server without being ready in between. With no network at all the rule lets nothing go.
const fn gated(state: State, server: Link, verdict: Verdict) -> Option<Event> {
    match (state, server, verdict) {
        (State::Queued(Queued::Ready), Link::Unreachable, _)
        | (
            State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)),
            Link::Unreachable,
            Verdict::Allow,
        ) => Some(BLOCK),
        (
            State::Queued(Queued::Ready | Queued::Waiting(Waiting::Connection)),
            Link::Reachable,
            Verdict::Hold,
        ) => Some(HOLD),
        (
            State::Queued(Queued::Waiting(Waiting::Connection)),
            Link::Reachable,
            Verdict::Allow | Verdict::Undecided,
        )
        | (
            State::Queued(Queued::Waiting(Waiting::UnmeteredNetwork)),
            Link::Reachable,
            Verdict::Allow,
        ) => Some(Event::Unblocked),
        _ => None,
    }
}

impl Shared {
    /// Holds or lets go each chapter of `queue`, as things are `now`, and says whether the server
    /// answered.
    ///
    /// The server is read here, after `queue` and after the rule, and never handed over by a caller
    /// who read it before: a chapter that failed as the server went, or one whose rule was relaxed
    /// after it, would be let go for a server that is away.
    pub(super) fn gate(&self, queue: &[Record], now: Instant) -> Link {
        let terms = self.gear.policy.current();
        let server = self.gear.reach.watch().current();
        let free = |record: &&Record| !self.is_paused(record, now) && !self.is_unsaved(record, now);
        let due = queue
            .iter()
            .filter(free)
            .filter_map(|record| Some((record, self.event_for(record, (server, terms))?)));
        due.for_each(|(record, event)| self.tell(record, event));
        server
    }

    /// An event the state refuses is of a chapter that was paused, deleted or let go meanwhile; the pause
    /// a deleted one was just given is of no chapter. A ready chapter the store does not let wait
    /// is left for a later run, or the run would go on for it (#997).
    fn tell(&self, record: &Record, event: Event) {
        let told = self.downloads.report(&record.chapter, event);
        let gone = told == Err(DownloadError::NoDownload);
        let pauses = &self.downloads.pauses;
        gone.then(|| pauses.forget(&(record.owner.clone(), record.chapter.clone())));
        let stuck = matches!(told, Err(DownloadError::Store(_))) && record.state == State::QUEUED;
        stuck.then(|| self.leave_unsaved(record));
    }

    fn leave_unsaved(&self, record: &Record) {
        let chapter = (record.owner.clone(), record.chapter.clone());
        self.downloads.unsaved.note(chapter, &self.limits);
    }

    /// Whether a ready chapter is left alone since the store refused its state (#997).
    pub(super) fn is_unsaved(&self, record: &Record, now: Instant) -> bool {
        record.state == State::QUEUED && self.downloads.unsaved.holds(record, now)
    }

    /// With a server that was given up a chapter that is ready waits like those it refused, so that
    /// the whole queue leaves at once and not a few chapters at each wait (#945).
    fn given_up(&self, record: &Record) -> Option<Event> {
        let least = self.hold.given_up();
        let until = least.filter(|_| record.state == State::QUEUED)?;
        let chapter = (record.owner.clone(), record.chapter.clone());
        let pauses = &self.downloads.pauses;
        pauses.grow(chapter, (&self.limits, Some(until)));
        Some(BLOCK)
    }

    /// [`Shared::gate`] for the held chapters of the user of the session alone: a chapter that is
    /// ready or running is of a run.
    pub(super) fn gate_held(&self, now: Instant) {
        let held = self.downloads.ports.records.waiting();
        self.gate(&held.unwrap_or_default(), now);
    }

    /// Whether a chapter waits for a host that is not the server, which may answer all the while
    /// (`pauses.rs`): it stays as it is, whatever the server and the rule say.
    fn is_paused(&self, record: &Record, now: Instant) -> bool {
        record.state == State::Queued(Queued::Waiting(Waiting::Connection))
            && self.downloads.pauses.holds(record, now)
    }

    fn event_for(&self, record: &Record, (server, terms): (Link, Terms)) -> Option<Event> {
        let event = gated(record.state, server, self.verdict(terms, record));
        event.or_else(|| self.given_up(record))
    }

    /// What the rule of the book type says about a queued chapter; only a queued chapter is
    /// asked, so a long queue of finished ones costs no lookup.
    fn verdict(&self, terms: Terms, record: &Record) -> Verdict {
        match record.state {
            State::Queued(_) => terms.verdict(self.gear.kinds.book_type_of(&record.chapter)),
            _ => Verdict::Allow,
        }
    }
}
