//! Command-line entry point: `gatuno-design-tokens [root] [--enrich <tokens.json>]`.
//!
//! Exits with 0 when the design context is consistent, 1 when checks fail and
//! 2 when the tool cannot run. `--enrich` rewrites the token file that
//! `tools design migrate` wrote, adding what the theme templates need, and exits.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gatuno_design_tokens::TokenError;

const ENRICH_FLAG: &str = "--enrich";

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut after_flag = args.iter().skip_while(|arg| *arg != ENRICH_FLAG);
    let root = args
        .first()
        .filter(|arg| *arg != ENRICH_FLAG)
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    if after_flag.next().is_some() {
        return after_flag.next().map_or_else(
            || emit("--enrich needs the token file\n", 2),
            |file| enrich(&root, Path::new(file)),
        );
    }
    match gatuno_design_tokens::check(&root) {
        Ok(found) if found.is_empty() => ExitCode::SUCCESS,
        Ok(found) => emit(&report(&found), 1),
        Err(error) => emit(&format!("{error}\n"), 2),
    }
}

fn rewrite(root: &Path, file: &Path) -> Result<(), TokenError> {
    let text = std::fs::read_to_string(file).map_err(|source| TokenError::Read {
        path: file.to_path_buf(),
        source,
    })?;
    let enriched = gatuno_design_tokens::tokens_for_generation(root, &text)?;
    std::fs::write(file, enriched).map_err(|source| TokenError::Write {
        path: file.to_path_buf(),
        source,
    })
}

fn enrich(root: &Path, file: &Path) -> ExitCode {
    match rewrite(root, file) {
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
