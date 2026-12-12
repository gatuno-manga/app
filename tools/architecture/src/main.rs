//! Command-line entry point: `gatuno-architecture [root] [--write]`.
//!
//! Exits with 0 when the workspace is clean, 1 when violations exist and 2
//! when the checks cannot run. `--write` regenerates `arch-lint.toml` from
//! `architecture.toml` and exits.

use std::ffi::OsString;
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

const WRITE_FLAG: &str = "--write";

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let writing = args.iter().any(|arg| arg == WRITE_FLAG);
    let root = args
        .iter()
        .find(|arg| *arg != WRITE_FLAG)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    if writing {
        return match gatuno_architecture::write(&root) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => emit(&format!("{error}\n"), 2),
        };
    }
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
