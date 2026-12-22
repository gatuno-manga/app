//! Compares migration sets with the crate table (#634).

use std::path::Path;

use gatuno_architecture::migrations::{DeclaredSet, check_sets};
use gatuno_architecture::table::Tier as TableTier;
use gatuno_architecture::{Table, Violation};
use gatuno_store::{MigrationSet, Tier};

use crate::TestkitError;

/// What a set declares, in the terms of the table.
#[must_use]
pub fn declared(set: &MigrationSet) -> DeclaredSet {
    DeclaredSet {
        name: set.name().to_owned(),
        tier: table_tier(set.tier()),
        after: set.after().iter().map(|name| (*name).to_owned()).collect(),
    }
}

const fn table_tier(tier: Tier) -> TableTier {
    match tier {
        Tier::Capability => TableTier::Capability,
        Tier::Domain => TableTier::Domain,
        Tier::Feature => TableTier::Feature,
        Tier::App => TableTier::App,
    }
}

/// Compares each set's tier and `after` names with `architecture.toml` under `root`.
///
/// Returns the violations: empty when every set matches its row. A crate that owns a set
/// calls this from a test with the workspace root and asserts the result is empty.
///
/// # Errors
///
/// [`TestkitError::Table`] when the table cannot be read.
pub fn check_sets_against_table(
    root: &Path,
    sets: &[MigrationSet],
) -> Result<Vec<Violation>, TestkitError> {
    let table = Table::load(root)?;
    let declared: Vec<DeclaredSet> = sets.iter().map(declared).collect();
    Ok(check_sets(&table, &declared))
}
