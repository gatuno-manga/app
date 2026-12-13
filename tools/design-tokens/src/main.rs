//! Command-line entry point: `gatuno-design-tokens [root] [--write]`.
//!
//! Exits with 0 when the design context is consistent, 1 when checks fail and
//! 2 when the tool cannot run. `--write` regenerates the Kotlin and exits.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const WRITE_FLAG: &str = "--write";

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let root = args
        .iter()
        .find(|arg| *arg != WRITE_FLAG)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    if args.iter().any(|arg| arg == WRITE_FLAG) {
        return write(&root);
    }
    match gatuno_design_tokens::check(&root) {
        Ok(found) if found.is_empty() => ExitCode::SUCCESS,
        Ok(found) => emit(&report(&found), 1),
        Err(error) => emit(&format!("{error}\n"), 2),
    }
}

fn write(root: &Path) -> ExitCode {
    match gatuno_design_tokens::write(root) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => emit(&format!("{error}\n"), 2),
    }
}

fn report(found: &[String]) -> String {
    let lines: Vec<String> = found.iter().map(|line| format!("ERROR: {line}")).collect();
    format!("{}\n", lines.join("\n"))
}

fn emit(text: &str, code: u8) -> ExitCode {
    let written = std::io::stderr().lock().write_all(text.as_bytes());
    written.map_or_else(|_| ExitCode::from(code), |()| ExitCode::from(code))
}
