//! Randomised sequences of reading, signing in, failures and deletes on two or three devices,
//! over the real store and run, against a model of the rules of api v2.7.0.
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
use ops::sequence;
use world::World;

/// The seeds of the ordinary run, for each number of devices.
const SEEDS: u64 = 60;

fn seeds() -> u64 {
    let asked = std::env::var("PROGRESS_SIM_SEEDS").ok();
    asked.and_then(|count| count.parse().ok()).unwrap_or(SEEDS)
}

/// What went wrong in the sequence of a seed.
async fn violations(seed: u64, devices: usize) -> Vec<String> {
    let mut world = World::new(devices);
    for step in sequence(seed, devices) {
        world::apply(&mut world, &step).await;
    }
    world::settle(&mut world).await;
    let server = server::locked(&world.server);
    server.violations.iter().cloned().collect()
}

async fn run(devices: usize) {
    for seed in 0..seeds() {
        let found = violations(seed, devices).await;
        assert!(
            found.is_empty(),
            "seed {seed} on {devices} devices: {found:#?}\n{:#?}",
            sequence(seed, devices)
        );
    }
}

#[test]
fn two_devices() {
    block_on(run(2)).unwrap();
}

#[test]
fn three_devices() {
    block_on(run(3)).unwrap();
}
