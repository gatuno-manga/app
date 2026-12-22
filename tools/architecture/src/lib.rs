//! Architecture checks for the Gatuno workspace.
//!
//! One table, `architecture.toml`, lists every workspace crate with its tier
//! and same-tier edges. From it the tool generates `arch-lint.toml`, checks
//! that the committed file equals the output, runs arch-lint with it, checks
//! the manifests against the tier rules and checks that every Rust feature
//! crate has a Kotlin module. [`migrations`] compares the migration sets a crate
//! declares with the table; the crates that own sets call it from a test.

pub mod error;
pub mod generate;
pub mod kotlin;
pub mod manifests;
pub mod migrations;
pub mod report;
pub mod table;

use std::path::Path;

pub use error::CheckError;
pub use report::{Report, Violation};
pub use table::{TABLE_FILE, Table};

/// The arch-lint configuration file, relative to the workspace root.
pub const CONFIG_FILE: &str = "arch-lint.toml";

/// Rule name reported when the committed `arch-lint.toml` differs from the
/// generated one.
pub const GENERATED_DRIFT: &str = "arch-lint-generated-drift";

/// Runs every architecture check on the workspace rooted at `root`.
///
/// # Errors
///
/// Returns [`CheckError`] when the table or a manifest cannot be read, or when
/// arch-lint itself fails.
pub fn check(root: &Path) -> Result<Report, CheckError> {
    let table = Table::load(root)?;
    let config = generate::generate(&table);
    let mut violations = drift(root, &config);
    violations.extend(run_arch_lint(root, &config)?);
    violations.extend(manifests::check(root, &table)?);
    violations.extend(kotlin::check(root, &table));
    Ok(Report::new(violations))
}

/// Writes the generated `arch-lint.toml` under `root`.
///
/// # Errors
///
/// Returns [`CheckError`] when the table cannot be read or the file written.
pub fn write(root: &Path) -> Result<(), CheckError> {
    let config = generate::generate(&Table::load(root)?);
    let path = root.join(CONFIG_FILE);
    std::fs::write(&path, config).map_err(|source| CheckError::Read { path, source })
}

fn drift(root: &Path, generated: &str) -> Vec<Violation> {
    let committed = std::fs::read_to_string(root.join(CONFIG_FILE)).ok();
    if committed.as_deref() == Some(generated) {
        return Vec::new();
    }
    let message = "differs from architecture.toml; run `just rust-arch-gen`";
    vec![Violation::new(GENERATED_DRIFT, Path::new(CONFIG_FILE), 1).explained(message)]
}

fn run_arch_lint(root: &Path, config: &str) -> Result<Vec<Violation>, CheckError> {
    let session = arch_lint::Session::from_config_str(root, config).map_err(|error| {
        CheckError::ArchLint {
            reason: error.to_string(),
        }
    })?;
    let result = session.run().map_err(|error| CheckError::ArchLint {
        reason: error.to_string(),
    })?;
    Ok(result.violations.iter().map(convert).collect())
}

fn convert(found: &arch_lint::Violation) -> Violation {
    let message = format!("{} {}", found.code, found.message);
    Violation::new(&found.rule, &found.location.file, found.location.line).explained(&message)
}
