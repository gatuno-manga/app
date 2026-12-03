//! Command-line entry point: `gatuno-architecture [root]`.
//!
//! Exits with 0 when the workspace is clean, 1 when violations exist and 2
//! when the checks cannot run.

use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

fn main() -> ExitCode {
    let root = std::env::args_os()
        .nth(1)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    match gatuno_architecture::check(&root) {
        Ok(report) if report.is_clean() => ExitCode::SUCCESS,
        Ok(report) => emit(&report.to_string(), 1),
        Err(error) => emit(&format!("{error}\n"), 2),
    }
}

fn emit(text: &str, code: u8) -> ExitCode {
    let written = std::io::stderr().lock().write_all(text.as_bytes());
    written.map_or_else(|_| ExitCode::from(code), |()| ExitCode::from(code))
}
