//! Writes the schema snapshot of the previous release: `just store-snapshot`.
//!
//! Run it at each release tag. `store` owns no table, so it writes the fixture sets today; the
//! task that gives the app its first real set points this at the sets `gatuno-ffi` composes.

use std::path::PathBuf;
use std::process::ExitCode;

use gatuno_store::{fixture, snapshot};

fn main() -> ExitCode {
    let Some(path) = std::env::args().nth(1).map(PathBuf::from) else {
        return ExitCode::FAILURE;
    };
    let written = snapshot::render(&fixture::released())
        .ok()
        .and_then(|schema| std::fs::write(path, schema).ok());
    if written.is_some() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
