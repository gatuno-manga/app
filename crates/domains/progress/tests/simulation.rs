//! Randomised sequences of reading, signing in, failures and deletes on two or three devices,
//! over the real store and run, against a model of the rules of api v2.7.0.
//!
//! With readers that follow nothing, as today, a push is also never written over a row its
//! device never had, but for the app's own save and for an opening, which holds no place.
//!
//! Whatever happens: no request carries a position its user did not choose, no move that no
//! request carried is lost, every mark the server did not refuse reaches it, every device ends
//! with what the server has, and nothing is sent for ever.
//!
//! The ordinary run takes a fixed set of seeds. `PROGRESS_SIM_SEEDS=<count>` runs that many.

#![cfg(test)]

// Public for the reason the modules of the crate are: the lints forbid both `pub(crate)` and an
// unreachable `pub` in a private module.
pub mod common;

#[path = "sim/device.rs"]
pub mod device;
#[path = "sim/model.rs"]
pub mod model;
#[path = "sim/ops.rs"]
pub mod ops;
#[path = "sim/server.rs"]
pub mod server;
#[path = "sim/world.rs"]
pub mod world;

use gatuno_testkit::block_on;
use model::Readers;
use ops::sequence;
use world::World;

/// The seeds of the ordinary run, for each number of devices.
const SEEDS: u64 = 40;

/// Those of the readers that follow nothing, where a write over another's row is rare.
const ALONE_SEEDS: u64 = 80;

fn seeds(readers: Readers) -> u64 {
    let usual = match readers {
        Readers::Follow => SEEDS,
        Readers::Alone => ALONE_SEEDS,
    };
    let asked = std::env::var("PROGRESS_SIM_SEEDS").ok();
    asked.and_then(|count| count.parse().ok()).unwrap_or(usual)
}

/// What went wrong in the sequence of a seed.
async fn violations(seed: u64, (devices, readers): (usize, Readers)) -> Vec<String> {
    let mut world = World::new(devices, readers);
    for step in sequence(seed, devices) {
        world::apply(&mut world, &step).await;
    }
    world::settle(&mut world).await;
    let server = server::locked(&world.server);
    server.violations.iter().cloned().collect()
}

async fn run(devices: usize, readers: Readers) {
    for seed in 0..seeds(readers) {
        let found = violations(seed, (devices, readers)).await;
        assert!(
            found.is_empty(),
            "seed {seed} on {devices} devices, readers {readers:?}: {found:#?}\n{:#?}",
            sequence(seed, devices)
        );
    }
}

#[test]
fn two_devices() {
    block_on(run(2, Readers::Follow)).unwrap();
}

#[test]
fn three_devices() {
    block_on(run(3, Readers::Follow)).unwrap();
}

#[test]
fn two_devices_with_readers_that_follow_nothing() {
    block_on(run(2, Readers::Alone)).unwrap();
}

#[test]
fn three_devices_with_readers_that_follow_nothing() {
    block_on(run(3, Readers::Alone)).unwrap();
}
