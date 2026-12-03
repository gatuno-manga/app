//! Architecture checks for the Gatuno workspace.
//!
//! Runs arch-lint with the root `arch-lint.toml` (layer direction, domain and
//! core imports, slice isolation) and the manifest rules arch-lint cannot
//! express (only `ffi` may depend on feature crates, and it depends on all of
//! them).

pub mod error;
pub mod manifests;
pub mod report;

use std::path::Path;

pub use error::CheckError;
pub use report::{Report, Violation};

/// The arch-lint configuration file, relative to the workspace root.
pub const CONFIG_FILE: &str = "arch-lint.toml";

/// Runs every architecture check on the workspace rooted at `root`.
///
/// # Errors
///
/// Returns [`CheckError`] when the configuration or a manifest cannot be read,
/// or when arch-lint itself fails.
pub fn check(root: &Path) -> Result<Report, CheckError> {
    let mut violations = run_arch_lint(root)?;
    violations.extend(manifests::check(root)?);
    Ok(Report::new(violations))
}

fn run_arch_lint(root: &Path) -> Result<Vec<Violation>, CheckError> {
    let result = session(root)?.run().map_err(|error| CheckError::ArchLint {
        reason: error.to_string(),
    })?;
    Ok(result.violations.iter().map(convert).collect())
}

fn session(root: &Path) -> Result<arch_lint::Session, CheckError> {
    let config_path = root.join(CONFIG_FILE);
    let config = std::fs::read_to_string(&config_path).map_err(|source| CheckError::Read {
        path: config_path,
        source,
    })?;
    arch_lint::Session::from_config_str(root, &config).map_err(|error| CheckError::ArchLint {
        reason: error.to_string(),
    })
}

fn convert(found: &arch_lint::Violation) -> Violation {
    let message = format!("{} {}", found.code, found.message);
    Violation::new(&found.rule, &found.location.file, found.location.line).explained(&message)
}
