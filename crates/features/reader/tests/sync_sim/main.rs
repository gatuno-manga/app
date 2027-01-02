//! Randomised sequences on two or three devices with the real triggers (#568) and the real
//! reader (#943), over the real store and run, against the model of the api of
//! `gatuno-progress`'s `simulation.rs`, on a paused clock. The driver is the user and the shell:
//! it opens, turns pages, waits, backgrounds and kills.
//!
//! Whatever happens: no request carries a page nobody chose; a move is stored or was sent; a
//! newer row of another device is written over only by a reader that had it, or that reads from
//! the server's position; nothing moves an open chapter after its reader moved or after 5 s; every
//! device ends with what the server has; and with nothing new nothing is sent.
//!
//! The ordinary run takes a fixed set of seeds. `PROGRESS_SIM_SEEDS=<count>` runs that many.

#![cfg(test)]
#![expect(
    clippy::missing_panics_doc,
    clippy::excessive_nesting,
    clippy::significant_drop_tightening,
    reason = "a test: a failure fails it"
)]

#[path = "../../../../domains/progress/tests/sim/model.rs"]
pub mod model;

/// The ids the model uses.
pub mod common {
    use gatuno_core::{BookId, ChapterId};

    /// A book, from its number.
    #[must_use]
    pub fn book(number: u32) -> BookId {
        BookId::new(&format!("123e4567-e89b-12d3-a456-4266141741{number:02}")).expect("id")
    }

    /// A chapter, from its number.
    #[must_use]
    pub fn chapter(number: u32) -> ChapterId {
        ChapterId::new(&format!("123e4567-e89b-12d3-a456-4266141742{number:02}")).expect("id")
    }
}

pub mod device;
pub mod held;
pub mod ports;
pub mod server;
pub mod steps;
pub mod world;

use gatuno_testkit::block_on_paused;

use steps::sequence;
use world::World;

/// The seeds of the ordinary run, for each number of devices.
const SEEDS: u64 = 60;

/// What went wrong in the sequence of a seed.
async fn violations(seed: u64, devices: usize) -> Vec<String> {
    let mut world = World::new(devices);
    let trace = std::env::var_os("SIM_TRACE").is_some();
    for step in sequence(seed, devices) {
        world::apply(&mut world, &step).await;
        if trace {
            let server = server::locked(&world.server);
            eprintln!("{step:?} {:?}", server.rows);
            for (number, device) in world.devices.iter().enumerate() {
                let open = device.open.as_ref();
                let shown = open.map(|open| (open.chapter, open.screen.current_page()));
                let rows: Vec<_> = (0..3)
                    .map(|each| device.own(1, model::chapter_of(each).as_str()))
                    .collect();
                eprintln!("    {number} user {} open {shown:?} {rows:?}", device.user);
            }
        }
    }
    world::settle(&mut world).await;
    let found = server::locked(&world.server).violations.clone();
    found.into_iter().collect()
}

fn run(devices: usize) {
    let asked = std::env::var("PROGRESS_SIM_SEEDS").ok();
    let seeds = asked.and_then(|count| count.parse().ok()).unwrap_or(SEEDS);
    // `SIM_FROM` starts at a later seed, to look at one.
    let from = std::env::var("SIM_FROM").ok();
    let from = from.and_then(|seed| seed.parse().ok()).unwrap_or(0);
    for seed in from..seeds {
        let found = block_on_paused(violations(seed, devices)).unwrap();
        assert!(
            found.is_empty(),
            "seed {seed} on {devices} devices: {found:#?}\n{:#?}",
            sequence(seed, devices)
        );
    }
}

#[test]
fn two_devices() {
    run(2);
}

#[test]
fn three_devices() {
    run(3);
}
