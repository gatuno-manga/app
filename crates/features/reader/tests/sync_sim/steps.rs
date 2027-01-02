//! The operations of a randomised sequence, drawn from a seed.

use gatuno_progress::Server as Link;

use super::model::{CHAPTERS, Refusal, Route};
use super::server::Fault;

/// One thing that happens.
#[derive(Debug, Clone)]
pub enum Step {
    /// A user signs in on a device, 0 for the guest.
    Sign(usize, usize),
    /// A chapter is opened.
    Open(usize, u32),
    /// The chapter left last is restored at the page the screen kept.
    Restore(usize),
    /// The reader turns to a page.
    Move(usize, u32),
    /// The reader scrolls inside its page.
    Scroll(usize),
    /// The reader reaches the end.
    Finish(usize),
    /// The reader goes on to another chapter: Next or Previous.
    Leave(usize, u32),
    /// The reader closes, back to the one left under it.
    Close(usize),
    /// Time passes, in seconds.
    Wait(u64),
    /// The next requests of a device go wrong.
    Faults(usize, Vec<Fault>),
    /// The process dies.
    Restart(usize),
    /// The process dies as its reader is next told something.
    DiesOnNews(usize),
    /// The next position takes this many seconds to reach the reader, once stored.
    LateReader(usize, u64),
    /// The app goes to the background.
    Background(usize),
    /// And comes back.
    Foreground(usize),
    /// The server stops answering a device, or starts again.
    Reach(usize, Link),
    /// A chapter is marked read.
    Mark(usize, u32),
    /// 501 rows wait.
    Bulk(usize),
    /// The server changes.
    Server(Change),
}

/// What an administrator or another client does to the server.
#[derive(Debug, Clone, Copy)]
pub enum Change {
    /// The progress of a chapter of the first user is deleted.
    Delete(u32),
    /// The chapter is deleted.
    Missing(u32),
    /// Its row is refused as invalid from now on.
    Invalid(u32),
    /// Its mark is refused from now on.
    Refuse(u32, Refusal),
    /// The batch route comes or goes.
    Route(Route),
}

/// A xorshift generator: the same seed gives the same sequence.
struct Rng(u64);

impl Rng {
    fn below(&mut self, bound: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.checked_rem(bound).unwrap_or(0)
    }

    fn small(&mut self, bound: u32) -> u32 {
        u32::try_from(self.below(u64::from(bound))).unwrap_or(0)
    }

    fn index(&mut self, bound: usize) -> usize {
        let bound = u64::try_from(bound).unwrap_or(0);
        usize::try_from(self.below(bound)).unwrap_or(0)
    }
}

fn fault(rng: &mut Rng) -> Fault {
    match rng.below(16) {
        0 => Fault::Offline,
        1 => Fault::Failed,
        2 => Fault::Lost,
        3 => Fault::Partial,
        4 => Fault::DiesBefore,
        5 => Fault::DiesAfter,
        6 => Fault::SignOut,
        7 => Fault::Delete(rng.small(CHAPTERS)),
        8 => Fault::Throttled(rng.below(200).saturating_add(1)),
        9..=12 => Fault::Slow(rng.below(12).saturating_add(1)),
        _ => Fault::None,
    }
}

fn faults(rng: &mut Rng) -> Vec<Fault> {
    let count = rng.below(3).saturating_add(1);
    (0..count).map(|_| fault(rng)).collect()
}

fn change(rng: &mut Rng) -> Change {
    let chapter = rng.small(CHAPTERS);
    match rng.below(8) {
        0..=2 => Change::Delete(chapter),
        3 => Change::Missing(chapter),
        4 => Change::Invalid(chapter),
        5 => Change::Refuse(chapter, refusal(rng)),
        6 => Change::Route(Route::Missing),
        _ => Change::Route(Route::Served),
    }
}

fn refusal(rng: &mut Rng) -> Refusal {
    match rng.below(3) {
        0 => Refusal::Never,
        1 => Refusal::Again,
        _ => Refusal::Failure,
    }
}

fn link(rng: &mut Rng) -> Link {
    match rng.below(2) {
        0 => Link::Reachable,
        _ => Link::Unreachable,
    }
}

fn seconds(rng: &mut Rng) -> u64 {
    let choices = [0, 1, 2, 4, 6, 11, 31, 65, 400];
    choices.get(rng.index(choices.len())).copied().unwrap_or(0)
}

fn step(rng: &mut Rng, devices: usize) -> Step {
    let device = rng.index(devices);
    let chapter = rng.small(CHAPTERS);
    match rng.below(48) {
        0..=5 => Step::Open(device, chapter),
        6..=11 => Step::Move(device, rng.small(10)),
        12 => Step::Finish(device),
        13 | 43 => Step::Close(device),
        14 | 44 | 45 => Step::Leave(device, chapter),
        15 => Step::Scroll(device),
        16..=24 => Step::Wait(seconds(rng)),
        25..=28 => Step::Faults(device, faults(rng)),
        29 => Step::Sign(device, rng.index(3)),
        30 => Step::Restart(device),
        31 => Step::DiesOnNews(device),
        32 => Step::Restore(device),
        33 => Step::Background(device),
        34 => Step::Foreground(device),
        35 => Step::Reach(device, link(rng)),
        36 | 37 => Step::Server(change(rng)),
        38 => Step::Mark(device, chapter),
        39..=42 => Step::LateReader(device, rng.below(8).saturating_add(1)),
        _ => Step::Reach(device, Link::Reachable),
    }
}

/// The sequence of a seed over `devices` devices.
#[must_use]
pub fn sequence(seed: u64, devices: usize) -> Vec<Step> {
    let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let length = rng.below(36).saturating_add(6);
    let mut ops: Vec<Step> = (0..length).map(|_| step(&mut rng, devices)).collect();
    // One seed in sixty-four has more rows than a request takes, somewhere in the sequence.
    if seed.is_multiple_of(64) {
        let place = rng.index(ops.len());
        ops.insert(place, Step::Bulk(rng.index(devices)));
    }
    ops
}
