//! The operations of a randomised sequence, drawn from a seed.

use super::model::{CHAPTERS, Refusal, Route};
use super::server::Fault;
use super::world::Change;

/// One thing that happens.
#[derive(Debug, Clone)]
pub enum Step {
    /// A user signs in on a device, 0 for the guest.
    Sign(usize, usize),
    /// A chapter is opened.
    Open(usize, u32),
    /// The reader turns to a page.
    Move(usize, u32),
    /// The reader reaches the end.
    Finish(usize),
    /// The reader closes.
    Close(usize),
    /// A run, with the faults of its requests.
    Sync(usize, Vec<Fault>),
    /// Two runs at once.
    Twice(usize, Vec<Fault>, Vec<Fault>),
    /// The process dies.
    Restart(usize),
    /// A chapter is marked read.
    Mark(usize, u32),
    /// The reader looks at what it was told.
    Seen(usize, u32),
    /// 501 rows wait.
    Bulk(usize),
    /// The server changes.
    Server(Change),
}

/// A xorshift generator: the same seed gives the same sequence.
#[derive(Debug)]
pub struct Rng(u64);

impl Rng {
    /// The generator of a seed.
    #[must_use]
    pub const fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    /// A number below `bound`.
    pub fn below(&mut self, bound: u64) -> u64 {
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
    match rng.below(12) {
        0 => Fault::Offline,
        1 => Fault::Failed,
        2 => Fault::Lost,
        3 => Fault::Partial,
        4 => Fault::DiesBefore,
        5 => Fault::DiesAfter,
        6 => Fault::SignOut,
        7 => Fault::Delete(rng.small(CHAPTERS)),
        8 | 9 => Fault::Move(rng.small(CHAPTERS), rng.small(10)),
        _ => Fault::None,
    }
}

fn faults(rng: &mut Rng) -> Vec<Fault> {
    let count = rng.below(3);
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

fn step(rng: &mut Rng, devices: usize) -> Step {
    let device = rng.index(devices);
    let chapter = rng.small(CHAPTERS);
    match rng.below(24) {
        0..=2 => Step::Open(device, chapter),
        3..=6 => Step::Move(device, rng.small(10)),
        7 => Step::Finish(device),
        8 => Step::Close(device),
        9..=13 => Step::Sync(device, faults(rng)),
        14 => Step::Twice(device, faults(rng), faults(rng)),
        15 => Step::Sign(device, rng.index(3)),
        16 => Step::Restart(device),
        17 | 18 => Step::Server(change(rng)),
        19 => Step::Mark(device, chapter),
        _ => Step::Seen(device, rng.small(10)),
    }
}

/// The sequence of a seed over `devices` devices.
#[must_use]
pub fn sequence(seed: u64, devices: usize) -> Vec<Step> {
    let mut rng = Rng::new(seed);
    let length = rng.below(24).saturating_add(4);
    let mut ops: Vec<Step> = (0..length).map(|_| step(&mut rng, devices)).collect();
    // One seed in sixteen has more rows than a request takes, somewhere in the sequence.
    if seed.is_multiple_of(16) {
        let place = rng.index(ops.len());
        ops.insert(place, Step::Bulk(rng.index(devices)));
    }
    ops
}
